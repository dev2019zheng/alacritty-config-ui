mod font_doctor;
mod load;
pub(crate) mod revision;
mod save;
pub use load::resolve_import_path;
pub use revision::{
    GraphReference, GraphRevision, GraphSnapshot, ImportStatus, RootIdentity, SourceDocument,
    content_hash, root_identity,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use toml::Value as Toml;
use toml_edit::DocumentMut;

use crate::config_types::{Colors, EditorConfig, FontConfig, FontFace, Offset, WindowConfig};

type Documents = BTreeMap<PathBuf, Option<String>>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDocumentConfig {
    pub window: Option<WindowConfig>,
    pub font: Option<ThemeFontConfig>,
    pub colors: Option<Colors>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeFontConfig {
    pub normal: FontFace,
    pub bold: FontFace,
    pub italic: FontFace,
    pub bold_italic: FontFace,
    pub size: f32,
    pub offset: Offset,
    pub glyph_offset: Offset,
}

impl Default for ThemeFontConfig {
    fn default() -> Self {
        Self::from_font(&FontConfig::default())
    }
}
impl ThemeFontConfig {
    pub fn from_font(font: &FontConfig) -> Self {
        Self {
            normal: font.normal.clone(),
            bold: font.bold.clone(),
            italic: font.italic.clone(),
            bold_italic: font.bold_italic.clone(),
            size: font.size,
            offset: font.offset,
            glyph_offset: font.glyph_offset,
        }
    }
}

#[derive(Clone)]
pub struct ConfigGraph {
    pub root_path: PathBuf,
    pub base_path: Option<PathBuf>,
    pub active_theme_path: Option<PathBuf>,
    pub merged: EditorConfig,
    pub dirty: bool,
    pub read_only: bool,
    pub warnings: Vec<String>,
    // Original snapshots are used to detect external edits, including imported
    // files and newly named files that were absent at selection time.
    originals: Documents,
    staged: Documents,
    order: Vec<PathBuf>,
    baseline: EditorConfig,
    saved: EditorConfig,
    protected: BTreeSet<PathBuf>,
    shared_sources: BTreeSet<PathBuf>,
    root_identity: RootIdentity,
    identities: BTreeMap<PathBuf, RootIdentity>,
    references: Vec<GraphReference>,
    aliases: BTreeMap<PathBuf, PathBuf>,
    requested_root: PathBuf,
    epoch: u64,
    draft_counter: u64,
}

struct LoadedGraph {
    aliases: BTreeMap<PathBuf, PathBuf>,
    references: Vec<GraphReference>,
    originals: Documents,
    order: Vec<PathBuf>,
    merged: EditorConfig,
    raw_effective: Toml,
    warnings: Vec<String>,
    base_path: Option<PathBuf>,
    theme_path: Option<PathBuf>,
}

/// Open a bounded-read candidate without following a newly substituted
/// symbolic link, FIFO, device, or reparse point. Import paths have already
/// been intentionally resolved to canonical targets by the graph traversal:
/// legitimate original import aliases remain supported and separately tracked.
pub(crate) fn open_regular_read(path: &Path) -> std::io::Result<fs::File> {
    use std::io::{Error, ErrorKind};
    let invalid = || Error::new(ErrorKind::InvalidData, "not a regular configuration file");
    let before = fs::symlink_metadata(path)?;
    if !before.is_file() || before.file_type().is_symlink() {
        return Err(invalid());
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Metadata is not an atomic guarantee: a concurrent FIFO replacement
        // must not block the editor's global writer lock on open.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
        };
        if before.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid());
        }
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || opened.file_type().is_symlink() {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (opened.dev(), opened.ino()) != (before.dev(), before.ino()) {
            return Err(invalid());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if opened.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid());
        }
    }
    Ok(file)
}

fn disk_read(path: &Path) -> Result<Option<String>> {
    // Bound reads even if an external file grows after metadata check.
    use std::io::Read;
    const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024;
    let result = (|| -> std::io::Result<String> {
        let file = open_regular_read(path)?;
        if !file.metadata()?.is_file() {
            return Err(std::io::Error::new(
                ErrorKind::InvalidData,
                "not a regular configuration file",
            ));
        }
        let mut raw = String::new();
        file.take(MAX_SOURCE_BYTES + 1).read_to_string(&mut raw)?;
        if raw.len() as u64 > MAX_SOURCE_BYTES {
            return Err(std::io::Error::new(
                ErrorKind::InvalidData,
                "configuration file exceeds read limit",
            ));
        }
        Ok(raw)
    })();
    match result {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("failed to read {}", path.display())),
    }
}

pub fn normalized(path: &Path) -> Result<PathBuf> {
    if let Ok(path) = fs::canonicalize(path) {
        return Ok(path);
    }
    let abs = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut result = PathBuf::new();
    for part in abs.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                result.pop();
            }
            _ => result.push(part.as_os_str()),
        }
    }
    // For a new file, resolve the existing parent chain too. Otherwise an
    // innocently named symlink to /etc/alacritty could evade its read-only rule.
    let mut ancestor = result.as_path();
    let mut suffix = Vec::new();
    while let Some(parent) = ancestor.parent() {
        if let Ok(canonical) = fs::canonicalize(ancestor) {
            let mut actual = canonical;
            for component in suffix.iter().rev() {
                actual.push(component);
            }
            return Ok(actual);
        }
        if let Some(name) = ancestor.file_name() {
            suffix.push(name.to_owned());
        }
        ancestor = parent;
    }
    Ok(result)
}

fn read_only(path: &Path) -> bool {
    let rendered = path.to_string_lossy().replace('\\', "/");
    if rendered.contains("/themes/themes/")
        || rendered.contains("/alacritty-theme/themes/")
        || rendered.contains("/Contents/Resources/themes/")
    {
        return true;
    }
    #[cfg(unix)]
    if path.starts_with("/etc/alacritty") || path.starts_with("/nix/store") {
        return true;
    }
    if revision::writable_identity(path).is_err() {
        return true;
    }
    fs::metadata(path).is_ok_and(|meta| {
        meta.permissions().readonly()
            || (meta.is_file() && fs::OpenOptions::new().write(true).open(path).is_err())
    })
}

fn imports(value: &Toml) -> Result<Vec<String>> {
    let Some(value) = value.get("import").or_else(|| {
        value
            .get("general")
            .and_then(|general| general.get("import"))
    }) else {
        return Ok(Vec::new());
    };
    value
        .clone()
        .try_into()
        .context("configuration import must contain only strings")
}

fn import_key(value: &Toml) -> Vec<String> {
    if value.get("import").is_some() {
        vec!["import".to_owned()]
    } else {
        vec!["general".to_owned(), "import".to_owned()]
    }
}

