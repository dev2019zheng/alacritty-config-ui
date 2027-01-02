//! Read-only source contracts shared by Native Preview Lab and Font Doctor.
//! The graph's raw effective data stays native-only; callers receive a narrow
//! visual projection and explicit font request origins, never raw source TOML.

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use toml::{Table, Value as Toml};

use crate::{
    config_graph::{
        ConfigGraph, GraphRevision, RootIdentity, content_hash, decode_editor_config,
        normalize_color_aliases, normalized, root_identity,
    },
    config_types::{Colors, CursorConfig, EditorConfig, FontConfig, NamedColors, WindowConfig},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    Saved,
    Draft,
    ThemeTrial,
    AutoSlot,
    Builtin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoSlot {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PreviewSource {
    Saved,
    Draft,
    ThemeTrial {
        path: PathBuf,
    },
    AutoSlot {
        slot: AutoSlot,
        draft_colors: Option<Colors>,
    },
    Builtin,
}

// Serde's internally tagged *unit* variants accept extra properties even
// with deny_unknown_fields. The wire-only empty struct variants close that
// hole while keeping the ergonomic native enum unchanged.
impl<'de> Deserialize<'de> for PreviewSource {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(
            tag = "kind",
            rename_all = "camelCase",
            rename_all_fields = "camelCase",
            deny_unknown_fields
        )]
        enum Wire {
            Saved {},
            Draft {},
            ThemeTrial {
                path: PathBuf,
            },
            AutoSlot {
                slot: AutoSlot,
                #[serde(default, deserialize_with = "strict_draft_colors")]
                draft_colors: Option<Colors>,
            },
            Builtin {},
        }
        Ok(match Wire::deserialize(d)? {
            Wire::Saved {} => Self::Saved,
            Wire::Draft {} => Self::Draft,
            Wire::ThemeTrial { path } => Self::ThemeTrial { path },
            Wire::AutoSlot { slot, draft_colors } => Self::AutoSlot { slot, draft_colors },
            Wire::Builtin {} => Self::Builtin,
        })
    }
}

impl PreviewSource {
    pub fn kind(&self) -> SourceKind {
        match self {
            Self::Saved => SourceKind::Saved,
            Self::Draft => SourceKind::Draft,
            Self::ThemeTrial { .. } => SourceKind::ThemeTrial,
            Self::AutoSlot { .. } => SourceKind::AutoSlot,
            Self::Builtin => SourceKind::Builtin,
        }
    }
}