pub(crate) fn normalize_color_aliases(value: &mut Toml) {
    if let Some(colors) = value.get_mut("colors").and_then(Toml::as_table_mut) {
        for (section, canonical, legacy) in [
            ("cursor", "foreground", "text"),
            ("cursor", "background", "cursor"),
            ("vi_mode_cursor", "foreground", "text"),
            ("vi_mode_cursor", "background", "cursor"),
            ("selection", "foreground", "text"),
        ] {
            if let Some(table) = colors.get_mut(section).and_then(Toml::as_table_mut)
                && let Some(value) = table.remove(canonical)
            {
                table.insert(legacy.to_owned(), value);
            }
        }
    }
}
fn deep_merge(base: &mut Toml, top: Toml) {
    match (base, top) {
        // Actual Alacritty appends arrays from successive imported files;
        // in particular key/mouse binding declaration order is meaningful.
        (Toml::Array(base), Toml::Array(mut top)) => base.append(&mut top),
        (Toml::Table(base), Toml::Table(top)) => {
            for (key, value) in top {
                match base.get_mut(&key) {
                    Some(old) => deep_merge(old, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, top) => *base = top,
    }
}

fn parse(raw: &str, path: &Path) -> Result<Toml> {
    toml::from_str(raw).with_context(|| format!("invalid TOML in {}", path.display()))
}

fn read_effective(
    path: &Path,
    staged: &Documents,
    originals: &mut Documents,
) -> Result<Option<String>> {
    if let Some(raw) = staged.get(path) {
        if !originals.contains_key(path) {
            originals.insert(path.to_owned(), disk_read(path)?);
        }
        return Ok(raw.clone());
    }
    if let Some(raw) = originals.get(path) {
        return Ok(raw.clone());
    }
    let raw = disk_read(path)?;
    ensure!(
        originals.values().flatten().map(String::len).sum::<usize>()
            + raw.as_ref().map_or(0, String::len)
            <= 16 * 1024 * 1024,
        "configuration graph exceeds total read limit"
    );
    originals.insert(path.to_owned(), raw.clone());
    Ok(raw)
}

// Native Alacritty follows at most five import edges per root. Record each
// reference (not just unique files) in provenance; ignored edges never merge.
const IMPORT_RECURSION_LIMIT: usize = 5;
#[allow(clippy::too_many_arguments)]
fn visit(
    path: &Path,
    parent: Option<&Path>,
    depth: usize,
    staged: &Documents,
    originals: &mut Documents,
    order: &mut Vec<PathBuf>,
    stack: &mut BTreeSet<PathBuf>,
    warnings: &mut Vec<String>,
    merged: &mut Toml,
    references: &mut Vec<GraphReference>,
    aliases: &mut BTreeMap<PathBuf, PathBuf>,
) -> Result<()> {
    let is_root = parent.is_none();
    ensure!(
        references.len() < 512,
        "configuration contains too many imports"
    );
    let index = references.len();
    references.push(GraphReference {
        path: path.to_owned(),
        parent: parent.map(Path::to_owned),
        depth,
        status: ImportStatus::Loaded,
    });
    if depth > IMPORT_RECURSION_LIMIT {
        references[index].status = ImportStatus::DepthLimit;
        warnings.push(format!(
            "Import ignored at native recursion limit: {}",
            path.display()
        ));
        return Ok(());
    }
    ensure!(
        stack.insert(path.to_owned()),
        "cyclic configuration import: {}",
        path.display()
    );
    let result = read_effective(path, staged, originals);
    let raw = match result {
        Ok(Some(raw)) => raw,
        Ok(None) => {
            ensure!(!is_root, "configuration not found: {}", path.display());
            references[index].status = ImportStatus::Missing;
            warnings.push(format!("Missing import: {}", path.display()));
            stack.remove(path);
            return Ok(());
        }
        Err(err) if is_root => return Err(err),
        Err(_) => {
            references[index].status = ImportStatus::Unreadable;
            warnings.push(format!("Unreadable import: {}", path.display()));
            stack.remove(path);
            return Ok(());
        }
    };
    // Preserve semantically invalid children as provenance, never merge them.
    let parsed = (|| -> Result<Toml> {
        let _editable: DocumentMut = raw.parse().context("invalid editable TOML")?;
        parse(&raw, path)
    })();
    let mut value = match parsed {
        Ok(value) => value,
        Err(err) if is_root => return Err(err),
        Err(_) => {
            references[index].status = ImportStatus::Invalid;
            warnings.push(format!("Invalid import TOML: {}", path.display()));
            stack.remove(path);
            return Ok(());
        }
    };
    normalize_color_aliases(&mut value);
    if value.get("import").is_some() {
        warnings.push(format!(
            "Deprecated top-level import in {} takes precedence over general.import",
            path.display()
        ));
    }
    if value.get("live_config_reload").is_some() {
        warnings.push(format!("Deprecated top-level live_config_reload in {} takes precedence over general.live_config_reload",path.display()));
    }
    let child_imports = imports(&value)?;
    for import in &child_imports {
        let requested = load::resolve_import_path(path, import)?;
        let child = normalized(&requested)?;
        aliases.insert(requested, child.clone());
        visit(
            &child,
            Some(path),
            depth + 1,
            staged,
            originals,
            order,
            stack,
            warnings,
            merged,
            references,
            aliases,
        )?;
    }
    if !is_root && let Some(general) = value.get_mut("general").and_then(Toml::as_table_mut) {
        general.remove("import");
    }
    deep_merge(merged, value);
    order.push(path.to_owned());
    stack.remove(path);
    Ok(())
}

// A replaceable theme is an independent appearance layer, not just any import
// containing some appearance keys. Dropping a mixed file also drops its base,
// environment, nested imports, or other user-owned settings.
fn named_base(path: &Path) -> bool {
    let stem = path.file_stem().and_then(|s| s.to_str());
    let in_themes = path.components().any(|part| part.as_os_str() == "themes");
    let copied_base = path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "alacritty-config-ui-imports")
        && stem
            .and_then(|stem| stem.strip_suffix("-base"))
            .is_some_and(|prefix| !prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit()));
    !in_themes && (stem == Some("base") || copied_base)
}

fn appearance_only(value: &Toml) -> bool {
    value.as_table().is_some_and(|table| {
        !table.is_empty()
            && table.iter().all(|(key, value)| match key.as_str() {
                "window" | "colors" => value.is_table(),
                "font" => value
                    .as_table()
                    .is_some_and(|font| !font.contains_key("builtin_box_drawing")),
                _ => false,
            })
    })
}

fn replaceable_theme(path: &Path, value: &Toml) -> bool {
    !named_base(path) && appearance_only(value)
}

fn collect(root: &Path, staged: &Documents, snapshots: Documents) -> Result<LoadedGraph> {
    let mut originals = snapshots;
    let mut order = Vec::new();
    let mut warnings = Vec::new();
    let mut references = Vec::new();
    let mut aliases = BTreeMap::new();
    let mut value = Toml::Table(toml::Table::new());
    visit(
        root,
        None,
        0,
        staged,
        &mut originals,
        &mut order,
        &mut BTreeSet::new(),
        &mut warnings,
        &mut value,
        &mut references,
        &mut aliases,
    )?;
    ensure!(
        originals.values().flatten().map(String::len).sum::<usize>() <= 16 * 1024 * 1024,
        "configuration graph exceeds total read limit"
    );
    let root_raw = read_effective(root, staged, &mut originals)?.context("root missing")?;
    let direct_imports = imports(&parse(&root_raw, root)?)?;
    let legacy_reload = value.get("live_config_reload").cloned();
    let general = value
        .as_table_mut()
        .expect("root config table")
        .entry("general".to_owned())
        .or_insert_with(|| Toml::Table(toml::Table::new()))
        .as_table_mut()
        .context("general must be a table")?;
    // This is the effective model only; raw source keys/format stay untouched.
    general.insert("import".to_owned(), Toml::try_from(&direct_imports)?);
    if let Some(reload) = legacy_reload {
        ensure!(
            reload.is_bool(),
            "deprecated live_config_reload must be a boolean"
        );
        general.insert("live_config_reload".to_owned(), reload);
    }
    let mut merged = decode_editor_config(&value)?;
    merged.general.import = direct_imports;
    let mut base_path = None;
    let mut theme_path = None;
    for import in &merged.general.import {
        let path = normalized(&load::resolve_import_path(root, import)?)?;
        if !order.contains(&path) {
            continue;
        }
        if let Some(raw) = read_effective(&path, staged, &mut originals)? {
            let value = parse(&raw, &path)?;
            let has_base = ["scrolling", "cursor", "selection", "keyboard", "mouse"]
                .iter()
                .any(|key| value.get(key).is_some())
                || value
                    .get("font")
                    .is_some_and(|font| font.get("builtin_box_drawing").is_some());
            if has_base || named_base(&path) {
                base_path = Some(path);
            } else if replaceable_theme(&path, &value) {
                theme_path = Some(path);
            }
        } else if named_base(&path) {
            base_path = Some(path);
        } else if path.components().any(|part| part.as_os_str() == "themes") {
            theme_path = Some(path);
        }
    }
    Ok(LoadedGraph {
        aliases,
        references,
        originals,
        order,
        merged,
        raw_effective: value,
        warnings,
        base_path,
        theme_path,
    })
}

/// Decode the editor's supported model without materializing raw optional keys.
pub(crate) fn decode_editor_config(value: &Toml) -> Result<EditorConfig> {
    let mut merged: EditorConfig = value
        .clone()
        .try_into()
        .context("configuration contains an invalid supported field")?;
    let font = value.get("font");
    let normal_family = merged.font.normal.family.clone();
    for (name, face, style) in [
        ("bold", &mut merged.font.bold, "Bold"),
        ("italic", &mut merged.font.italic, "Italic"),
        ("bold_italic", &mut merged.font.bold_italic, "Bold Italic"),
    ] {
        let configured = font.and_then(|v| v.get(name));
        if configured.and_then(|v| v.get("family")).is_none() {
            face.family = normal_family.clone();
        }
        if configured.and_then(|v| v.get("style")).is_none() {
            face.style = style.to_owned();
        }
    }
    // Partial bright/dim tables have their own native defaults, not the normal
    // palette's defaults. Keep missing dim table as None (automatic calculation).
    let colors = value.get("colors");
    for (name, palette, default) in [
        (
            "bright",
            Some(&mut merged.colors.bright),
            crate::config_types::NamedColors::default_bright(),
        ),
        (
            "dim",
            merged.colors.dim.as_mut(),
            crate::config_types::NamedColors::default_dim(),
        ),
    ] {
        if let Some(palette) = palette {
            let table = colors.and_then(|c| c.get(name));
            macro_rules! use_default {
                ($($field:ident),*) => {$(if table.and_then(|v|v.get(stringify!($field))).is_none() {palette.$field=default.$field;})*};
            }
            use_default!(black, red, green, yellow, blue, magenta, cyan, white);
        }
    }
    Ok(merged)
}

fn path_value<'a>(value: &'a Toml, keys: &[String]) -> Option<&'a Toml> {
    let mut value = value;
    for key in keys {
        value = value.get(key.as_str())?;
    }
    Some(value)
}

pub(crate) fn parse_theme(raw: &str, path: &Path) -> Result<ThemeDocumentConfig> {
    let mut value: Toml = toml::from_str(raw).context("invalid theme")?;
    if value.as_table().is_some_and(|table| table.is_empty()) {
        anyhow::bail!("no supported appearance fields");
    }
    ensure!(
        replaceable_theme(path, &value),
        "theme must be an independent appearance-only file; edit mixed configuration imports in Configuration instead"
    );
    normalize_color_aliases(&mut value);
    let mut theme: ThemeDocumentConfig = value.clone().try_into().context("invalid theme")?;
    if let Some(colors) = theme.colors.as_mut() {
        let raw_colors = value.get("colors");
        for (name, palette, default) in [
            (
                "bright",
                Some(&mut colors.bright),
                crate::config_types::NamedColors::default_bright(),
            ),
            (
                "dim",
                colors.dim.as_mut(),
                crate::config_types::NamedColors::default_dim(),
            ),
        ] {
            if let Some(palette) = palette {
                let table = raw_colors.and_then(|c| c.get(name));
                macro_rules! use_default {
                    ($($field:ident),*) => {$(if table.and_then(|v|v.get(stringify!($field))).is_none() {palette.$field=default.$field;})*};
                }
                use_default!(black, red, green, yellow, blue, magenta, cyan, white);
            }
        }
    }
    Ok(theme)
}
pub(crate) fn explicit_fields(raw: &str) -> Result<Vec<String>> {
    fn walk(value: &Toml, path: &str, out: &mut Vec<String>) {
        if let Some(table) = value.as_table() {
            for (k, v) in table {
                walk(
                    v,
                    &if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    },
                    out,
                );
            }
        } else {
            out.push(path.to_owned());
        }
    }
    let mut value: Toml = toml::from_str(raw)?;
    normalize_color_aliases(&mut value);
    let mut out = Vec::new();
    walk(&value, "", &mut out);
    Ok(out)
}

fn overlay_changes(old: &Json, new: &Json, target: &mut Json) {
    if old == new {
        return;
    }
    if let (Some(old), Some(new), Some(target)) =
        (old.as_object(), new.as_object(), target.as_object_mut())
    {
        for (key, value) in new {
            if let Some(old_value) = old.get(key)
                && let Some(target_value) = target.get_mut(key)
            {
                overlay_changes(old_value, value, target_value);
                continue;
            }
            target.insert(key.clone(), value.clone());
        }
    } else {
        *target = new.clone();
    }
}

fn set_json_path(target: &mut Json, from: &Json, path: &[&str]) {
    if path.is_empty() || (target.is_null() && from.is_object()) {
        *target = from.clone();
        return;
    }
    if let Some(value) = from.get(path[0])
        && let Some(next) = target.get_mut(path[0])
    {
        set_json_path(next, value, &path[1..]);
    }
}

type BindingRow = serde_json::Map<String, Json>;
const BINDING_ACTIONS: &[&str] = &[
    "ReceiveChar",
    "None",
    "Paste",
    "Copy",
    "IncreaseFontSize",
    "DecreaseFontSize",
    "ResetFontSize",
    "ScrollPageUp",
    "ScrollPageDown",
    "ScrollHalfPageUp",
    "ScrollHalfPageDown",
    "ScrollLineUp",
    "ScrollLineDown",
    "ScrollToTop",
    "ScrollToBottom",
    "ClearHistory",
    "Hide",
    "Minimize",
    "Quit",
    "ClearLogNotice",
    "SpawnNewInstance",
    "CreateNewWindow",
    "ToggleFullscreen",
    "ToggleMaximized",
    "ClearSelection",
    "ToggleViMode",
    "SearchForward",
    "SearchBackward",
    "Up",
    "Down",
    "Left",
    "Right",
    "First",
    "Last",
    "FirstOccupied",
    "High",
    "Middle",
    "Low",
    "SemanticLeft",
    "SemanticRight",
    "SemanticLeftEnd",
    "SemanticRightEnd",
    "WordLeft",
    "WordRight",
    "WordLeftEnd",
    "WordRightEnd",
    "Bracket",
    "ParagraphUp",
    "ParagraphDown",
    "ToggleNormalSelection",
    "ToggleLineSelection",
    "ToggleBlockSelection",
    "ToggleSemanticSelection",
    "SearchNext",
    "SearchPrevious",
    "SearchStart",
    "SearchEnd",
    "Open",
    "CenterAroundViCursor",
    "InlineSearchForward",
    "InlineSearchBackward",
    "InlineSearchForwardShort",
    "InlineSearchBackwardShort",
    "InlineSearchNext",
    "InlineSearchPrevious",
    "SemanticSearchForward",
    "SemanticSearchBackward",
    "SearchFocusNext",
    "SearchFocusPrevious",
    "SearchConfirm",
    "SearchCancel",
    "SearchClear",
    "SearchDeleteWord",
    "SearchHistoryPrevious",
    "SearchHistoryNext",
    "ToggleSimpleFullscreen",
    "HideOtherApplications",
    "CreateNewTab",
    "SelectNextTab",
    "SelectPreviousTab",
    "SelectTab1",
    "SelectTab2",
    "SelectTab3",
    "SelectTab4",
    "SelectTab5",
    "SelectTab6",
    "SelectTab7",
    "SelectTab8",
    "SelectTab9",
    "SelectLastTab",
    "CopySelection",
    "PasteSelection",
    "ExpandSelection",
];

fn simple_binding(row: &BindingRow, mouse: bool) -> bool {
    let trigger = if mouse { "mouse" } else { "key" };
    if row
        .keys()
        .any(|key| ![trigger, "mods", "mode", "action", "chars"].contains(&key.as_str()))
    {
        return false;
    }
    let Some(event) = row.get(trigger) else {
        return false;
    };
    if let Some(num) = event.as_u64() {
        if num
            > if mouse {
                u16::MAX as u64
            } else {
                u32::MAX as u64
            }
        {
            return false;
        }
    } else if let Some(text) = event.as_str() {
        if text.is_empty() || text.chars().any(char::is_control) {
            return false;
        }
        if mouse
            && ![
                "Left",
                "Right",
                "Middle",
                "Back",
                "Forward",
                "WheelUp",
                "WheelDown",
            ]
            .contains(&text)
        {
            return false;
        }
    } else {
        return false;
    }
    for (field, allowed) in [
        (
            "mods",
            &["Command", "Control", "Option", "Super", "Shift", "Alt"][..],
        ),
        (
            "mode",
            &["AppCursor", "AppKeypad", "Search", "Alt", "Vi"][..],
        ),
    ] {
        if let Some(value) = row.get(field) {
            let Some(text) = value.as_str() else {
                return false;
            };
            if !text.is_empty() {
                let parts = text.split('|').map(str::trim).collect::<Vec<_>>();
                if parts.iter().any(|part| {
                    !allowed.contains(&if field == "mode" {
                        part.trim_start_matches('~')
                    } else {
                        part
                    })
                }) {
                    return false;
                }
                if field == "mode"
                    && parts.iter().any(|part| {
                        if let Some(excluded) = part.strip_prefix('~') {
                            parts.contains(&excluded)
                        } else {
                            parts.contains(&format!("~{part}").as_str())
                        }
                    })
                {
                    return false;
                }
            }
        }
    }
    match (row.get("action"), row.get("chars")) {
        (Some(action), None) => action.as_str().is_some_and(|action| {
            BINDING_ACTIONS.contains(&action) && (mouse || action != "ExpandSelection")
        }),
        (None, Some(chars)) => chars.is_string(),
        _ => false,
    }
}

fn validate_bindings(old: &[BindingRow], new: &[BindingRow], mouse: bool) -> Result<()> {
    if old == new {
        return Ok(());
    }
    let retained = old
        .iter()
        .filter(|row| !simple_binding(row, mouse))
        .collect::<Vec<_>>();
    let present = new
        .iter()
        .filter(|row| !simple_binding(row, mouse))
        .collect::<Vec<_>>();
    ensure!(
        retained == present,
        "unsupported or command bindings are read-only"
    );
    Ok(())
}