// EditorConfig's serde defaults preserve unknown keys elsewhere. For a new
// local candidate explicitly supplied by the UI, decline unknown values instead.
fn strict_draft_colors<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Colors>, D::Error> {
    use serde::de::Error;
    let Some(candidate) = Option::<serde_json::Value>::deserialize(d)? else {
        return Ok(None);
    };
    let template = Colors {
        dim: Some(NamedColors::default_dim()),
        ..Colors::default()
    };
    let template = serde_json::to_value(template).map_err(Error::custom)?;
    fn valid(candidate: &serde_json::Value, schema: &serde_json::Value, root: bool) -> bool {
        if let Some(table) = candidate.as_object() {
            return schema.as_object().is_some_and(|fields| {
                fields.iter().all(|(key, value)| {
                    table.contains_key(key) || value.is_null() || (root && key == "dim")
                }) && table.iter().all(|(key, value)| {
                    fields.get(key).is_some_and(|expected| {
                        (root && key == "dim" && value.is_null()) || valid(value, expected, false)
                    })
                })
            });
        }
        match schema {
            serde_json::Value::Object(_) | serde_json::Value::Array(_) => false,
            serde_json::Value::Bool(_) => candidate.is_boolean(),
            serde_json::Value::String(_) => candidate.is_string(),
            serde_json::Value::Null => candidate.is_null() || candidate.is_string(),
            serde_json::Value::Number(_) => candidate.is_number(),
        }
    }
    if !valid(&candidate, &template, true) {
        return Err(Error::custom(
            "Auto preview palette must contain only supported color fields",
        ));
    }
    serde_json::from_value(candidate)
        .map(Some)
        .map_err(Error::custom)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceRequest {
    pub source: PreviewSource,
    pub revision: Option<GraphRevision>,
    pub profile_id: Option<String>,
    pub editor_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStamp {
    pub kind: SourceKind,
    pub revision: Option<GraphRevision>,
    pub profile_id: Option<String>,
    pub editor_generation: u64,
    pub source_fingerprint: String,
    pub label: String,
    pub auto_slot: Option<AutoSlot>,
    pub disk_slot: Option<AutoSlot>,
    pub auto_draft: bool,
}

#[derive(Clone, Copy, Debug, PartialOrd, Ord, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FontRole {
    Normal,
    Bold,
    Italic,
    BoldItalic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FamilyOrigin {
    Explicit,
    Inherited,
    Default,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StyleOrigin {
    Explicit,
    Automatic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontRequest {
    pub role: FontRole,
    pub family: String,
    pub style: Option<String>,
    pub family_origin: FamilyOrigin,
    pub style_origin: StyleOrigin,
}

/// The existing app model supplies safe display fallbacks, not proof of native
/// appearance. In particular .font contains modeled styles when omitted in
/// raw sources. Launch only raw_visual and explicitly authorized safety fields.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VisualValues {
    pub colors: Colors,
    pub font: FontConfig,
    pub window: WindowConfig,
    pub cursor: CursorConfig,
}

/// Native-only: raw_visual is an allowlisted TOML table with explicit leaves.
/// No imports, arbitrary maps, source paths, or command-bearing fields.
#[derive(Clone)]
pub struct FrozenSource {
    pub stamp: SourceStamp,
    pub visual: VisualValues,
    pub raw_visual: Toml,
    pub font_requests: Vec<FontRequest>,
}

pub struct ThemeSnapshot {
    pub raw: Toml,
    pub identity: RootIdentity,
    pub content_hash: String,
    pub label: String,
}

pub struct AutoSlotSnapshot {
    pub slot: AutoSlot,
    /// Full saved slot colors table, if the slot is already managed; no raw
    /// contents for a proposed slot. Draft candidate comes from the typed request.
    pub colors: Option<Toml>,
    pub fingerprint: String,
    pub disk_slot: Option<AutoSlot>,
}

pub enum ExtraSource {
    None,
    Theme(ThemeSnapshot),
    Auto(AutoSlotSnapshot),
}

const PALETTE_FIELDS: &[&str] = &[
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];
const WINDOW_VISUAL_FIELDS: &[&str] = &[
    "padding",
    "dynamic_padding",
    "opacity",
    "decorations",
    "blur",
];
const WINDOW_REVIEW_FIELDS: &[&str] = &[
    "dimensions",
    "startup_mode",
    "level",
    "title",
    "dynamic_title",
    "option_as_alt",
    "resize_increments",
];

fn copy_leaves(table: &Table, names: &[&str]) -> Table {
    names
        .iter()
        .filter_map(|name| {
            table
                .get(*name)
                .filter(|v| !v.is_table() && !v.is_array())
                .map(|value| (name.to_string(), value.clone()))
        })
        .collect()
}
fn filtered_child(parent: &Table, key: &str, leaves: &[&str], out: &mut Table, keep_empty: bool) {
    if let Some(child) = parent.get(key).and_then(Toml::as_table) {
        let picked = copy_leaves(child, leaves);
        if keep_empty || !picked.is_empty() {
            out.insert(key.into(), Toml::Table(picked));
        }
    }
}
fn project_colors(src: &Table) -> Table {
    let mut out = copy_leaves(
        src,
        &[
            "transparent_background_colors",
            "draw_bold_text_with_bright_colors",
        ],
    );
    for name in ["normal", "bright", "dim"] {
        filtered_child(src, name, PALETTE_FIELDS, &mut out, name == "dim");
    }
    filtered_child(
        src,
        "primary",
        &[
            "background",
            "foreground",
            "dim_foreground",
            "bright_foreground",
        ],
        &mut out,
        false,
    );
    for name in ["cursor", "vi_mode_cursor"] {
        filtered_child(src, name, &["text", "cursor"], &mut out, false);
    }
    filtered_child(src, "selection", &["text", "background"], &mut out, false);
    if let Some(search) = src.get("search").and_then(Toml::as_table) {
        let mut filtered = Table::new();
        for name in ["matches", "focused_match"] {
            filtered_child(
                search,
                name,
                &["foreground", "background"],
                &mut filtered,
                false,
            );
        }
        if !filtered.is_empty() {
            out.insert("search".into(), Toml::Table(filtered));
        }
    }
    out
}
fn project_font(src: &Table) -> Table {
    let mut out = copy_leaves(src, &["size", "builtin_box_drawing"]);
    for face in ["normal", "bold", "italic", "bold_italic"] {
        filtered_child(src, face, &["family", "style"], &mut out, false);
    }
    for offset in ["offset", "glyph_offset"] {
        filtered_child(src, offset, &["x", "y"], &mut out, false);
    }
    out
}
fn project_cursor(src: &Table) -> Table {
    let mut out = copy_leaves(
        src,
        &[
            "blink_interval",
            "blink_timeout",
            "unfocused_hollow",
            "thickness",
        ],
    );
    for style in ["style", "vi_mode_style"] {
        if let Some(value) = src.get(style) {
            if value.is_str() {
                out.insert(style.into(), value.clone());
            } else {
                filtered_child(src, style, &["shape", "blinking"], &mut out, false);
            }
        }
    }
    out
}
fn project_window(src: &Table, include_review_fields: bool) -> Table {
    let mut out = copy_leaves(src, WINDOW_VISUAL_FIELDS);
    filtered_child(src, "padding", &["x", "y"], &mut out, false);
    if include_review_fields {
        out.extend(copy_leaves(src, WINDOW_REVIEW_FIELDS));
        filtered_child(src, "dimensions", &["columns", "lines"], &mut out, false);
    }
    out
}

/// Explicit projection at every table level. The review model can show the
/// source's special-window fields, while the launch payload excludes them.
fn project(raw: &Toml, review: bool) -> Toml {
    let mut out = Table::new();
    for name in ["colors", "font", "window", "cursor"] {
        let Some(table) = raw.get(name).and_then(Toml::as_table) else {
            continue;
        };
        let selected = match name {
            "colors" => project_colors(table),
            "font" => project_font(table),
            "window" => project_window(table, review),
            _ => project_cursor(table),
        };
        if !selected.is_empty() {
            out.insert(name.into(), Toml::Table(selected));
        }
    }
    Toml::Table(out)
}

fn overlay(base: &mut Toml, next: Toml) {
    // Theme trial overlay only includes explicit allowlisted fields. Its result
    // represents adoption into the *current visual trial*, not a native import
    // flattening or exact prediction of what a future Save will do.
    match (base, next) {
        (Toml::Table(target), Toml::Table(incoming)) => {
            for (name, value) in incoming {
                if let Some(existing) = target.get_mut(&name) {
                    overlay(existing, value);
                } else {
                    target.insert(name, value);
                }
            }
        }
        (old, new) => *old = new,
    }
}

fn font_requests(raw: &Toml, font: &FontConfig) -> Result<Vec<FontRequest>> {
    let mut requests = Vec::with_capacity(4);
    for (name, role, face) in [
        ("normal", FontRole::Normal, &font.normal),
        ("bold", FontRole::Bold, &font.bold),
        ("italic", FontRole::Italic, &font.italic),
        ("bold_italic", FontRole::BoldItalic, &font.bold_italic),
    ] {
        let specified = raw.get("font").and_then(|f| f.get(name));
        let explicit_family = specified
            .and_then(|f| f.get("family"))
            .and_then(Toml::as_str);
        let style = specified
            .and_then(|f| f.get("style"))
            .and_then(Toml::as_str)
            .map(str::to_owned);
        let family = if role == FontRole::Normal || explicit_family.is_some() {
            face.family.clone()
        } else {
            font.normal.family.clone()
        };
        // Names are display and native font metadata only; reject control
        // sequences and unreasonable lengths rather than sending to native APIs.
        let safe_name = |s: &str| s.len() <= 1024 && !s.chars().any(char::is_control);
        ensure!(
            safe_name(&family) && style.as_deref().is_none_or(safe_name),
            "unsupported font name or style in preview source"
        );
        requests.push(FontRequest {
            role,
            family,
            family_origin: if explicit_family.is_some() {
                FamilyOrigin::Explicit
            } else if role == FontRole::Normal {
                FamilyOrigin::Default
            } else {
                FamilyOrigin::Inherited
            },
            style_origin: if style.is_some() {
                StyleOrigin::Explicit
            } else {
                StyleOrigin::Automatic
            },
            style,
        });
    }
    Ok(requests)
}

fn finish(
    request: &SourceRequest,
    raw: Toml,
    label: String,
    external_stamp: &str,
    disk_slot: Option<AutoSlot>,
) -> Result<FrozenSource> {
    // Decode full supported values first, so malformed allowed types are not
    // silently dropped by the allowlist projection.
    let model: EditorConfig = decode_editor_config(&raw)?;
    let review = project(&raw, true);
    let requests = font_requests(&review, &model.font)?;
    let visual = VisualValues {
        colors: model.colors,
        font: model.font,
        cursor: model.cursor,
        window: model.window,
    };
    let raw_visual = project(&raw, false);
    let auto_slot = match &request.source {
        PreviewSource::AutoSlot { slot, .. } => Some(*slot),
        _ => None,
    };
    let auto_draft = matches!(
        &request.source,
        PreviewSource::AutoSlot {
            draft_colors: Some(_),
            ..
        }
    );
    // The request's GraphRevision already covers actual source file identities
    // and original bytes; finish additionally stamps the effective explicit
    // values and external catalog/slot receipt for revalidation.
    let mut digest = Sha256::new();
    digest.update(serde_json::to_vec(request)?);
    digest.update(serde_json::to_vec(&review)?);
    digest.update(external_stamp.as_bytes());
    let source_fingerprint = format!("{:x}", digest.finalize());
    Ok(FrozenSource {
        stamp: SourceStamp {
            kind: request.source.kind(),
            revision: request.revision.clone(),
            profile_id: request.profile_id.clone(),
            editor_generation: request.editor_generation,
            source_fingerprint,
            label,
            auto_slot,
            disk_slot,
            auto_draft,
        },
        visual,
        raw_visual,
        font_requests: requests,
    })
}

pub fn capture_graph(
    graph: &ConfigGraph,
    request: &SourceRequest,
    current_profile: Option<&str>,
    extra: ExtraSource,
) -> Result<FrozenSource> {
    ensure!(
        request.profile_id.as_deref() == current_profile,
        "preview profile changed; prepare a new plan"
    );
    let expected = request
        .revision
        .as_ref()
        .context("missing preview configuration revision")?;
    let saved = matches!(&request.source, PreviewSource::Saved);
    ensure!(
        !matches!(&request.source, PreviewSource::Builtin),
        "built-in preview requires virtual Default"
    );
    let mut raw = graph.preview_raw_effective(expected, saved)?;
    let (label, stamp, disk_slot) = match (&request.source, extra) {
        (PreviewSource::Saved, ExtraSource::None) => ("Saved".into(), String::new(), None),
        (PreviewSource::Draft, ExtraSource::None) => ("Draft".into(), String::new(), None),
        (PreviewSource::ThemeTrial { path }, ExtraSource::Theme(theme)) => {
            ensure!(
                theme.identity.canonical_path == *path,
                "theme trial source changed"
            );
            overlay(&mut raw, project(&theme.raw, true));
            let stamp = format!(
                "{}:{}",
                serde_json::to_string(&theme.identity)?,
                theme.content_hash
            );
            (theme.label, stamp, None)
        }
        (PreviewSource::AutoSlot { slot, draft_colors }, ExtraSource::Auto(auto)) => {
            ensure!(auto.slot == *slot, "automatic preview slot changed");
            let colors = match draft_colors {
                Some(colors) => Toml::try_from(colors)?,
                None => auto
                    .colors
                    .context("requested saved automatic slot is unavailable")?,
            };
            ensure!(colors.is_table(), "invalid automatic slot snapshot");
            raw.as_table_mut()
                .context("invalid preview graph")?
                .insert("colors".into(), colors);
            let slot_name = match slot {
                AutoSlot::Light => "Light",
                AutoSlot::Dark => "Dark",
            };
            let name = if draft_colors.is_some() {
                "draft"
            } else {
                "saved"
            };
            (
                format!("Auto · {slot_name} {name}"),
                auto.fingerprint,
                auto.disk_slot,
            )
        }
        _ => anyhow::bail!("preview source no longer matches its request"),
    };
    graph.verify_revision(expected)?;
    finish(request, raw, label, &stamp, disk_slot)
}

/// Caller must establish that the actual selected Default remains virtual and
/// no native configuration exists. No path is created and values remain a model.
pub fn capture_builtin(request: &SourceRequest) -> Result<FrozenSource> {
    ensure!(
        matches!(&request.source, PreviewSource::Builtin)
            && request.profile_id.as_deref() == Some("system-default")
            && request.revision.is_none(),
        "built-in preview requires virtual Default"
    );
    finish(
        request,
        Toml::Table(Table::new()),
        "Built-in values model".into(),
        "virtual-default",
        None,
    )
}

/// Bounded, verified regular-file read for a single selected theme or registry.
/// Compare the identity of the actual opened descriptor with path identities;
/// reject link/alias changes rather than treating new contents as old evidence.
pub fn read_snapshot_file(path: &Path, limit: u64) -> Result<(String, RootIdentity)> {
    ensure!(
        path.is_absolute() && normalized(path)? == path,
        "preview source path changed"
    );
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= limit,
        "preview source is not a bounded regular file"
    );
    let identity = root_identity(path)?;
    let mut file = crate::config_graph::open_regular_read(path)?;
    ensure!(
        file.metadata()?.is_file(),
        "preview source is not a regular file"
    );
    let file_identity = crate::config_graph::revision::open_file_identity(&file)?;
    ensure!(
        identity.file_identity.as_deref() == Some(file_identity.as_str()),
        "preview source identity changed"
    );
    let mut raw = String::new();
    (&mut file).take(limit + 1).read_to_string(&mut raw)?;
    ensure!(
        raw.len() as u64 <= limit,
        "preview source exceeds read limit"
    );
    ensure!(
        root_identity(path)? == identity && normalized(path)? == path,
        "preview source identity changed"
    );
    // Read the same descriptor a second time; an in-place edit during the
    // initial read must not silently become a "frozen" inconsistent snapshot.
    use std::io::{Seek, SeekFrom};
    file.seek(SeekFrom::Start(0))?;
    let mut confirmed = String::new();
    file.take(limit + 1).read_to_string(&mut confirmed)?;
    ensure!(
        confirmed == raw && root_identity(path)? == identity,
        "preview source changed during read"
    );
    Ok((raw, identity))
}

pub fn theme_snapshot(path: &Path, label: String) -> Result<ThemeSnapshot> {
    let (raw, identity) = read_snapshot_file(path, 2 * 1024 * 1024)?;
    // Catalog policy: independent appearance-only files, not imports or any
    // shell-bearing/mixed file even if it includes some defined appearance.
    let recognized = crate::config_graph::parse_theme(&raw, path)?;
    ensure!(
        recognized.colors.is_some() || recognized.font.is_some() || recognized.window.is_some(),
        "theme has no supported appearance fields"
    );
    let mut value: Toml = toml::from_str(&raw)?;
    normalize_color_aliases(&mut value);
    ensure!(
        project(&value, true)
            .as_table()
            .is_some_and(|v| !v.is_empty()),
        "theme has no supported preview appearance"
    );
    Ok(ThemeSnapshot {
        content_hash: content_hash(&raw),
        raw: value,
        identity,
        label,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn write(dir: &TempDir, name: &str, raw: &str) -> PathBuf {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, raw).unwrap();
        path.canonicalize().unwrap()
    }
    fn request(graph: &ConfigGraph, source: PreviewSource) -> SourceRequest {
        SourceRequest {
            source,
            revision: Some(graph.revision()),
            profile_id: Some("work".into()),
            editor_generation: 7,
        }
    }
    fn capture(graph: &ConfigGraph, source: PreviewSource) -> FrozenSource {
        capture_graph(
            graph,
            &request(graph, source),
            Some("work"),
            ExtraSource::None,
        )
        .unwrap()
    }
    fn root_source(dir: &TempDir) -> (PathBuf, PathBuf, ConfigGraph) {
        let base = write(
            dir,
            "base.toml",
            r##"
[font.normal]
family = "Fixture Mono"
style = "Book"
[font]
size = 13.0
[font.bold]
style = "Specific Bold"
[colors.primary]
background = "#102030"
foreground = "#AAAAAA"
[colors.cursor]
foreground = "#111111"
background = "#222222"
[window]
title = "Source title"
startup_mode = "Fullscreen"
level = "AlwaysOnTop"
opacity = 0.7
[window.dimensions]
columns = 101
lines = 55
[terminal.shell]
program = "/never/execute"
args = ["--user-code"]
[env]
PRIVATE = "secret"
[keyboard]
bindings = [{key="A", command="/never/execute"}]
[[hints.enabled]]
regex = ".*"
command = "/never/execute"
[bell]
command="/never/execute"
[debug]
log_level="Trace"
[colors]
indexed_colors = [{index=16,color="#123456"}]
"##,
        );
        let root = write(
            dir,
            "alacritty.toml",
            r##"
[general]
import = ["base.toml"]
[font.italic]
family = "Italic Face"
[font]
size = 14.0
[colors.primary]
background = "#334455"
"##,
        );
        let graph = ConfigGraph::load(&root).unwrap();
        (root, base, graph)
    }
    #[test]
    fn saved_and_draft_keep_actual_graph_inheritance_and_no_writes() {
        let dir = TempDir::new().unwrap();
        let (root, base, mut graph) = root_source(&dir);
        let root_hash = fs::read(&root).unwrap();
        let base_hash = fs::read(&base).unwrap();
        let root_id = root_identity(&root).unwrap();
        let base_id = root_identity(&base).unwrap();
        let root_mtime = fs::metadata(&root).unwrap().modified().unwrap();
        let base_mtime = fs::metadata(&base).unwrap().modified().unwrap();
        let mut edited = graph.merged.clone();
        edited.font.size = 19.;
        edited.colors.primary.background = "#CCDDFF".parse().unwrap();
        graph.update(edited).unwrap();
        let rev = graph.revision();
        let saved = capture(&graph, PreviewSource::Saved);
        let draft = capture(&graph, PreviewSource::Draft);
        assert_eq!(saved.visual.font.size, 14.);
        assert_eq!(draft.visual.font.size, 19.);
        assert_eq!(saved.visual.colors.primary.background.to_hex(), "#334455");
        assert_eq!(draft.visual.colors.primary.background.to_hex(), "#CCDDFF");
        assert_ne!(
            saved.stamp.source_fingerprint,
            draft.stamp.source_fingerprint
        );
        assert_eq!(saved.stamp.revision.as_ref(), Some(&rev));
        assert!(saved.raw_visual["font"]["bold"].get("family").is_none());
        assert_eq!(
            saved.raw_visual["font"]["normal"]["style"].as_str(),
            Some("Book")
        );
        assert!(draft.raw_visual["font"]["italic"].get("style").is_none());
        assert_eq!(
            draft.font_requests[1].family_origin,
            FamilyOrigin::Inherited
        );
        assert_eq!(draft.font_requests[1].family, "Fixture Mono");
        assert_eq!(
            draft.font_requests[1].style.as_deref(),
            Some("Specific Bold")
        );
        assert_eq!(draft.font_requests[2].family, "Italic Face");
        assert_eq!(draft.font_requests[2].style_origin, StyleOrigin::Automatic);
        assert_eq!(draft.font_requests[3].family, "Fixture Mono");
        assert_eq!(draft.font_requests[3].style, None);
        let serialized = toml::to_string(&draft.raw_visual).unwrap();
        for forbidden in [
            "PRIVATE",
            "secret",
            "/never/execute",
            "terminal",
            "keyboard",
            "hints",
            "bell",
            "debug",
            "import",
            "indexed_colors",
            "Source title",
            "startup_mode",
            "AlwaysOnTop",
            "dimensions",
        ] {
            assert!(
                !serialized.contains(forbidden),
                "{forbidden} leaked into {serialized}"
            );
        }
        assert_eq!(
            draft.raw_visual["colors"]["cursor"]["text"].as_str(),
            Some("#111111")
        );
        assert_eq!(
            draft.raw_visual["colors"]["cursor"]["cursor"].as_str(),
            Some("#222222")
        );
        assert_eq!(draft.visual.window.title, "Source title");
        assert_eq!(draft.visual.window.dimensions.columns, 101);
        assert!(graph.dirty);
        assert_eq!(graph.revision(), rev);
        assert_eq!(fs::read(&root).unwrap(), root_hash);
        assert_eq!(fs::read(&base).unwrap(), base_hash);
        assert_eq!(root_identity(&root).unwrap(), root_id);
        assert_eq!(root_identity(&base).unwrap(), base_id);
        assert_eq!(fs::metadata(&root).unwrap().modified().unwrap(), root_mtime);
        assert_eq!(fs::metadata(&base).unwrap().modified().unwrap(), base_mtime);
    }

    #[test]
    fn stale_external_graph_and_incomplete_sources_fail_closed() {
        let dir = TempDir::new().unwrap();
        let (root, base, mut graph) = root_source(&dir);
        let req = request(&graph, PreviewSource::Draft);
        let first = capture_graph(&graph, &req, Some("work"), ExtraSource::None).unwrap();
        let second = capture_graph(&graph, &req, Some("work"), ExtraSource::None).unwrap();
        assert_eq!(first.stamp, second.stamp);
        assert!(capture_graph(&graph, &req, Some("another-profile"), ExtraSource::None).is_err());
        let mut edit = graph.merged.clone();
        edit.font.size += 1.;
        graph.update(edit).unwrap();
        assert!(capture_graph(&graph, &req, Some("work"), ExtraSource::None).is_err());
        let req2 = request(&graph, PreviewSource::Draft);
        fs::write(&base, "[font]\nsize=22.0\n").unwrap();
        assert!(capture_graph(&graph, &req2, Some("work"), ExtraSource::None).is_err());
        fs::remove_file(&base).unwrap();
        let incomplete = ConfigGraph::load(&root).unwrap();
        assert!(
            capture_graph(
                &incomplete,
                &request(&incomplete, PreviewSource::Draft),
                Some("work"),
                ExtraSource::None
            )
            .is_err()
        );
        assert!(
            capture_graph(
                &incomplete,
                &request(&incomplete, PreviewSource::Saved),
                Some("work"),
                ExtraSource::None
            )
            .is_err()
        );
    }

    #[test]
    fn virtual_default_never_creates_file_and_absent_source_cannot_claim_saved() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("new.toml");
        let graph = ConfigGraph::create(&path).unwrap();
        assert!(
            capture_graph(
                &graph,
                &request(&graph, PreviewSource::Saved),
                Some("work"),
                ExtraSource::None
            )
            .is_err()
        );
        let draft = capture(&graph, PreviewSource::Draft);
        assert!(draft.raw_visual.as_table().unwrap().is_empty());
        let builtin = capture_builtin(&SourceRequest {
            source: PreviewSource::Builtin,
            revision: None,
            profile_id: Some("system-default".into()),
            editor_generation: 0,
        })
        .unwrap();
        assert_eq!(builtin.stamp.kind, SourceKind::Builtin);
        assert!(builtin.raw_visual.as_table().unwrap().is_empty());
        assert_eq!(
            builtin.font_requests[0].family_origin,
            FamilyOrigin::Default
        );
        assert_eq!(builtin.font_requests[0].style, None);
        assert!(
            builtin.font_requests[1..]
                .iter()
                .all(|f| f.family_origin == FamilyOrigin::Inherited)
        );
        assert!(!path.exists());
    }

    #[test]
    fn catalog_trial_is_explicit_and_does_not_stage_or_read_outside_catalog() {
        let dir = TempDir::new().unwrap();
        let (root, base, graph) = root_source(&dir);
        let path = write(
            &dir,
            "themes/soft-blue.toml",
            r##"
[colors.primary]
foreground = "#EEDDCC"
[font.normal]
family = "Trial Mono"
"##,
        );
        let before = graph.revision();
        let source = PreviewSource::ThemeTrial { path: path.clone() };
        let selection = request(&graph, source);
        let candidate = || {
            crate::theme_catalog::ThemeCatalog::preview_candidate(graph.root_dir(), None, &path)
                .unwrap()
        };
        let frozen = capture_graph(
            &graph,
            &selection,
            Some("work"),
            ExtraSource::Theme(candidate()),
        )
        .unwrap();
        assert_eq!(frozen.visual.colors.primary.foreground.to_hex(), "#EEDDCC");
        assert_eq!(frozen.visual.colors.primary.background.to_hex(), "#334455");
        assert_eq!(frozen.font_requests[0].family, "Trial Mono");
        // This explicit named style is inherited *as the existing normal style*
        // because trial only changes family, not style. Secondary style absence
        // remains automatic and its family follows the new trial normal.
        assert_eq!(frozen.font_requests[0].style.as_deref(), Some("Book"));
        assert_eq!(frozen.font_requests[3].family, "Trial Mono");
        assert_eq!(frozen.font_requests[3].style, None);
        assert_eq!(graph.revision(), before);
        assert!(!graph.dirty);
        assert!(
            crate::theme_catalog::ThemeCatalog::preview_candidate(graph.root_dir(), None, &base)
                .is_err()
        );
        assert!(
            crate::theme_catalog::ThemeCatalog::preview_candidate(graph.root_dir(), None, &root)
                .is_err()
        );
        fs::write(&path, "[colors.primary]\nforeground='#EEEEEE'\n").unwrap();
        let updated = capture_graph(
            &graph,
            &selection,
            Some("work"),
            ExtraSource::Theme(candidate()),
        )
        .unwrap();
        assert_ne!(updated.stamp, frozen.stamp);
        assert_eq!(updated.visual.colors.primary.foreground.to_hex(), "#EEEEEE");
        fs::write(
            &path,
            "[general]\nimport=['../base.toml']\n[colors.primary]\nforeground='#111111'\n",
        )
        .unwrap();
        assert!(
            crate::theme_catalog::ThemeCatalog::preview_candidate(graph.root_dir(), None, &path)
                .is_err()
        );
    }

    #[test]
    fn auto_saved_and_draft_distinguish_slot_from_disk_mode_and_clear_old_fields() {
        let dir = TempDir::new().unwrap();
        let (_root, _base, graph) = root_source(&dir);
        let slot = AutoSlotSnapshot {
            slot: AutoSlot::Dark,
            colors: Some(toml::from_str::<Toml>("[primary]\nbackground='#FEDCBA'\n").unwrap()),
            fingerprint: "verified-policy-and-file".into(),
            disk_slot: Some(AutoSlot::Light),
        };
        let saved_req = request(
            &graph,
            PreviewSource::AutoSlot {
                slot: AutoSlot::Dark,
                draft_colors: None,
            },
        );
        let saved =
            capture_graph(&graph, &saved_req, Some("work"), ExtraSource::Auto(slot)).unwrap();
        assert_eq!(saved.stamp.auto_slot, Some(AutoSlot::Dark));
        assert_eq!(saved.stamp.disk_slot, Some(AutoSlot::Light));
        assert!(!saved.stamp.auto_draft);
        assert_eq!(saved.visual.colors.primary.background.to_hex(), "#FEDCBA");
        assert!(saved.raw_visual["colors"].get("cursor").is_none());
        let mut candidate = Colors::default();
        candidate.primary.background = "#446688".parse().unwrap();
        let draft = capture_graph(
            &graph,
            &request(
                &graph,
                PreviewSource::AutoSlot {
                    slot: AutoSlot::Dark,
                    draft_colors: Some(candidate),
                },
            ),
            Some("work"),
            ExtraSource::Auto(AutoSlotSnapshot {
                slot: AutoSlot::Dark,
                colors: None,
                fingerprint: "proposed-no-policy".into(),
                disk_slot: None,
            }),
        )
        .unwrap();
        assert!(draft.stamp.auto_draft);
        assert_eq!(draft.stamp.disk_slot, None);
        assert_eq!(draft.visual.colors.primary.background.to_hex(), "#446688");
        assert!(!graph.dirty);
    }

    #[test]
    fn request_json_schema_rejects_unknown_fields_and_unsafe_candidate_payload() {
        let valid = serde_json::json!({
            "source": {"kind":"autoSlot","slot":"dark", "draftColors": Colors::default()},
            "revision": null, "profileId": "work", "editorGeneration": 1,
        });
        let decoded: SourceRequest = serde_json::from_value(valid.clone()).unwrap();
        assert_eq!(decoded.source.kind(), SourceKind::AutoSlot);
        let mut injected = valid;
        injected["source"]["draftColors"]["env"] = serde_json::json!({"TOKEN":"never"});
        assert!(serde_json::from_value::<SourceRequest>(injected).is_err());
        assert!(
            serde_json::from_value::<SourceRequest>(serde_json::json!({
                "source": {"kind":"saved","command":"never"},"revision":null,"editorGeneration":3
            }))
            .is_err()
        );
    }

    #[test]
    fn invalid_types_malformed_imports_cycles_and_overdepth_are_not_previewed() {
        let dir = TempDir::new().unwrap();
        let wrong = write(&dir, "wrong.toml", "[font]\nsize='invalid'\n");
        assert!(ConfigGraph::load(&wrong).is_err());
        let root = write(&dir, "root.toml", "[general]\nimport=['invalid.toml']\n");
        write(&dir, "invalid.toml", "[font\nsize=20");
        let graph = ConfigGraph::load(&root).unwrap();
        assert!(
            capture_graph(
                &graph,
                &request(&graph, PreviewSource::Draft),
                Some("work"),
                ExtraSource::None
            )
            .is_err()
        );
        write(&dir, "invalid.toml", "[general]\nimport=['root.toml']\n");
        assert!(ConfigGraph::load(&root).is_err());
        for depth in 0..6 {
            write(
                &dir,
                &format!("layer{depth}.toml"),
                &format!("[general]\nimport=['layer{}.toml']\n", depth + 1),
            );
        }
        write(&dir, "layer6.toml", "[font]\nsize=18\n");
        let deep = ConfigGraph::load(dir.path().join("layer0.toml")).unwrap();
        assert!(
            capture_graph(
                &deep,
                &request(&deep, PreviewSource::Saved),
                Some("work"),
                ExtraSource::None
            )
            .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn fifo_static_and_replaced_source_fail_without_waiting_and_aliases_work() {
        use std::sync::mpsc;
        use std::time::Duration;
        use std::{ffi::CString, os::unix::ffi::OsStrExt, os::unix::fs::symlink};
        let dir = TempDir::new().unwrap();
        let root = write(&dir, "root.toml", "[general]\nimport=['alias.toml']\n");
        let child = write(&dir, "real.toml", "[font]\nsize=16.0\n");
        symlink(&child, dir.path().join("alias.toml")).unwrap();
        let graph = ConfigGraph::load(&root).unwrap();
        assert_eq!(capture(&graph, PreviewSource::Saved).visual.font.size, 16.);
        let req = request(&graph, PreviewSource::Saved);
        fs::rename(&child, dir.path().join("old-child")).unwrap();
        let fifo_path = CString::new(child.as_os_str().as_bytes()).unwrap();
        // SAFETY: valid NUL-terminated path inside the owned fixture.
        assert_eq!(unsafe { libc::mkfifo(fifo_path.as_ptr(), 0o600) }, 0);
        let (send, receive) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let rejected_open = crate::config_graph::open_regular_read(&child).is_err();
            let rejected_read = read_snapshot_file(&child, 1024).is_err();
            let rejected_revision =
                capture_graph(&graph, &req, Some("work"), ExtraSource::None).is_err();
            send.send(rejected_open && rejected_read && rejected_revision)
                .unwrap();
        });
        assert!(
            receive.recv_timeout(Duration::from_secs(2)).unwrap(),
            "a FIFO replacement must be rejected without waiting on a writer"
        );
        thread.join().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn bounded_theme_read_rejects_symlink_directory_and_oversize() {
        let dir = TempDir::new().unwrap();
        let source = write(&dir, "real.toml", "123456789");
        let link = dir.path().join("link.toml");
        std::os::unix::fs::symlink(&source, &link).unwrap();
        assert!(read_snapshot_file(&link, 100).is_err());
        assert!(read_snapshot_file(dir.path(), 100).is_err());
        assert!(read_snapshot_file(&source, 8).is_err());
        let (raw, id) = read_snapshot_file(&source, 9).unwrap();
        assert_eq!(raw, "123456789");
        assert_eq!(id, root_identity(&source).unwrap());
    }
}