impl ConfigGraph {
    pub fn load_default() -> Result<Self> {
        load::load_default()
    }
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        load::load(path.as_ref())
    }

    fn from_root(root: &Path) -> Result<Self> {
        let requested_root = std::path::absolute(root)?;
        let root_path = normalized(&requested_root)?;
        let loaded = collect(&root_path, &Documents::new(), Documents::new())?;
        let read_only = read_only(&root_path);
        Ok(Self {
            root_path: root_path.clone(),
            base_path: loaded.base_path,
            active_theme_path: loaded.theme_path,
            merged: loaded.merged.clone(),
            baseline: loaded.merged.clone(),
            saved: loaded.merged,
            originals: loaded.originals.clone(),
            order: loaded.order,
            staged: Documents::new(),
            read_only,
            warnings: loaded.warnings,
            dirty: false,
            protected: BTreeSet::new(),
            shared_sources: BTreeSet::new(),
            root_identity: root_identity(&root_path)?,
            identities: loaded
                .originals
                .keys()
                .map(|p| Ok((p.clone(), root_identity(p)?)))
                .collect::<Result<_>>()?,
            references: loaded.references,
            aliases: loaded.aliases,
            requested_root,
            epoch: revision::next_epoch(),
            draft_counter: 0,
        })
    }

    pub fn create(path: impl AsRef<Path>) -> Result<Self> {
        let requested_root = std::path::absolute(path.as_ref())?;
        let root_path = normalized(&requested_root)?;
        ensure!(
            root_path.extension().is_some_and(|value| value == "toml"),
            "choose a TOML file"
        );
        ensure!(
            !root_path.exists(),
            "configuration already exists: {}",
            root_path.display()
        );
        ensure!(
            !read_only(&root_path),
            "configuration directory is read-only"
        );
        let staged = Documents::from([(root_path.clone(), Some(String::new()))]);
        let loaded = collect(&root_path, &staged, Documents::new())?;
        Ok(Self {
            root_path: root_path.clone(),
            base_path: None,
            active_theme_path: None,
            merged: loaded.merged.clone(),
            baseline: loaded.merged.clone(),
            saved: loaded.merged,
            originals: loaded.originals.clone(),
            order: loaded.order,
            staged,
            read_only: false,
            warnings: loaded.warnings,
            dirty: true,
            protected: BTreeSet::new(),
            shared_sources: BTreeSet::new(),
            root_identity: root_identity(&root_path)?,
            identities: loaded
                .originals
                .keys()
                .map(|p| Ok((p.clone(), root_identity(p)?)))
                .collect::<Result<_>>()?,
            references: loaded.references,
            aliases: loaded.aliases,
            requested_root,
            epoch: revision::next_epoch(),
            draft_counter: 0,
        })
    }

    pub fn reload(&mut self) -> Result<()> {
        let mut next = Self::load(&self.requested_root)?;
        next.protected = self.protected.clone();
        next.protect_shared_files(self.shared_sources.iter().cloned())?;
        *self = next;
        Ok(())
    }
    pub fn save(&mut self) -> Result<()> {
        save::save(self)
    }
    pub fn root_dir(&self) -> &Path {
        self.root_path.parent().unwrap_or_else(|| Path::new("."))
    }
    pub fn config_dir(&self) -> PathBuf {
        self.root_dir().to_path_buf()
    }
    pub fn current_imports(&self) -> Vec<String> {
        self.merged.general.import.clone()
    }
    pub fn backups(&self) -> Vec<String> {
        save::backups(self)
    }
    pub fn file_status(&self, path: &Path) -> (bool, bool, bool) {
        let exists = path.is_file();
        (
            exists,
            exists && !self.path_read_only(path),
            self.staged.contains_key(path),
        )
    }

    pub fn protect_presets(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Result<()> {
        self.protect_files(paths)
    }
    /// Protection keys use the same canonical identity as loaded graph paths.
    /// In particular macOS temp/home paths may be aliases through /var or
    /// other symlink parents. Resolve all inputs before extending the set so
    /// a failed normalization cannot leave a partially protected graph.
    pub fn protect_files(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Result<()> {
        let canonical = paths
            .into_iter()
            .map(|path| normalized(&path))
            .collect::<Result<BTreeSet<_>>>()?;
        self.protected.extend(canonical);
        Ok(())
    }
    pub fn shared_source_paths(&self) -> &BTreeSet<PathBuf> {
        &self.shared_sources
    }
    pub fn protect_shared_files(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Result<()> {
        let paths = paths
            .into_iter()
            .map(|path| normalized(&path))
            .collect::<Result<BTreeSet<_>>>()?;
        ensure!(
            paths
                .iter()
                .all(|p| p != &self.root_path && self.order.contains(p)),
            "registered shared source is absent from the graph"
        );
        self.protected.extend(paths.iter().cloned());
        self.shared_sources.extend(paths);
        Ok(())
    }
    fn path_read_only(&self, path: &Path) -> bool {
        read_only(path) || self.protected.contains(path)
    }

    pub fn current_theme_fragment(&self) -> ThemeDocumentConfig {
        ThemeDocumentConfig {
            window: Some(self.merged.window.clone()),
            font: Some(ThemeFontConfig::from_font(&self.merged.font)),
            colors: Some(self.merged.colors.clone()),
        }
    }

    fn working(&self, path: &Path) -> Result<Option<String>> {
        if let Some(raw) = self.staged.get(path) {
            return Ok(raw.clone());
        }
        if let Some(raw) = self.originals.get(path) {
            return Ok(raw.clone());
        }
        disk_read(path)
    }

    fn refresh(&mut self) -> Result<()> {
        let loaded = collect(&self.root_path, &self.staged, self.originals.clone())?;
        ensure!(
            self.shared_sources.iter().all(|p| loaded.order.contains(p)),
            "shared baseline cannot be removed or rebound; create an independent copy instead"
        );
        for path in loaded.originals.keys() {
            if !self.identities.contains_key(path) {
                self.identities.insert(path.clone(), root_identity(path)?);
            }
        }
        self.references = loaded.references;
        self.aliases.extend(loaded.aliases);
        self.originals = loaded.originals;
        self.order = loaded.order;
        self.baseline = loaded.merged;
        self.base_path = loaded.base_path;
        self.active_theme_path = loaded.theme_path;
        self.warnings = loaded.warnings;
        self.staged.retain(|path, _| {
            self.originals.get(path).is_some_and(Option::is_some) || self.order.contains(path)
        });
        Ok(())
    }

    fn stage_imports(&mut self, imports: &[String]) -> Result<()> {
        if self.baseline.general.import == imports {
            return Ok(());
        }
        let root = self.working(&self.root_path)?.context("root missing")?;
        let mut doc: DocumentMut = root.parse()?;
        save::set_value(
            &mut doc,
            &import_key(&parse(&root, &self.root_path)?),
            &serde_json::to_value(imports)?,
        )?;
        self.staged
            .insert(self.root_path.clone(), Some(doc.to_string()));
        self.refresh()
    }

    pub fn update(&mut self, mut merged: EditorConfig) -> Result<()> {
        if merged.font.normal.family != self.merged.font.normal.family {
            let new_family = merged.font.normal.family.clone();
            for (name, actual, prior) in [
                ("bold", &mut merged.font.bold, &self.merged.font.bold),
                ("italic", &mut merged.font.italic, &self.merged.font.italic),
                (
                    "bold_italic",
                    &mut merged.font.bold_italic,
                    &self.merged.font.bold_italic,
                ),
            ] {
                if actual.family == prior.family
                    && !self.order.iter().any(|path| {
                        self.working(path)
                            .ok()
                            .flatten()
                            .and_then(|raw| parse(&raw, path).ok())
                            .and_then(|doc| {
                                doc.get("font")
                                    .and_then(|v| v.get(name))
                                    .and_then(|v| v.get("family"))
                                    .cloned()
                            })
                            .is_some()
                    })
                {
                    actual.family = new_family.clone();
                }
            }
        }
        let mut next = self.clone();
        next.validate(&merged)?;
        if merged.general.import != self.baseline.general.import {
            ensure!(
                merged.keyboard.bindings == self.baseline.keyboard.bindings
                    && merged.mouse.bindings == self.baseline.mouse.bindings,
                "save or discard pending binding edits before changing the import list"
            );
            next.stage_imports(&merged.general.import)?;
            let mut result = serde_json::to_value(&next.baseline)?;
            overlay_changes(
                &serde_json::to_value(&self.baseline)?,
                &serde_json::to_value(&merged)?,
                &mut result,
            );
            next.merged = serde_json::from_value(result)?;
        } else {
            next.merged = merged;
        }
        next.dirty = next.merged != next.saved || !next.staged.is_empty();
        next.draft_counter = self.draft_counter.wrapping_add(1);
        *self = next;
        Ok(())
    }

    fn replace_import(&self, old: Option<&Path>, new: &Path) -> Result<Vec<String>> {
        let mut imports = self.current_imports();
        let next = load::format_import_path(self.root_dir(), new);
        if let Some(old) = old
            && let Some(index) = imports.iter().rposition(|entry| {
                load::resolve_import_path(&self.root_path, entry)
                    .and_then(|p| normalized(&p))
                    .is_ok_and(|path| path == old)
            })
        {
            imports[index] = next;
            return Ok(imports);
        }
        if !imports.contains(&next) {
            imports.push(next);
        }
        Ok(imports)
    }

    pub fn set_base(&mut self, path: impl AsRef<Path>) -> Result<()> {
        let path = normalized(path.as_ref())?;
        ensure!(
            path != self.root_path,
            "cannot import the root configuration"
        );
        let mut next = self.clone();
        if next.working(&path)?.is_none() {
            ensure!(
                path.extension().is_some_and(|v| v == "toml"),
                "choose a TOML file"
            );
            next.staged
                .insert(path.clone(), Some("[scrolling]\n".to_owned()));
        }
        let mut merged = self.merged.clone();
        merged.general.import = next.replace_import(next.base_path.as_deref(), &path)?;
        next.update(merged)?;
        next.base_path = Some(path);
        next.draft_counter = self.draft_counter.wrapping_add(1);
        *self = next;
        Ok(())
    }

    pub fn set_theme(&mut self, path: impl AsRef<Path>) -> Result<()> {
        let path = normalized(path.as_ref())?;
        match self.working(&path)? {
            Some(raw) => self.stage_theme(path, &raw, false),
            None => {
                ensure!(
                    path.extension().is_some_and(|v| v == "toml"),
                    "choose a TOML file"
                );
                self.stage_theme(path, "[colors]\n", true)
            }
        }
    }

    pub fn stage_theme(&mut self, path: PathBuf, raw: &str, copy: bool) -> Result<()> {
        ensure!(
            !self.read_only,
            "configuration is read-only; create a user copy first"
        );
        let path = normalized(&path)?;
        ensure!(
            path != self.root_path && self.base_path.as_ref() != Some(&path),
            "theme path must be distinct from root and base"
        );
        let source = parse_theme(raw, &path)?;
        let fields = explicit_fields(raw)?;
        ensure!(
            source.window.is_some() || source.font.is_some() || source.colors.is_some(),
            "theme has no supported appearance settings"
        );
        let mut next = self.clone();
        if copy {
            let replaces_pending = next.active_theme_path.as_ref() == Some(&path)
                && next.originals.get(&path) == Some(&None)
                && !path.exists();
            ensure!(
                next.working(&path)?.is_none() || replaces_pending,
                "theme copy already exists: {}",
                path.display()
            );
            ensure!(
                imports(&toml::from_str(raw)?)?.is_empty(),
                "copying a theme with nested imports requires selecting an independent theme"
            );
            next.staged.insert(path.clone(), Some(raw.to_owned()));
        }
        // Recheck the previous role against the staged snapshot instead of
        // trusting an inferred or manually assigned path. Never remove mixed
        // imports on a subsequent theme choice, even within the same draft.
        let mut previous_theme = next.active_theme_path.as_deref();
        if let Some(old) = previous_theme
            && (next.base_path.as_deref() == Some(old)
                || next.working(old)?.is_some_and(|raw| {
                    parse(&raw, old).map_or(true, |value| !replaceable_theme(old, &value))
                }))
        {
            previous_theme = None;
        }
        let imports = next.replace_import(previous_theme, &path)?;
        next.stage_imports(&imports)?;
        next.refresh()?;
        ensure!(
            next.baseline.keyboard.bindings == self.baseline.keyboard.bindings
                && next.baseline.mouse.bindings == self.baseline.mouse.bindings,
            "switching this theme would change shortcut bindings in an imported file; choose an appearance-only theme"
        );
        // Only apply keys actually present in the source. Retain edited/non-theme
        // values and missing appearance sections, rather than fill preset defaults.
        let source_json = serde_json::to_value(source)?;
        let mut desired = serde_json::to_value(&self.merged)?;
        for field in fields {
            let keys: Vec<_> = field.split('.').collect();
            if !matches!(keys.first().copied(), Some("window" | "font" | "colors")) {
                continue;
            }
            set_json_path(&mut desired, &source_json, &keys);
        }
        next.merged = serde_json::from_value(desired)?;
        next.merged.general.import = imports;
        next.active_theme_path = Some(path);
        next.dirty = next.merged != next.saved || !next.staged.is_empty();
        next.draft_counter = self.draft_counter.wrapping_add(1);
        *self = next;
        Ok(())
    }

    pub fn copy_to_user(&mut self, path: impl AsRef<Path>) -> Result<()> {
        ensure!(
            self.is_complete(),
            "cannot copy an incomplete configuration graph"
        );
        let mut next = Self::create(path)?;
        let copy_dir = next.root_dir().join("alacritty-config-ui-imports");
        let mut copies = BTreeMap::<PathBuf, PathBuf>::new();
        copies.insert(self.root_path.clone(), next.root_path.clone());
        for path in &self.order {
            if path == &self.root_path || copies.contains_key(path) {
                continue;
            }
            let file = path
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or("import.toml");
            let mut i = copies.len();
            let destination = loop {
                let candidate = copy_dir.join(format!("{i}-{file}"));
                if !candidate.exists() && !copies.values().any(|v| v == &candidate) {
                    break candidate;
                }
                i += 1;
            };
            copies.insert(path.clone(), destination);
        }
        let mut translated = Vec::new();
        for (from, to) in &copies {
            let raw = self
                .working(from)?
                .with_context(|| format!("configuration not found: {}", from.display()))?;
            let prior = imports(&parse(&raw, from)?)?;
            let imports = prior
                .iter()
                .map(|import| {
                    let origin = normalized(&load::resolve_import_path(from, import)?)?;
                    let dest = copies.get(&origin).unwrap_or(&origin);
                    Ok(load::format_import_path(
                        to.parent().unwrap_or_else(|| Path::new(".")),
                        dest,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            let mut doc: DocumentMut = raw.parse()?;
            if prior != imports {
                save::set_value(
                    &mut doc,
                    &import_key(&parse(&raw, from)?),
                    &serde_json::to_value(&imports)?,
                )?;
            }
            if from == &self.root_path {
                translated = imports;
            }
            next.staged.insert(to.clone(), Some(doc.to_string()));
        }
        next.refresh()?;
        next.merged = self.merged.clone();
        next.merged.general.import = translated;
        next.dirty = true;
        next.draft_counter = self.draft_counter.wrapping_add(1);
        *self = next;
        Ok(())
    }

    pub fn restore_backup(&mut self, path: impl AsRef<Path>) -> Result<()> {
        save::restore(self, path.as_ref())
    }

    fn validate(&self, merged: &EditorConfig) -> Result<()> {
        let old = &self.baseline;
        validate_bindings(&old.keyboard.bindings, &merged.keyboard.bindings, false)?;
        validate_bindings(&old.mouse.bindings, &merged.mouse.bindings, true)?;
        if old.scrolling.history != merged.scrolling.history {
            ensure!(
                merged.scrolling.history <= 100_000,
                "scrollback history must be <= 100000"
            );
        }
        if old.window.opacity != merged.window.opacity {
            ensure!(
                (0.0..=1.0).contains(&merged.window.opacity),
                "opacity must be between 0 and 1"
            );
        }
        if old.font.size != merged.font.size {
            ensure!(
                merged.font.size.is_finite() && merged.font.size > 0.0,
                "font size must be positive"
            );
        }
        if old.cursor.thickness != merged.cursor.thickness {
            ensure!(
                (0.0..=1.0).contains(&merged.cursor.thickness),
                "cursor thickness must be between 0 and 1"
            );
        }
        if old.cursor.blink_interval != merged.cursor.blink_interval {
            ensure!(
                merged.cursor.blink_interval <= 9_007_199_254_740_991,
                "cursor blink interval exceeds JavaScript safe integer range"
            );
        }
        if old.cursor.blink_timeout != merged.cursor.blink_timeout {
            ensure!(
                merged.cursor.blink_timeout <= 255,
                "cursor blink timeout must be 0–255 seconds"
            );
        }
        if old.window.dimensions != merged.window.dimensions {
            ensure!(
                merged.window.dimensions.columns != 1,
                "startup columns must be zero or at least two"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::ConfigGraph;

    fn write_fixture(temp_dir: &TempDir) -> std::path::PathBuf {
        let root = temp_dir.path().join("alacritty.toml");
        let base = temp_dir.path().join("base.toml");
        let themes_dir = temp_dir.path().join("themes");
        let theme = themes_dir.join("night-calm.toml");

        fs::create_dir_all(&themes_dir).unwrap();
        fs::write(
            &root,
            r##"[general]
import = ["base.toml", "themes/night-calm.toml"]
live_config_reload = true
"##,
        )
        .unwrap();
        fs::write(
            &base,
            r##"[scrolling]
history = 20000
multiplier = 3

[font]
builtin_box_drawing = true

[cursor]
style = { shape = "Beam", blinking = "Off" }
vi_mode_style = "None"
unfocused_hollow = true
thickness = 0.16

[selection]
semantic_escape_chars = ",│`|:\"' ()[]{}<>\t"
save_to_clipboard = false
"##,
        )
        .unwrap();
        fs::write(
            &theme,
            r##"[window]
padding = { x = 12, y = 10 }
dynamic_padding = true
decorations = "Buttonless"
opacity = 0.92
blur = true
option_as_alt = "OnlyLeft"
dynamic_title = true

[font]
normal = { family = "JetBrainsMono Nerd Font Mono", style = "Regular" }
bold = { family = "JetBrainsMono Nerd Font Mono", style = "Bold" }
italic = { family = "JetBrainsMono Nerd Font Mono", style = "Italic" }
bold_italic = { family = "JetBrainsMono Nerd Font Mono", style = "Bold Italic" }
size = 13.5

[colors]
draw_bold_text_with_bright_colors = true

[colors.primary]
background = "#0F111A"
foreground = "#C5D1EB"
dim_foreground = "#8A93A8"
bright_foreground = "#E6EDF7"

[colors.cursor]
text = "CellBackground"
cursor = "#89DDFF"

[colors.selection]
text = "CellForeground"
background = "#273244"

[colors.normal]
black = "#1B1F2A"
red = "#F07178"
green = "#A6DA95"
yellow = "#EBCB8B"
blue = "#7AA2F7"
magenta = "#C099FF"
cyan = "#7FDBCA"
white = "#C5D1EB"

[colors.bright]
black = "#3A4154"
red = "#FF8F97"
green = "#B8F0B0"
yellow = "#F5D7A1"
blue = "#8AB4FF"
magenta = "#D2A6FF"
cyan = "#94F0E0"
white = "#E6EDF7"
"##,
        )
        .unwrap();

        root
    }

    #[test]
    fn load_merges_root_base_and_theme() {
        let temp_dir = TempDir::new().unwrap();
        let root = write_fixture(&temp_dir);
        let graph = ConfigGraph::load(&root).unwrap();

        assert_eq!(graph.merged.scrolling.history, 20_000);
        assert_eq!(graph.merged.cursor.thickness, 0.16);
        assert_eq!(graph.merged.window.opacity, 0.92);
        assert_eq!(graph.merged.font.size, 13.5);
        assert_eq!(graph.merged.general.import.len(), 2);
    }

    #[test]
    fn load_detects_theme_by_contents_even_outside_themes_dir() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path().join("alacritty.toml");
        let base = temp_dir.path().join("base.toml");
        let visuals = temp_dir.path().join("visuals.toml");

        fs::write(
            &root,
            r##"[general]
import = ["base.toml", "visuals.toml"]
live_config_reload = true
"##,
        )
        .unwrap();
        fs::write(
            &base,
            r##"[scrolling]
history = 12345
multiplier = 3
"##,
        )
        .unwrap();
        fs::write(
            &visuals,
            r##"[window]
opacity = 0.77

[colors.primary]
background = "#101010"
foreground = "#F0F0F0"
"##,
        )
        .unwrap();

        let graph = ConfigGraph::load(&root).unwrap();

        assert_eq!(graph.base_path, Some(fs::canonicalize(&base).unwrap()));
        assert_eq!(
            graph.active_theme_path,
            Some(fs::canonicalize(&visuals).unwrap())
        );
        assert_eq!(graph.merged.scrolling.history, 12_345);
        assert_eq!(graph.merged.window.opacity, 0.77);
        assert_eq!(graph.merged.colors.primary.background.to_hex(), "#101010");
    }

    #[test]
    fn native_gui_fixture_preserves_mixed_base_and_extra_when_switching_themes() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("alacritty.toml");
        let base = temp.path().join("base.toml");
        let extra = temp.path().join("extra.toml");
        let first = temp.path().join("themes/custom/first.toml");
        let second = temp.path().join("themes/custom/second.toml");
        let root_raw =
            "# root note\n[general]\nimport = [\"base.toml\", \"extra.toml\"] # import note\n";
        let base_raw = "# base note\n[font]\nsize = 13.0\n[cursor]\nblink_interval = 600\n";
        let extra_raw = "[env]\nKEEP='untouched' # extra note\n";
        fs::write(&root, root_raw).unwrap();
        fs::write(&base, base_raw).unwrap();
        fs::write(&extra, extra_raw).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.base_path, Some(fs::canonicalize(&base).unwrap()));
        assert_eq!(graph.active_theme_path, None);

        let first_raw = "[colors.primary]\nbackground='#123456' # theme note\n";
        let second_raw = "[colors.primary]\nbackground='#abcdef' # second note\n";
        graph.stage_theme(first.clone(), first_raw, true).unwrap();
        assert_eq!(
            graph.current_imports(),
            ["base.toml", "extra.toml", "themes/custom/first.toml"]
        );
        assert_eq!(fs::read_to_string(&root).unwrap(), root_raw);
        assert!(!first.exists());
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&first).unwrap(), first_raw);
        assert_eq!(fs::read_to_string(&base).unwrap(), base_raw);
        assert_eq!(fs::read_to_string(&extra).unwrap(), extra_raw);
        let first_root = fs::read_to_string(&root).unwrap();
        assert!(first_root.contains("# root note"));
        assert!(first_root.contains("# import note"));
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(
            graph.active_theme_path,
            Some(fs::canonicalize(&first).unwrap())
        );
        assert_eq!(graph.merged.font.size, 13.0);
        assert_eq!(graph.merged.cursor.blink_interval, 600);
        graph.stage_theme(second.clone(), second_raw, true).unwrap();
        assert_eq!(
            graph.current_imports(),
            ["base.toml", "extra.toml", "themes/custom/second.toml"]
        );
        assert!(!second.exists());
        assert_eq!(fs::read_to_string(&root).unwrap(), first_root);
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&base).unwrap(), base_raw);
        assert_eq!(fs::read_to_string(&extra).unwrap(), extra_raw);
        assert_eq!(fs::read_to_string(&first).unwrap(), first_raw);
        assert_eq!(fs::read_to_string(&second).unwrap(), second_raw);
        let graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(
            graph.active_theme_path,
            Some(fs::canonicalize(&second).unwrap())
        );
        assert_eq!(graph.merged.font.size, 13.0);
        assert_eq!(graph.merged.cursor.blink_interval, 600);
        assert_eq!(graph.merged.colors.primary.background.to_hex(), "#ABCDEF");
    }

    #[test]
    fn mixed_theme_directory_imports_are_not_replaceable() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("alacritty.toml");
        let themes = temp.path().join("themes");
        fs::create_dir(&themes).unwrap();
        let mixed = themes.join("mixed.toml");
        let nested = themes.join("nested.toml");
        let base = temp.path().join("base.toml");
        let next = themes.join("next.toml");
        let root_raw = "[general]\nimport=['base.toml','themes/mixed.toml']\n";
        let base_raw = "[font]\nsize=13.0\n";
        let mixed_raw = "[general]\nimport=['nested.toml']\n[colors.primary]\nbackground='#123456'\n[future]\nkey='keep' # unknown\n";
        let nested_raw = "[cursor]\nblink_interval=600\n";
        fs::write(&root, root_raw).unwrap();
        fs::write(&base, base_raw).unwrap();
        fs::write(&mixed, mixed_raw).unwrap();
        fs::write(&nested, nested_raw).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.base_path, Some(fs::canonicalize(&base).unwrap()));
        assert_eq!(graph.active_theme_path, None);
        // Manually selecting a mixed import as a theme is rejected without writes.
        assert!(graph.set_theme(&mixed).is_err());
        assert!(!graph.dirty);
        assert_eq!(fs::read_to_string(&root).unwrap(), root_raw);
        // Defensive regression: even a stale role from an earlier draft may not
        // displace a mixed import with additional user settings.
        graph.active_theme_path = Some(fs::canonicalize(&mixed).unwrap());
        graph
            .stage_theme(
                next.clone(),
                "[colors.primary]\nbackground='#abcdef'\n",
                true,
            )
            .unwrap();
        assert_eq!(
            graph.current_imports(),
            ["base.toml", "themes/mixed.toml", "themes/next.toml"]
        );
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&mixed).unwrap(), mixed_raw);
        assert_eq!(fs::read_to_string(&nested).unwrap(), nested_raw);
        assert_eq!(fs::read_to_string(&base).unwrap(), base_raw);
        let graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.merged.cursor.blink_interval, 600);
        assert_eq!(graph.merged.font.size, 13.0);
        assert_eq!(
            graph.active_theme_path,
            Some(fs::canonicalize(&next).unwrap())
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_alias_resolves_existing_and_new_theme_paths_to_one_identity() {
        let temp = TempDir::new().unwrap();
        let real = temp.path().join("real");
        let alias = temp.path().join("alias");
        fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let root = real.join("alacritty.toml");
        let base = real.join("base.toml");
        fs::write(&root, "[general]\nimport=['base.toml']\n").unwrap();
        fs::write(&base, "[font]\nsize=13.0\n[cursor]\nblink_interval=600\n").unwrap();
        let mut graph = ConfigGraph::load(alias.join("alacritty.toml")).unwrap();
        assert_eq!(graph.root_path, fs::canonicalize(&root).unwrap());
        assert_eq!(graph.base_path, Some(fs::canonicalize(&base).unwrap()));
        let target_alias = alias.join("themes/custom/alias-theme.toml");
        graph
            .stage_theme(
                target_alias.clone(),
                "[colors.primary]\nbackground='#123456'\n",
                true,
            )
            .unwrap();
        assert!(!target_alias.exists());
        graph.save().unwrap();
        let target = real.join("themes/custom/alias-theme.toml");
        assert_eq!(
            fs::canonicalize(&target_alias).unwrap(),
            fs::canonicalize(&target).unwrap()
        );
        assert_eq!(
            graph.active_theme_path,
            Some(fs::canonicalize(&target).unwrap())
        );
        assert_eq!(
            graph.current_imports(),
            ["base.toml", "themes/custom/alias-theme.toml"]
        );
    }

    #[test]
    fn save_updates_only_owning_documents() {
        let temp_dir = TempDir::new().unwrap();
        let root = write_fixture(&temp_dir);
        let base_path = temp_dir.path().join("base.toml");
        let theme_path = temp_dir.path().join("themes/night-calm.toml");

        let original_root = fs::read_to_string(&root).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        graph.merged.scrolling.history = 42_000;
        graph.merged.window.opacity = 0.85;
        graph.save().unwrap();

        let saved_root = fs::read_to_string(&root).unwrap();
        let saved_base = fs::read_to_string(&base_path).unwrap();
        let saved_theme = fs::read_to_string(&theme_path).unwrap();

        assert_eq!(saved_root, original_root);
        assert!(saved_base.contains("history = 42000"));
        assert!(saved_theme.contains("opacity = 0.85"));
    }

    #[test]
    fn activating_new_theme_updates_imports() {
        let temp_dir = TempDir::new().unwrap();
        let root = write_fixture(&temp_dir);
        let mut graph = ConfigGraph::load(&root).unwrap();
        let custom_path = temp_dir.path().join("themes/custom/test-theme.toml");

        let mut fragment = graph.current_theme_fragment();
        fragment.colors.as_mut().unwrap().primary.background = "#101010".parse().unwrap();
        graph
            .stage_theme(
                custom_path.clone(),
                &toml::to_string(&fragment).unwrap(),
                true,
            )
            .unwrap();
        graph.save().unwrap();

        let saved_root = fs::read_to_string(&root).unwrap();
        let saved_theme = fs::read_to_string(&custom_path).unwrap();
        assert!(saved_root.contains("themes/custom/test-theme.toml"));
        assert!(saved_theme.contains("background = \"#101010\""));
    }
    #[test]
    fn single_file_inline_table_preserves_unknown_comments_and_only_changes_target() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("one.toml");
        let original = r#"# untouched
window = {
   opacity = 0.92, # target comment
   future = { feature = true, },
   padding = { x = 4, y = 5 }, # sibling
}
[env]
FOO = "literal"
"#;
        fs::write(&path, original).unwrap();
        let mut graph = ConfigGraph::load(&path).unwrap();
        let mut draft = graph.merged.clone();
        draft.window.opacity = 0.75;
        graph.update(draft).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        graph.save().unwrap();
        let result = fs::read_to_string(&path).unwrap();
        assert_eq!(result, original.replace("opacity = 0.92", "opacity = 0.75"));
        assert_eq!(
            ConfigGraph::load(&path).unwrap().merged.window.opacity,
            0.75
        );
        assert!(!graph.dirty);
    }

    #[test]
    fn imports_nested_and_root_override_are_respected() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        let base = temp.path().join("base.toml");
        let nested = temp.path().join("nested.toml");
        let extra = temp.path().join("extra.toml");
        let root_raw = r#"[general]
import = ["base.toml", "extra.toml"] # keep import
[window]
opacity = 0.8
"#;
        let base_raw = r#"[general]
import = ["nested.toml"]
[scrolling]
history = 23000
"#;
        fs::write(&root, root_raw).unwrap();
        fs::write(&base, base_raw).unwrap();
        fs::write(&nested, "[window]\nopacity=0.2\n[font]\nsize=14\n").unwrap();
        fs::write(&extra, "[env]\nABC='abc' # extras\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.merged.window.opacity, 0.8);
        assert_eq!(graph.merged.font.size, 14.0);
        let mut draft = graph.merged.clone();
        draft.window.opacity = 0.5;
        draft.font.size = 13.;
        graph.update(draft).unwrap();
        graph.save().unwrap();
        assert_eq!(
            fs::read_to_string(&root).unwrap(),
            root_raw.replace("opacity = 0.8", "opacity = 0.5")
        );
        assert_eq!(fs::read_to_string(&base).unwrap(), base_raw);
        assert!(fs::read_to_string(&nested).unwrap().contains("size=13.0"));
        assert_eq!(
            fs::read_to_string(&extra).unwrap(),
            "[env]\nABC='abc' # extras\n"
        );
    }

    #[test]
    fn theme_copy_stages_without_writes_preserves_preset_and_existing_settings() {
        let temp = TempDir::new().unwrap();
        let root = write_fixture(&temp);
        let theme_root = temp.path().join("themes/custom");
        let target = theme_root.join("new.toml");
        let preset = temp.path().join("preset.toml");
        let raw =
            "[colors.primary]\nbackground='#123456' # preset note\n[colors]\nfuture='untouched'\n";
        fs::write(&preset, raw).unwrap();
        let old_theme = temp.path().join("themes/night-calm.toml");
        let old_raw = fs::read_to_string(&old_theme).unwrap();
        let old_root = fs::read_to_string(&root).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        graph.stage_theme(target.clone(), raw, true).unwrap();
        assert!(!target.exists());
        assert!(!theme_root.exists());
        assert!(graph.dirty);
        assert_eq!(graph.merged.font.size, 13.5);
        assert_eq!(fs::read_to_string(&root).unwrap(), old_root);
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&preset).unwrap(), raw);
        assert_eq!(fs::read_to_string(&old_theme).unwrap(), old_raw);
        let saved = fs::read_to_string(&target).unwrap();
        assert!(saved.contains("# preset note"));
        assert!(saved.contains("future='untouched'"));
        assert_eq!(graph.merged.colors.primary.background.to_hex(), "#123456");
        assert_eq!(graph.merged.font.size, 13.5);
        assert_eq!(
            graph.active_theme_path,
            Some(fs::canonicalize(&target).unwrap())
        );
    }

    #[test]
    fn explicit_save_conflict_prevents_all_writes() {
        let temp = TempDir::new().unwrap();
        let root = write_fixture(&temp);
        let base = temp.path().join("base.toml");
        let theme = temp.path().join("themes/night-calm.toml");
        let old_theme = fs::read_to_string(&theme).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.scrolling.history = 333;
        draft.window.opacity = 0.3;
        graph.update(draft).unwrap();
        fs::write(&base, "[scrolling]\nhistory=777\n").unwrap();
        assert!(
            graph
                .save()
                .unwrap_err()
                .to_string()
                .contains("changed on disk")
        );
        assert!(graph.dirty);
        assert_eq!(
            fs::read_to_string(&base).unwrap(),
            "[scrolling]\nhistory=777\n"
        );
        assert_eq!(fs::read_to_string(&theme).unwrap(), old_theme);
        assert!(graph.backups().is_empty());
    }

    #[test]
    fn new_theme_conflicts_with_file_created_after_stage() {
        let temp = TempDir::new().unwrap();
        let root = write_fixture(&temp);
        let target = temp.path().join("themes/new.toml");
        let old_root = fs::read_to_string(&root).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        graph
            .stage_theme(
                target.clone(),
                "[colors.primary]\nforeground='#abcdef'\n",
                true,
            )
            .unwrap();
        fs::write(&target, "# belongs to another process").unwrap();
        assert!(graph.save().is_err());
        assert_eq!(fs::read_to_string(&root).unwrap(), old_root);
        assert_eq!(
            fs::read_to_string(&target).unwrap(),
            "# belongs to another process"
        );
    }

    #[test]
    fn all_extended_fields_round_trip_and_unknown_bindings_survive() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        fs::write(
            &root,
            r##"[window]
opacity = 0.8
[font.normal]
family = "A Font"
[colors.primary]
background = "#123456"
dim_foreground = "#111111"
[colors.cursor]
foreground = "CellForeground" # canonical name
background = "CellBackground"
[keyboard]
bindings = [
    # complex existing binding
    { key = "F9", command = { program = "echo", args = ["sample"] } },
    { key = "C", mods = "Control|Shift", action = "Copy" },
]
[mouse]
bindings = []
"##,
        )
        .unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.merged.font.italic.family, "A Font");
        assert_eq!(graph.merged.font.italic.style, "Italic");
        assert_eq!(
            graph.merged.colors.cursor.text.as_display_string(),
            "CellForeground"
        );
        let mut next = graph.merged.clone();
        next.window.dimensions = crate::config_types::Dimensions {
            columns: 100,
            lines: 30,
        };
        next.window.startup_mode = crate::config_types::StartupMode::Maximized;
        next.window.level = crate::config_types::WindowLevel::AlwaysOnTop;
        next.window.resize_increments = true;
        next.window.title = "New title".to_owned();
        next.font.offset = crate::config_types::Offset { x: 3, y: -4 };
        next.font.glyph_offset = crate::config_types::Offset { x: 2, y: -1 };
        next.cursor.blink_interval = 333;
        next.cursor.blink_timeout = 0;
        next.mouse.hide_when_typing = true;
        next.colors.transparent_background_colors = true;
        next.colors.dim = Some(crate::config_types::NamedColors::default_dim());
        next.colors.primary.dim_foreground = None;
        next.colors.cursor.text = "#112233"
            .parse::<crate::config_types::Rgb>()
            .map(crate::config_types::CellColor::Rgb)
            .unwrap();
        next.colors.vi_mode_cursor.cursor = crate::config_types::CellColor::CellBackground;
        next.colors.search.matches.foreground = crate::config_types::CellColor::CellBackground;
        next.colors.search.focused_match.background = "#00ff00"
            .parse::<crate::config_types::Rgb>()
            .map(crate::config_types::CellColor::Rgb)
            .unwrap();
        next.keyboard.bindings.swap(0, 1);
        next.keyboard.bindings.push(
            serde_json::from_value(serde_json::json!({"key":"K","mods":"Control","chars":"字\n"}))
                .unwrap(),
        );
        next.mouse.bindings.push(
            serde_json::from_value(
                serde_json::json!({"mouse":"WheelUp","mods":"Control","action":"IncreaseFontSize"}),
            )
            .unwrap(),
        );
        graph.update(next.clone()).unwrap();
        graph.save().unwrap();
        assert_eq!(graph.merged, next);
        let raw = fs::read_to_string(&root).unwrap();
        assert!(!raw.contains("dim_foreground"));
        assert!(raw.contains("foreground = \"#112233\" # canonical name"));
        assert!(!raw.contains("text = \"#112233\""));
        assert!(raw.contains("# complex existing binding"));
        assert!(raw.contains("command = { program = \"echo\", args = [\"sample\"] }"));
        assert_eq!(ConfigGraph::load(&root).unwrap().merged, next);
    }

    #[test]
    fn backup_restore_is_staged_and_reversible() {
        let temp = TempDir::new().unwrap();
        let root = write_fixture(&temp);
        let base = temp.path().join("base.toml");
        let old = fs::read_to_string(&base).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut next = graph.merged.clone();
        next.scrolling.history = 111;
        graph.update(next).unwrap();
        graph.save().unwrap();
        assert_ne!(fs::read_to_string(&base).unwrap(), old);
        let backup = graph.backups().first().unwrap().clone();
        graph.restore_backup(backup).unwrap();
        assert_ne!(fs::read_to_string(&base).unwrap(), old);
        assert!(graph.dirty);
        assert_eq!(graph.merged.scrolling.history, 20000);
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&base).unwrap(), old);
        assert!(!graph.dirty);
    }

    #[test]
    fn new_config_is_staged_until_save_and_writable_after_save() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("new").join("alacritty.toml");
        let mut graph = ConfigGraph::create(&path).unwrap();
        assert!(!path.exists());
        assert!(graph.dirty);
        let mut draft = graph.merged.clone();
        draft.window.title = "Created".to_owned();
        graph.update(draft).unwrap();
        graph.save().unwrap();
        assert!(path.exists());
        assert_eq!(graph.merged.window.title, "Created");
        assert!(ConfigGraph::create(&path).is_err());
    }

    #[test]
    fn copy_imports_are_independent_and_source_bytes_remain_untouched() {
        let temp = TempDir::new().unwrap();
        let root = write_fixture(&temp);
        let base = temp.path().join("base.toml");
        let theme = temp.path().join("themes/night-calm.toml");
        let before: Vec<_> = [&root, &base, &theme]
            .iter()
            .map(|path| fs::read_to_string(path).unwrap())
            .collect();
        let destination = temp.path().join("user/alacritty.toml");
        let mut graph = ConfigGraph::load(&root).unwrap();
        graph.copy_to_user(&destination).unwrap();
        assert!(!destination.exists());
        assert!(graph.dirty);
        let mut draft = graph.merged.clone();
        draft.font.size = 17.;
        graph.update(draft).unwrap();
        graph.save().unwrap();
        assert!(destination.exists());
        assert_eq!(graph.merged.font.size, 17.);
        assert!(
            graph
                .active_theme_path
                .as_ref()
                .unwrap()
                .starts_with(fs::canonicalize(destination.parent().unwrap()).unwrap())
        );
        for (path, raw) in [&root, &base, &theme].iter().zip(before) {
            assert_eq!(fs::read_to_string(path).unwrap(), raw);
        }
    }

    #[test]
    fn cyclic_import_rejected_and_missing_is_diagnosed() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        fs::write(&root, "[general]\nimport=['missing.toml']\n").unwrap();
        let graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.warnings.len(), 1);
        assert_eq!(graph.current_imports(), ["missing.toml"]);
        fs::write(&root, "[general]\nimport=['root.toml']\n").unwrap();
        assert!(
            ConfigGraph::load(&root)
                .err()
                .unwrap()
                .to_string()
                .contains("cyclic")
        );
    }
    #[test]
    fn abandoned_staged_preset_is_not_created_when_saving_later_choice() {
        let temp = TempDir::new().unwrap();
        let root = write_fixture(&temp);
        let first = temp.path().join("themes/first.toml");
        let second = temp.path().join("themes/second.toml");
        let mut graph = ConfigGraph::load(&root).unwrap();
        graph
            .stage_theme(
                first.clone(),
                "[colors.primary]\nbackground='#123456'\n",
                true,
            )
            .unwrap();
        graph
            .stage_theme(
                second.clone(),
                "[colors.primary]\nbackground='#abcdef'\n",
                true,
            )
            .unwrap();
        graph.save().unwrap();
        assert!(!first.exists());
        assert!(second.exists());
        assert_eq!(
            graph.active_theme_path,
            Some(fs::canonicalize(&second).unwrap())
        );
    }
    #[test]
    fn native_validation_rejects_authored_command_and_edited_complex_rows() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        fs::write(
            &root,
            "[keyboard]\nbindings=[{key='A',command={program='sample'}}]\n",
        )
        .unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.keyboard.bindings.clear();
        assert!(graph.update(draft).is_err());
        let mut draft = graph.merged.clone();
        draft.keyboard.bindings.push(
            serde_json::from_value(serde_json::json!({"key":"B","command":{"program":"sample"}}))
                .unwrap(),
        );
        assert!(graph.update(draft).is_err());
        assert!(!graph.dirty);
    }
    #[test]
    fn existing_array_of_binding_tables_can_be_reordered_without_comment_loss() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        fs::write(&root,"# first row\n[[keyboard.bindings]]\nkey = 'A' # key note\naction = 'Copy'\n# second row\n[[keyboard.bindings]]\nkey = 'B'\naction = 'Paste'\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.keyboard.bindings.swap(0, 1);
        graph.update(draft.clone()).unwrap();
        graph.save().unwrap();
        assert_eq!(graph.merged, draft);
        let raw = fs::read_to_string(&root).unwrap();
        assert!(raw.contains("# first row"));
        assert!(raw.contains("# second row"));
        assert!(raw.contains("# key note"));
    }
    #[test]
    fn native_read_only_path_is_detected_and_copy_preserves_file() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        let raw = "[window]\nopacity=0.8\n";
        fs::write(&root, raw).unwrap();
        let mut permissions = fs::metadata(&root).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&root, permissions).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert!(graph.read_only);
        assert!(graph.save().is_err());
        let target = temp.path().join("user.toml");
        graph.copy_to_user(&target).unwrap();
        let mut next = graph.merged.clone();
        next.window.opacity = 0.5;
        graph.update(next).unwrap();
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&root).unwrap(), raw);
        assert_eq!(graph.merged.window.opacity, 0.5);
        // Restore fixture writable bit for cleanup on Windows.
        #[cfg(windows)]
        {
            let mut permissions = fs::metadata(&root).unwrap().permissions();
            permissions.set_readonly(false);
            fs::set_permissions(&root, permissions).unwrap();
        }
    }
    #[test]
    fn theme_with_dim_palette_applies_from_automatic_dim_state() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        fs::write(&root, "[window]\nopacity=0.8\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert!(graph.merged.colors.dim.is_none());
        let raw = "[colors.dim]\nblack='#101010'\nred='#202020'\ngreen='#303030'\nyellow='#404040'\nblue='#505050'\nmagenta='#606060'\ncyan='#707070'\nwhite='#808080'\n";
        let theme = temp.path().join("themes/new.toml");
        graph.stage_theme(theme.clone(), raw, true).unwrap();
        assert_eq!(
            graph.merged.colors.dim.as_ref().unwrap().black.to_hex(),
            "#101010"
        );
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(theme).unwrap(), raw);
        assert_eq!(
            graph.merged.colors.dim.as_ref().unwrap().white.to_hex(),
            "#808080"
        );
    }
    #[test]
    fn startup_dimensions_are_independently_editable_from_zero() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        fs::write(&root, "").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.window.dimensions.columns = 100;
        graph.update(draft).unwrap();
        let mut draft = graph.merged.clone();
        draft.window.dimensions.lines = 27;
        draft.scrolling.multiplier = 0;
        draft.cursor.blink_interval = 1;
        graph.update(draft.clone()).unwrap();
        graph.save().unwrap();
        assert_eq!(graph.merged, draft);
    }
    fn multi_binding_fixture(temp: &TempDir) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = temp.path().join("root.toml");
        let base = temp.path().join("base.toml");
        fs::write(
            &root,
            r#"[general]
import = ["base.toml"]
[keyboard]
bindings = [
  { key = "C", action = "Copy" },
  { key = "D", action = "Paste" },
]
[mouse]
bindings = [{ mouse = "Left", action = "Copy" }]
"#,
        )
        .unwrap();
        fs::write(
            &base,
            r#"[keyboard]
bindings = [
  # first source row
  {key="A", action="Copy"},
  {key="B", action="Paste"},
  # retain complex
  {key="F9", command={program="existing"}},
]
[mouse]
bindings = [{ mouse = "Right", action = "Paste" }]
"#,
        )
        .unwrap();
        (root, base)
    }
    #[test]
    fn multiple_binding_files_concatenate_and_edited_rows_remain_owned() {
        let temp = TempDir::new().unwrap();
        let (root, base) = multi_binding_fixture(&temp);
        let mut graph = ConfigGraph::load(&root).unwrap();
        let keys = graph
            .merged
            .keyboard
            .bindings
            .iter()
            .map(|row| row["key"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(keys, ["A", "B", "F9", "C", "D"]);
        assert_eq!(
            graph
                .merged
                .mouse
                .bindings
                .iter()
                .map(|row| row["mouse"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["Right", "Left"]
        );
        let mut draft = graph.merged.clone();
        draft.keyboard.bindings[0].insert("action".to_owned(), serde_json::json!("Paste"));
        draft.keyboard.bindings.swap(0, 1);
        draft.keyboard.bindings[4].insert("key".to_owned(), serde_json::json!("X"));
        draft
            .keyboard
            .bindings
            .push(serde_json::from_value(serde_json::json!({"key":"Y","action":"Copy"})).unwrap());
        draft.mouse.bindings[0].insert("action".to_owned(), serde_json::json!("ExpandSelection"));
        graph.update(draft.clone()).unwrap();
        graph.save().unwrap();
        assert_eq!(graph.merged, draft);
        let root_raw = fs::read_to_string(&root).unwrap();
        let base_raw = fs::read_to_string(&base).unwrap();
        let root_model: crate::config_types::EditorConfig = toml::from_str(&root_raw).unwrap();
        let base_model: crate::config_types::EditorConfig = toml::from_str(&base_raw).unwrap();
        assert_eq!(
            root_model
                .keyboard
                .bindings
                .iter()
                .map(|row| row["key"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["C", "X", "Y"]
        );
        assert_eq!(
            base_model
                .keyboard
                .bindings
                .iter()
                .map(|row| row["key"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["B", "A", "F9"]
        );
        assert!(base_raw.contains("# retain complex"));
        assert!(base_raw.contains("command={program=\"existing\"}"));
        assert_eq!(root_model.mouse.bindings.len(), 1);
        assert_eq!(base_model.mouse.bindings.len(), 1);
        assert_eq!(base_model.mouse.bindings[0]["action"], "ExpandSelection");
    }
    #[test]
    fn reordering_existing_binding_across_files_fails_without_writes() {
        let temp = TempDir::new().unwrap();
        let (root, base) = multi_binding_fixture(&temp);
        let originals = [
            fs::read_to_string(&root).unwrap(),
            fs::read_to_string(&base).unwrap(),
        ];
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.keyboard.bindings.swap(3, 1);
        graph.update(draft).unwrap();
        assert!(
            graph
                .save()
                .unwrap_err()
                .to_string()
                .contains("across import file boundaries")
        );
        assert!(graph.dirty);
        assert_eq!(fs::read_to_string(&root).unwrap(), originals[0]);
        assert_eq!(fs::read_to_string(&base).unwrap(), originals[1]);
    }
    #[test]
    fn first_new_binding_uses_base_file_when_no_arrays_exist() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        let base = temp.path().join("base.toml");
        fs::write(&root, "[general]\nimport=['base.toml']\n").unwrap();
        fs::write(&base, "[scrolling]\nhistory=1000\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft
            .keyboard
            .bindings
            .push(serde_json::from_value(serde_json::json!({"key":"C","action":"Copy"})).unwrap());
        graph.update(draft).unwrap();
        graph.save().unwrap();
        assert!(fs::read_to_string(&base).unwrap().contains("bindings"));
        assert!(!fs::read_to_string(&root).unwrap().contains("bindings"));
    }
    #[test]
    fn changed_timeout_checks_upstream_byte_range_and_interval_safe_integer() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        fs::write(&root, "[cursor]\nblink_timeout=999\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.cursor.blink_interval = 0;
        // Existing unsupported raw timeout is not silently truncated.
        graph.update(draft.clone()).unwrap();
        graph.save().unwrap();
        assert_eq!(graph.merged.cursor.blink_timeout, 999);
        let mut invalid = draft.clone();
        invalid.cursor.blink_timeout = 256;
        assert!(graph.update(invalid).is_err());
        let mut invalid = draft.clone();
        invalid.cursor.blink_interval = 9_007_199_254_740_992;
        assert!(graph.update(invalid).is_err());
        draft.cursor.blink_timeout = 255;
        draft.cursor.blink_interval = 9_007_199_254_740_991;
        graph.update(draft.clone()).unwrap();
        graph.save().unwrap();
        assert_eq!(graph.merged, draft);
    }
    #[test]
    fn deprecated_root_import_and_reload_precede_general_and_only_effective_keys_are_saved() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        let base = temp.path().join("base.toml");
        let other = temp.path().join("other.toml");
        let original = r#"import = ["base.toml"] # deprecated active
live_config_reload = false # active
[general]
import = ["ignored.toml"] # deprecated top-level wins
live_config_reload = false # inactive
[window]
opacity=0.5
"#;
        fs::write(&root, original).unwrap();
        fs::write(&base, "[scrolling]\nhistory=111\n").unwrap();
        fs::write(&other, "[scrolling]\nhistory=222\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.current_imports(), ["base.toml"]);
        assert_eq!(graph.merged.scrolling.history, 111);
        assert!(!graph.merged.general.live_config_reload);
        assert_eq!(graph.warnings.len(), 2);
        let mut draft = graph.merged.clone();
        draft.general.import = vec!["other.toml".to_owned()];
        draft.general.live_config_reload = true;
        graph.update(draft).unwrap();
        assert_eq!(graph.merged.scrolling.history, 222);
        assert_eq!(fs::read_to_string(&root).unwrap(), original);
        graph.save().unwrap();
        let raw = fs::read_to_string(&root).unwrap();
        assert!(raw.contains("import = [\"other.toml\"] # deprecated active"));
        assert!(raw.contains("live_config_reload = true # active"));
        assert!(raw.contains("import = [\"ignored.toml\"] # deprecated top-level wins"));
        assert!(raw.contains("live_config_reload = false # inactive"));
        assert_eq!(
            fs::read_to_string(&base).unwrap(),
            "[scrolling]\nhistory=111\n"
        );
        assert_eq!(
            fs::read_to_string(&other).unwrap(),
            "[scrolling]\nhistory=222\n"
        );
        assert_eq!(graph.merged.scrolling.history, 222);
        assert!(graph.merged.general.live_config_reload);
    }
    #[test]
    fn imported_deprecated_reload_precedes_root_general_reload() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        let base = temp.path().join("base.toml");
        let nested = temp.path().join("nested.toml");
        let root_raw = "[general]\nimport=['base.toml']\nlive_config_reload=true\n";
        let base_raw = "import = ['nested.toml'] # old nested list\nlive_config_reload = false # effective owner\n[general]\nlive_config_reload = false # inactive\n";
        fs::write(&root, root_raw).unwrap();
        fs::write(&base, base_raw).unwrap();
        fs::write(&nested, "[scrolling]\nhistory=12345\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(graph.current_imports(), ["base.toml"]);
        assert_eq!(graph.merged.scrolling.history, 12345);
        assert!(!graph.merged.general.live_config_reload);
        let mut draft = graph.merged.clone();
        draft.general.live_config_reload = true;
        graph.update(draft).unwrap();
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&root).unwrap(), root_raw);
        assert_eq!(
            fs::read_to_string(&base).unwrap(),
            base_raw.replace("false # effective owner", "true # effective owner")
        );
        assert!(graph.merged.general.live_config_reload);
    }
    #[test]
    fn user_copy_retains_legacy_import_owners_without_migrating_source() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        let base = temp.path().join("base.toml");
        let source = "import=['base.toml'] # legacy\n[general]\nimport=['unselected.toml'] # retain ignored key\n";
        fs::write(&root, source).unwrap();
        fs::write(&base, "[scrolling]\nhistory=111\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let target = temp.path().join("user/root.toml");
        graph.copy_to_user(&target).unwrap();
        assert!(!target.exists());
        graph.save().unwrap();
        let raw = fs::read_to_string(&target).unwrap();
        assert!(raw.contains("alacritty-config-ui-imports/"));
        assert!(raw.contains("# legacy"));
        assert!(raw.contains("import=['unselected.toml'] # retain ignored key"));
        assert_eq!(graph.merged.scrolling.history, 111);
        assert_eq!(fs::read_to_string(&root).unwrap(), source);
    }
}
