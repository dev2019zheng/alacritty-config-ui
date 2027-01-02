//! Explicit, local Profile registry. The built-in Default is never serialized.
use crate::{
    commands::runtime::inspect_runtime,
    config_graph::{ConfigGraph, root_identity},
    config_types::EditorConfig,
    dto::ConfigStateDto,
    state::{AppState, ProfileBinding},
    theme_catalog::ThemeCatalog,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tauri::{AppHandle, Manager, State};
use toml_edit::{Array, DocumentMut, Item, Value};
use uuid::Uuid;

pub const DEFAULT_ID: &str = "system-default";
const VERSION: u32 = 1;
const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_TOTAL: usize = 16 * 1024 * 1024;
const MAX_REFS: usize = 512;

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct LaunchSettings {
    pub working_directory: Option<String>,
    pub shell_program: Option<String>,
    pub shell_args: Vec<String>,
    pub env: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Default,
    External,
    Independent,
    Shared,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Ready,
    ReadOnly,
    BuiltIn,
    Missing,
    Invalid,
    Legacy,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    id: String,
    name: String,
    description: String,
    kind: Kind,
    root_path: PathBuf,
    #[serde(default)]
    launch_settings: LaunchSettings,
    #[serde(default)]
    shared_sources: Vec<PathBuf>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    id: String,
    name: String,
    description: String,
    kind: Kind,
    root_path: Option<PathBuf>,
    status: Status,
    launch_settings: LaunchSettings,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    schema_version: u32,
    profiles: Vec<Entry>,
    last_opened: Option<String>,
    #[serde(default)]
    recent_ids: Vec<String>,
    #[serde(default)]
    default_launch_settings: LaunchSettings,
}
impl Default for Manifest {
    fn default() -> Self {
        Self {
            schema_version: VERSION,
            profiles: vec![],
            last_opened: None,
            recent_ids: vec![],
            default_launch_settings: LaunchSettings::default(),
        }
    }
}
impl Manifest {
    fn record_opened(&mut self, id: &str) {
        self.last_opened = Some(id.to_owned());
        self.recent_ids
            .retain(|previous| previous != id && previous != DEFAULT_ID);
        if id != DEFAULT_ID {
            self.recent_ids.insert(0, id.to_owned());
        }
        self.recent_ids.truncate(5);
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileList {
    profiles: Vec<Profile>,
    last_opened: Option<String>,
    recent_ids: Vec<String>,
    manifest_error: Option<String>,
    default_create_path: Option<PathBuf>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSelection {
    profile: Profile,
    config: Option<ConfigStateDto>,
    builtin: Option<EditorConfig>,
}

fn manifest_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join("profiles-v1.json"))
}
fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty() && name.len() <= 120 && !name.chars().any(char::is_control),
        "invalid profile name"
    );
    ensure!(
        !name.trim().eq_ignore_ascii_case("default") && name.trim() != "系统默认",
        "Default is reserved"
    );
    Ok(())
}
fn entry_id(id: &str) -> Result<()> {
    ensure!(
        id != DEFAULT_ID && Uuid::parse_str(id).is_ok(),
        "Default cannot be altered"
    );
    Ok(())
}
fn registry(path: &Path) -> Result<Manifest> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        ensure!(
            meta.is_file() && !meta.file_type().is_symlink(),
            "unsafe Profile manifest path"
        );
    }
    let data = match crate::config_graph::open_regular_read(path) {
        Ok(file) => {
            use std::io::Read;
            let mut bytes = Vec::new();
            file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
            bytes
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Manifest::default()),
        Err(e) => return Err(e.into()),
    };
    ensure!(
        data.len() <= MAX_FILE as usize,
        "manifest too large; kept unchanged"
    );
    let manifest: Manifest =
        serde_json::from_slice(&data).context("Profile manifest damaged; original retained")?;
    ensure!(
        manifest.schema_version == VERSION,
        "unsupported Profile manifest version"
    );
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for p in &manifest.profiles {
        entry_id(&p.id)?;
        validate_name(&p.name)?;
        ensure!(
            p.kind != Kind::Default
                && ((p.kind == Kind::Shared) == !p.shared_sources.is_empty())
                && p.shared_sources.iter().all(|p| p.is_absolute())
                && p.root_path.is_absolute()
                && ids.insert(p.id.clone())
                && names.insert(p.name.trim().to_lowercase()),
            "invalid or duplicate profile registration"
        );
    }
    Ok(manifest)
}
fn atomic_registry(path: &Path, manifest: &Manifest) -> Result<()> {
    let parent = path.parent().context("manifest directory missing")?;
    fs::create_dir_all(parent)?;
    ensure!(
        !fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()),
        "manifest is a symlink"
    );
    let bytes = serde_json::to_vec_pretty(manifest)?;
    let tmp = parent.join(format!(".profiles-{}.tmp", Uuid::new_v4()));
    let result = (|| {
        let mut f = private_new_file(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn user_config_home() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        dirs::config_dir()
    }
    #[cfg(unix)]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| dirs::home_dir().map(|p| p.join(".config")))
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}
#[cfg(unix)]
fn unix_candidates(
    suffix: &str,
    config_home: Option<PathBuf>,
    config_dirs: Vec<PathBuf>,
    home: Option<PathBuf>,
    include_system: bool,
) -> Vec<PathBuf> {
    let filename = format!("alacritty.{suffix}");
    let dirs = config_home
        .into_iter()
        .chain(config_dirs)
        .collect::<Vec<_>>();
    // Native xdg::BaseDirectories::with_prefix checks all XDG config dirs
    // before its unprefixed find_config_file call.
    let mut paths = dirs
        .iter()
        .map(|d| d.join("alacritty").join(&filename))
        .chain(dirs.iter().map(|d| d.join(&filename)))
        .collect::<Vec<_>>();
    if let Some(home) = home {
        paths.push(home.join(".config/alacritty").join(&filename));
        paths.push(home.join(format!(".{filename}")));
    }
    if include_system {
        paths.push(PathBuf::from("/etc/alacritty").join(&filename));
    }
    let mut seen = BTreeSet::new();
    paths.retain(|p| seen.insert(p.clone()));
    paths
}
fn candidates_for(suffix: &str, include_system: bool) -> Vec<PathBuf> {
    #[cfg(unix)]
    {
        let dirs = std::env::var_os("XDG_CONFIG_DIRS")
            .filter(|v| !v.is_empty())
            .map(|v| {
                std::env::split_paths(&v)
                    .filter(|p| p.is_absolute())
                    .collect()
            })
            .unwrap_or_else(|| vec![PathBuf::from("/etc/xdg")]);
        unix_candidates(
            suffix,
            user_config_home(),
            dirs,
            dirs::home_dir(),
            include_system,
        )
    }
    #[cfg(windows)]
    {
        let _ = include_system;
        user_config_home()
            .map(|d| d.join("alacritty").join(format!("alacritty.{suffix}")))
            .into_iter()
            .collect()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (suffix, include_system);
        vec![]
    }
}
fn select_default(
    candidates: impl Fn(&str) -> Vec<PathBuf>,
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    ["toml", "yml"]
        .into_iter()
        .flat_map(candidates)
        .find(|p| exists(p))
}
fn discover_for(version: Option<&str>) -> Option<PathBuf> {
    let include_system = !version.is_some_and(|v| v.starts_with("0.15."));
    select_default(
        |suffix| candidates_for(suffix, include_system),
        |p| match fs::symlink_metadata(p) {
            Ok(_) => true,
            Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        },
    )
}
// UI discovery assumes the current stable baseline if no executable can be inspected.
// Re-probe explicit binary at launch and reject any differing native discovery result.
fn discover() -> Option<PathBuf> {
    static DETECTED: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let version = DETECTED.get_or_init(|| inspect_runtime(None).version);
    discover_for(version.as_deref())
}
fn default_target() -> Option<PathBuf> {
    if discover().is_some() {
        None
    } else {
        user_config_home().map(|d| d.join("alacritty/alacritty.toml"))
    }
}
fn status(path: Option<&Path>) -> Status {
    let Some(path) = path else {
        return Status::BuiltIn;
    };
    if let Err(e) = fs::symlink_metadata(path) {
        return if e.kind() == std::io::ErrorKind::NotFound {
            Status::Missing
        } else {
            Status::Invalid
        };
    }
    if path.extension().and_then(|v| v.to_str()) != Some("toml") {
        return Status::Legacy;
    }
    match ConfigGraph::load(path) {
        Ok(g) if g.read_only => Status::ReadOnly,
        Ok(_) => Status::Ready,
        Err(_) => Status::Invalid,
    }
}
fn default_profile(m: &Manifest) -> Profile {
    let path = discover();
    let s = status(path.as_deref());
    Profile {
        id: DEFAULT_ID.into(),
        name: "Default".into(),
        description: String::new(),
        kind: Kind::Default,
        root_path: path,
        status: s,
        launch_settings: m.default_launch_settings.clone(),
    }
}
fn profile(e: &Entry) -> Profile {
    Profile {
        id: e.id.clone(),
        name: e.name.clone(),
        description: e.description.clone(),
        kind: e.kind.clone(),
        root_path: Some(e.root_path.clone()),
        status: if discover()
            .and_then(|p| root_identity(&p).ok())
            .zip(root_identity(&e.root_path).ok())
            .is_some_and(|(a, b)| a.same_file(&b))
        {
            Status::Invalid
        } else {
            status(Some(&e.root_path))
        },
        launch_settings: e.launch_settings.clone(),
    }
}
fn get_profile(m: &Manifest, id: &str) -> Result<Profile> {
    if id == DEFAULT_ID {
        return Ok(default_profile(m));
    }
    m.profiles
        .iter()
        .find(|e| e.id == id)
        .map(profile)
        .context("profile is not registered")
}
pub fn registered_roots(app: &AppHandle) -> Result<Vec<(String, PathBuf)>> {
    let m = registry(&manifest_path(app)?)?;
    let mut roots = vec![];
    if let Some(p) = discover() {
        roots.push((DEFAULT_ID.into(), p))
    }
    roots.extend(m.profiles.into_iter().map(|p| (p.id, p.root_path)));
    Ok(roots)
}
fn unique(m: &Manifest, except: Option<&str>, name: &str, root: &Path) -> Result<()> {
    validate_name(name)?;
    let ident = root_identity(root)?;
    if let Some(p) = discover() {
        ensure!(
            !ident.same_file(&root_identity(&p)?),
            "path aliases the reserved Default configuration"
        )
    }
    for p in m.profiles.iter().filter(|p| Some(p.id.as_str()) != except) {
        ensure!(
            p.name.to_lowercase() != name.trim().to_lowercase(),
            "duplicate profile name"
        );
        if p.root_path.exists() {
            ensure!(
                !ident.same_file(&root_identity(&p.root_path)?),
                "path already registered"
            )
        } else {
            ensure!(p.root_path != root, "path already registered")
        }
    }
    Ok(())
}
fn open_graph(p: &Profile, m: &Manifest, state: &AppState) -> Result<Option<ConfigGraph>> {
    match p.status {
        Status::BuiltIn | Status::Invalid | Status::Legacy | Status::Missing
            if p.id == DEFAULT_ID =>
        {
            return Ok(None);
        }
        Status::Missing | Status::Invalid | Status::Legacy | Status::BuiltIn => {
            bail!("profile root is missing or invalid")
        }
        _ => {}
    }
    let mut g = ConfigGraph::load(p.root_path.as_ref().context("missing path")?)?;
    let catalog = ThemeCatalog::load(&g.config_dir(), state.runtime_paths.resource_dir.as_deref())?;
    g.protect_presets(
        catalog
            .entries
            .into_iter()
            .filter(|e| e.source.is_preset())
            .map(|e| e.path),
    )?;
    if let Some(e) = m
        .profiles
        .iter()
        .find(|e| e.id == p.id && e.kind == Kind::Shared)
    {
        // Re-evaluate transitive imports on each load; never consider an added shared import writable.
        let mut paths = Vec::new();
        for source in &e.shared_sources {
            paths.extend(read_graph(source)?.keys().cloned());
        }
        g.protect_shared_files(paths)?;
    }
    Ok(Some(g))
}
fn select_impl(
    path: &Path,
    m: &mut Manifest,
    id: &str,
    state: &AppState,
    save_manifest: bool,
) -> Result<ProfileSelection> {
    let p = get_profile(m, id)?;
    let next = open_graph(&p, m, state)?;
    let mut guard = state
        .graph
        .lock()
        .map_err(|_| anyhow::anyhow!("configuration state unavailable"))?;
    // Caller owns the global write lock. Dirty authorization is handled by the editor queue.
    if save_manifest {
        m.record_opened(id);
        atomic_registry(path, m)?;
    }
    let binding = ProfileBinding {
        profile_id: id.into(),
        manifest_path: path.to_owned(),
        root_path: next.as_ref().map(|g| g.root_path.clone()),
    };
    state
        .set_selected_binding(Some(binding))
        .map_err(anyhow::Error::msg)?;
    let config = next.as_ref().map(ConfigStateDto::from_graph);
    *guard = next;
    Ok(ProfileSelection {
        builtin: if p.status == Status::BuiltIn {
            Some(EditorConfig::default())
        } else {
            None
        },
        profile: p,
        config,
    })
}
fn safe_parent(path: &Path) -> Result<()> {
    ensure!(
        path.is_absolute()
            && !path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
        "choose an absolute location without parent traversal"
    );
    for anc in path.ancestors() {
        if let Ok(meta) = fs::symlink_metadata(anc) {
            #[cfg(target_os = "macos")]
            if anc == Path::new("/var") || anc == Path::new("/tmp") {
                continue;
            }
            ensure!(
                !meta.file_type().is_symlink(),
                "linked target paths are not allowed"
            );
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                ensure!(
                    meta.file_attributes() & 0x400 == 0,
                    "reparse-point target paths are not allowed"
                );
            }
        }
    }
    #[cfg(unix)]
    ensure!(
        !path.starts_with("/etc") && !path.starts_with("/nix/store") && !path.starts_with("/usr"),
        "system location is read-only"
    );
    Ok(())
}
fn private_new_file(path: &Path) -> Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}
fn new_file(path: &Path, raw: &str) -> Result<()> {
    safe_parent(path)?;
    let mut f = private_new_file(path)?;
    f.write_all(raw.as_bytes())?;
    f.sync_all()?;
    Ok(())
}
fn mutate_entry<'a>(m: &'a mut Manifest, id: &str) -> Result<&'a mut Entry> {
    entry_id(id)?;
    m.profiles
        .iter_mut()
        .find(|x| x.id == id)
        .context("profile is not registered")
}
fn string_err<T>(result: Result<T>) -> std::result::Result<T, String> {
    result.map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn list_profiles(app: AppHandle) -> std::result::Result<ProfileList, String> {
    string_err((|| {
        let (m, manifest_error) = match registry(&manifest_path(&app)?) {
            Ok(m) => (m, None),
            Err(_) => (
                Manifest::default(),
                Some(
                    "Profile manifest is invalid; original retained. Registry changes unavailable."
                        .into(),
                ),
            ),
        };
        let mut profiles = vec![default_profile(&m)];
        profiles.extend(m.profiles.iter().map(profile));
        let last_opened = m
            .last_opened
            .filter(|id| profiles.iter().any(|p| &p.id == id));
        let mut recent_ids = Vec::new();
        for id in m.recent_ids.into_iter().chain(last_opened.iter().cloned()) {
            if id != DEFAULT_ID && profiles.iter().any(|p| p.id == id) && !recent_ids.contains(&id)
            {
                recent_ids.push(id);
            }
        }
        recent_ids.truncate(5);
        Ok(ProfileList {
            profiles,
            last_opened,
            recent_ids,
            manifest_error,
            default_create_path: default_target(),
        })
    })())
}
#[tauri::command]
pub fn select_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> std::result::Result<ProfileSelection, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let path = manifest_path(&app)?;
        let (mut m, save) = match registry(&path) {
            Ok(m) => (m, true),
            Err(_) if id == DEFAULT_ID => (Manifest::default(), false),
            Err(e) => return Err(e),
        };
        select_impl(&path, &mut m, &id, &state, save)
    })())
}
// The registry must be readable before even creating the parent directory.
// This is part of the native creation transaction and is tested with real files.
fn create_default_file(manifest_path: &Path, target: &Path) -> Result<Manifest> {
    let manifest = registry(manifest_path)?;
    safe_parent(target)?;
    let parent = target.parent().context("no parent")?;
    fs::create_dir_all(parent)?;
    new_file(target, "# Alacritty configuration\n")?;
    Ok(manifest)
}

#[tauri::command]
pub fn create_default_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> std::result::Result<ProfileSelection, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let target = PathBuf::from(path);
        ensure!(
            discover().is_none() && default_target().as_ref() == Some(&target),
            "default discovery changed; refresh first"
        );
        let mp = manifest_path(&app)?;
        let mut m = create_default_file(&mp, &target)?;
        let result = (|| {
            ensure!(
                discover().as_ref() == Some(&target),
                "native default path changed"
            );
            select_impl(&mp, &mut m, DEFAULT_ID, &state, true)
        })();
        if result.is_err()
            && fs::read_to_string(&target).is_ok_and(|raw| raw == "# Alacritty configuration\n")
        {
            let _ = fs::remove_file(&target);
        }
        result
    })())
}
fn register(
    m: &mut Manifest,
    name: String,
    description: String,
    root: PathBuf,
    kind: Kind,
    shared_sources: Vec<PathBuf>,
) -> Result<Entry> {
    ensure!(
        root.extension().and_then(|s| s.to_str()) == Some("toml"),
        "choose a TOML configuration"
    );
    let root = std::path::absolute(root)?;
    ConfigGraph::load(&root)?;
    unique(m, None, &name, &root)?;
    let entry = Entry {
        id: Uuid::new_v4().to_string(),
        name: name.trim().into(),
        description,
        root_path: root,
        kind,
        launch_settings: LaunchSettings::default(),
        shared_sources,
    };
    m.profiles.push(entry.clone());
    Ok(entry)
}
#[tauri::command]
pub fn register_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    description: String,
    path: String,
) -> std::result::Result<Profile, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        let e = register(
            &mut m,
            name,
            description,
            PathBuf::from(path),
            Kind::External,
            vec![],
        )?;
        atomic_registry(&mp, &m)?;
        Ok(profile(&e))
    })())
}
#[tauri::command]
pub fn rename_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
    description: String,
) -> std::result::Result<Profile, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        validate_name(&name)?;
        ensure!(
            !m.profiles
                .iter()
                .any(|p| p.id != id && p.name.to_lowercase() == name.trim().to_lowercase()),
            "duplicate name"
        );
        let e = mutate_entry(&mut m, &id)?;
        e.name = name.trim().into();
        e.description = description;
        let p = profile(e);
        atomic_registry(&mp, &m)?;
        Ok(p)
    })())
}
#[tauri::command]
pub fn remove_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> std::result::Result<(), String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        entry_id(&id)?;
        let index = m
            .profiles
            .iter()
            .position(|p| p.id == id)
            .context("profile is not registered")?;
        let removed = m.profiles.remove(index);
        m.recent_ids.retain(|previous| previous != &id);
        crate::auto_theme::stop_profile_policy(&app, &removed.root_path)?;
        if m.last_opened.as_deref() == Some(id.as_str()) {
            m.last_opened = Some(DEFAULT_ID.into())
        }
        atomic_registry(&mp, &m)
    })())
}
#[tauri::command]
pub fn relocate_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> std::result::Result<Profile, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        entry_id(&id)?;
        let old = m
            .profiles
            .iter()
            .find(|p| p.id == id)
            .context("profile missing")?
            .clone();
        ensure!(
            old.kind != Kind::Shared,
            "shared profiles must be recreated to change their root"
        );
        let p = std::path::absolute(path)?;
        ConfigGraph::load(&p)?;
        unique(&m, Some(&id), &old.name, &p)?;
        crate::auto_theme::stop_profile_policy(&app, &old.root_path)?;
        let e = mutate_entry(&mut m, &id)?;
        e.root_path = p;
        let p = profile(e);
        atomic_registry(&mp, &m)?;
        Ok(p)
    })())
}

fn import_paths(doc: &DocumentMut) -> Result<Vec<String>> {
    let mut result = vec![];
    for key in [
        doc.get("import"),
        doc.get("general")
            .and_then(Item::as_table_like)
            .and_then(|t| t.get("import")),
    ]
    .into_iter()
    .flatten()
    {
        for value in key
            .as_array()
            .context("imports must be string arrays")?
            .iter()
        {
            result.push(
                value
                    .as_str()
                    .context("imports must be string arrays")?
                    .to_owned(),
            );
        }
    }
    Ok(result)
}
fn resolve(parent: &Path, value: &str) -> Result<PathBuf> {
    let p = if let Some(name) = value.strip_prefix("~/") {
        dirs::home_dir()
            .context("home directory unavailable")?
            .join(name)
    } else {
        parent.parent().context("invalid source file")?.join(value)
    };
    let canonical = fs::canonicalize(&p)?;
    ensure!(
        p.parent().map(fs::canonicalize).transpose()? == canonical.parent().map(Path::to_owned),
        "source alias changes import directory; choose real file"
    );
    Ok(canonical)
}
type SourceGraph = BTreeMap<PathBuf, String>;
fn read_graph(root: &Path) -> Result<SourceGraph> {
    fn visit(
        root: &Path,
        out: &mut SourceGraph,
        stack: &mut BTreeSet<PathBuf>,
        count: &mut usize,
        total: &mut usize,
        depth: usize,
    ) -> Result<()> {
        ensure!(
            depth <= 5,
            "import chain exceeds Alacritty depth; Doctor can diagnose"
        );
        *count += 1;
        ensure!(*count <= MAX_REFS, "too many import references");
        let canonical = fs::canonicalize(root)?;
        ensure!(
            root.parent().map(fs::canonicalize).transpose()?
                == canonical.parent().map(Path::to_owned),
            "source alias changes import directory; choose the real file"
        );
        let root = canonical;
        ensure!(stack.insert(root.clone()), "cyclic import");
        let meta = fs::metadata(&root)?;
        ensure!(
            meta.is_file() && meta.len() <= MAX_FILE,
            "invalid or oversized config"
        );
        let (raw, _) = crate::preview_source::read_snapshot_file(&root, MAX_FILE)?;
        if !out.contains_key(&root) {
            *total += raw.len();
            ensure!(*total <= MAX_TOTAL, "configuration graph too large");
            out.insert(root.clone(), raw.clone());
        }
        let doc: DocumentMut = raw.parse()?;
        for import in import_paths(&doc)? {
            visit(
                &resolve(&root, &import)?,
                out,
                stack,
                count,
                total,
                depth + 1,
            )?;
        }
        stack.remove(&root);
        Ok(())
    }
    let mut out = BTreeMap::new();
    visit(root, &mut out, &mut BTreeSet::new(), &mut 0, &mut 0, 0)?;
    Ok(out)
}
fn replace_array(a: &mut Array, parent: &Path, mapping: &BTreeMap<PathBuf, String>) -> Result<()> {
    let old: Vec<Value> = a.iter().cloned().collect();
    for (idx, v) in old.into_iter().enumerate() {
        let child = resolve(parent, v.as_str().context("invalid import")?)?;
        let dest = mapping.get(&child).context("unmapped imported file")?;
        let mut replacement = Value::from(dest.as_str());
        *replacement.decor_mut() = v.decor().clone();
        a.replace_formatted(idx, replacement);
    }
    Ok(())
}
fn rewrite(
    raw: &str,
    source: &Path,
    map: &BTreeMap<PathBuf, String>,
    omit_env: bool,
) -> Result<String> {
    let mut doc: DocumentMut = raw.parse()?;
    if let Some(i) = doc.get_mut("import") {
        replace_array(i.as_array_mut().context("invalid import")?, source, map)?;
    }
    if let Some(i) = doc
        .get_mut("general")
        .and_then(Item::as_table_like_mut)
        .and_then(|t| t.get_mut("import"))
    {
        replace_array(i.as_array_mut().context("invalid import")?, source, map)?;
    }
    if omit_env {
        doc.remove("env");
    }
    Ok(doc.to_string())
}
fn check_unchanged(graph: &SourceGraph) -> Result<()> {
    for (p, raw) in graph {
        ensure!(
            fs::read_to_string(p)? == *raw,
            "configuration changed on disk; try again"
        );
    }
    Ok(())
}
struct Destination {
    path: PathBuf,
    retain: bool,
    owned: std::cell::RefCell<BTreeMap<PathBuf, String>>,
}
impl Destination {
    fn create(path: PathBuf) -> Result<Self> {
        safe_parent(&path)?;
        ensure!(
            path.parent().is_some_and(Path::is_dir),
            "choose a new directory in an existing parent"
        );
        fs::create_dir(&path).context("destination already exists or is not writable")?;
        Ok(Self {
            path,
            retain: false,
            owned: std::cell::RefCell::new(BTreeMap::new()),
        })
    }
    fn write(&self, path: &Path, raw: &str) -> Result<()> {
        new_file(path, raw)?;
        self.owned
            .borrow_mut()
            .insert(path.to_owned(), raw.to_owned());
        Ok(())
    }
    fn root(&self) -> PathBuf {
        self.path.join("alacritty.toml")
    }
    fn retain(mut self) {
        self.retain = true
    }
}
impl Drop for Destination {
    fn drop(&mut self) {
        if !self.retain {
            for (p, raw) in self.owned.get_mut() {
                if fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
                    && fs::read_to_string(p).is_ok_and(|v| v == *raw)
                {
                    let _ = fs::remove_file(p);
                }
            }
            let _ = fs::remove_dir(&self.path);
        }
    }
}
fn copy_graph(source: &Path, dest: &Destination, omit_env: bool) -> Result<()> {
    let root = fs::canonicalize(source)?;
    let graph = read_graph(source)?;
    write_copied_graph(&root, &graph, dest, omit_env)
}
fn write_copied_graph(
    root: &Path,
    graph: &SourceGraph,
    dest: &Destination,
    omit_env: bool,
) -> Result<()> {
    let root = root.to_owned();
    let mut map = BTreeMap::new();
    map.insert(root.clone(), "alacritty.toml".into());
    for (index, p) in graph.keys().filter(|p| *p != &root).enumerate() {
        map.insert(p.clone(), format!("import-{}.toml", index + 1));
    }
    let mut outputs = BTreeMap::new();
    for (p, raw) in graph {
        outputs.insert(map[p].clone(), rewrite(raw, p, &map, omit_env)?);
    }
    check_unchanged(graph)?;
    for (name, raw) in outputs {
        dest.write(&dest.path.join(name), &raw)?;
    }
    check_unchanged(graph)?;
    ConfigGraph::load(dest.root())?;
    Ok(())
}
#[tauri::command]
pub fn create_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    description: String,
    directory: String,
) -> std::result::Result<Profile, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        let dest = Destination::create(directory.into())?;
        dest.write(&dest.root(), "# Alacritty configuration\n")?;
        let e = register(
            &mut m,
            name,
            description,
            dest.root(),
            Kind::Independent,
            vec![],
        )?;
        atomic_registry(&mp, &m)?;
        dest.retain();
        Ok(profile(&e))
    })())
}
#[tauri::command]
pub fn duplicate_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    description: String,
    directory: String,
    source_path: Option<String>,
    shared: bool,
) -> std::result::Result<Profile, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        let dest = Destination::create(directory.into())?;
        let mut sources = vec![];
        if shared {
            let src = fs::canonicalize(
                source_path.context("shared profile needs an actual saved configuration")?,
            )?;
            // A new shared root adds one recursion level. Check all imports with that level reserved.
            let source_graph = read_graph(&src)?;
            let root_import = toml::Value::String(src.to_string_lossy().into_owned()).to_string();
            dest.write(
                &dest.root(),
                &format!("[general]\nimport = [{root_import}]\n"),
            )?;
            read_graph(&dest.root())?;
            check_unchanged(&source_graph)?;
            sources.push(src);
        } else if let Some(src) = source_path {
            copy_graph(Path::new(&src), &dest, false)?;
        } else {
            ensure!(discover().is_none(), "Default discovery changed; reload");
            dest.write(
                &dest.root(),
                "# Alacritty configuration (built-in defaults)\n",
            )?;
        }
        let e = register(
            &mut m,
            name,
            description,
            dest.root(),
            if shared {
                Kind::Shared
            } else {
                Kind::Independent
            },
            sources,
        )?;
        atomic_registry(&mp, &m)?;
        dest.retain();
        Ok(profile(&e))
    })())
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PortableManifest {
    schema_version: u32,
    name: String,
    description: String,
    root: String,
    launch_settings: LaunchSettings,
}
#[tauri::command]
pub fn export_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    directory: String,
    include_env: bool,
) -> std::result::Result<(), String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let m = registry(&manifest_path(&app)?)?;
        let p = get_profile(&m, &id)?;
        let dest = Destination::create(directory.into())?;
        if let Some(path) = p.root_path {
            copy_graph(&path, &dest, !include_env)?;
        } else {
            dest.write(&dest.root(), "# Alacritty configuration\n")?;
        }
        let mut settings = p.launch_settings;
        if !include_env {
            settings.env.clear();
        }
        let pkg = PortableManifest {
            schema_version: VERSION,
            name: p.name,
            description: p.description,
            root: "alacritty.toml".into(),
            launch_settings: settings,
        };
        dest.write(
            &dest.path.join("profile.json"),
            &serde_json::to_string_pretty(&pkg)?,
        )?;
        dest.retain();
        Ok(())
    })())
}
fn inspect_package(source: &Path) -> Result<(PortableManifest, SourceGraph)> {
    ensure!(source.is_absolute(), "choose absolute package directory");
    ensure!(
        !fs::symlink_metadata(source)?.file_type().is_symlink(),
        "linked package directory"
    );
    let source = fs::canonicalize(source)?;
    // Reject file links/hardlinks and non-flat import references before reading them.
    let path = source.join("profile.json");
    crate::config_graph::revision::writable_identity(&path)?;
    let meta = fs::metadata(&path)?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_FILE,
        "invalid package manifest"
    );
    let p: PortableManifest = serde_json::from_slice(&fs::read(&path)?)?;
    ensure!(
        p.schema_version == VERSION && p.root == "alacritty.toml",
        "unsupported package format"
    );
    fn walk(
        base: &Path,
        file: &Path,
        graph: &mut SourceGraph,
        stack: &mut BTreeSet<PathBuf>,
        depth: usize,
        count: &mut usize,
        total: &mut usize,
    ) -> Result<()> {
        *count += 1;
        ensure!(depth <= 5 && *count <= MAX_REFS, "package graph too large");
        ensure!(stack.insert(file.to_owned()), "cyclic package import");
        crate::config_graph::revision::writable_identity(file)?;
        let meta = fs::metadata(file)?;
        ensure!(
            meta.is_file() && meta.len() <= MAX_FILE,
            "invalid package file"
        );
        let identity = root_identity(file)?;
        let raw = fs::read_to_string(file)?;
        ensure!(
            root_identity(file)? == identity && raw.len() <= MAX_FILE as usize,
            "package source changed"
        );
        if !graph.contains_key(file) {
            *total += raw.len();
            ensure!(*total <= MAX_TOTAL, "package graph too large");
            graph.insert(file.to_owned(), raw.clone());
        }
        let doc: DocumentMut = raw.parse()?;
        for import in import_paths(&doc)? {
            let p = Path::new(&import);
            ensure!(
                p.components().count() == 1
                    && matches!(p.components().next(), Some(std::path::Component::Normal(_)))
                    && p.extension().is_some_and(|x| x == "toml"),
                "package imports must be local relative TOML files"
            );
            walk(base, &base.join(p), graph, stack, depth + 1, count, total)?;
        }
        stack.remove(file);
        Ok(())
    }
    let mut graph = BTreeMap::new();
    walk(
        &source,
        &source.join(&p.root),
        &mut graph,
        &mut BTreeSet::new(),
        0,
        &mut 0,
        &mut 0,
    )?;
    Ok((p, graph))
}
#[tauri::command]
pub fn import_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    source_directory: String,
    directory: String,
) -> std::result::Result<Profile, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        let source = PathBuf::from(source_directory);
        let (pkg, graph) = inspect_package(&source)?;
        let dest = Destination::create(directory.into())?;
        write_copied_graph(
            &fs::canonicalize(&source)?.join(&pkg.root),
            &graph,
            &dest,
            false,
        )?;
        let mut e = register(
            &mut m,
            name,
            pkg.description,
            dest.root(),
            Kind::Independent,
            vec![],
        )?;
        e.launch_settings = pkg.launch_settings;
        *m.profiles.last_mut().context("registration missing")? = e.clone();
        atomic_registry(&mp, &m)?;
        dest.retain();
        Ok(profile(&e))
    })())
}

fn executable(path: &Path) -> bool {
    if !path.is_absolute() || !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        true
    }
}
#[tauri::command]
pub fn profile_shells() -> Vec<String> {
    let mut choices = vec![];
    #[cfg(unix)]
    {
        if let Some(p) = std::env::var_os("SHELL") {
            choices.push(PathBuf::from(p));
        }
        for p in [
            "/bin/sh",
            "/bin/bash",
            "/bin/zsh",
            "/usr/bin/fish",
            "/usr/local/bin/fish",
            "/opt/homebrew/bin/fish",
        ] {
            choices.push(p.into());
        }
        if let Ok(shells) = fs::read_to_string("/etc/shells") {
            choices.extend(
                shells
                    .lines()
                    .filter(|p| p.starts_with('/'))
                    .map(PathBuf::from),
            );
        }
    }
    #[cfg(windows)]
    {
        if let Some(p) = std::env::var_os("COMSPEC") {
            choices.push(PathBuf::from(p));
        }
        if let Some(p) = std::env::var_os("SystemRoot").map(PathBuf::from) {
            choices.push(p.join("System32/WindowsPowerShell/v1.0/powershell.exe"));
            choices.push(p.join("System32/wsl.exe"));
        }
        if let Some(p) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
            choices.push(p.join("PowerShell/7/pwsh.exe"));
            choices.push(p.join("Git/bin/bash.exe"));
        }
    }
    choices.retain(|p| executable(p));
    choices.sort();
    choices.dedup();
    choices
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}
fn validate_settings(s: &LaunchSettings) -> Result<()> {
    if let Some(d) = &s.working_directory {
        let p = Path::new(d);
        ensure!(
            p.is_absolute() && p.is_dir(),
            "working directory does not exist"
        );
    }
    if let Some(p) = &s.shell_program {
        ensure!(
            executable(Path::new(p)),
            "shell executable missing or invalid"
        );
    } else {
        ensure!(s.shell_args.is_empty(), "choose a shell for arguments");
    }
    ensure!(
        s.shell_args.len() <= 128
            && s.shell_args
                .iter()
                .all(|x| x.len() <= 16384 && !x.contains('\0')),
        "invalid shell arguments"
    );
    ensure!(
        s.env.len() <= 128
            && s.env.iter().all(|(k, v)| !k.is_empty()
                && k.len() <= 128
                && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !v.contains('\0')
                && v.len() <= 16384),
        "invalid environment variables"
    );
    // These variables can alter default discovery or cause dynamic loader code execution before review.
    ensure!(
        !s.env.keys().any(|k| matches!(
            k.to_ascii_uppercase().as_str(),
            "HOME"
                | "XDG_CONFIG_HOME"
                | "APPDATA"
                | "PATH"
                | "LD_PRELOAD"
                | "LD_LIBRARY_PATH"
                | "DYLD_INSERT_LIBRARIES"
                | "DYLD_LIBRARY_PATH"
        )),
        "configuration discovery and loader variables cannot be overridden"
    );
    Ok(())
}
#[tauri::command]
pub fn update_profile_launch_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    settings: LaunchSettings,
) -> std::result::Result<Profile, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        validate_settings(&settings)?;
        let mp = manifest_path(&app)?;
        let mut m = registry(&mp)?;
        if id == DEFAULT_ID {
            m.default_launch_settings = settings;
        } else {
            mutate_entry(&mut m, &id)?.launch_settings = settings;
        }
        atomic_registry(&mp, &m)?;
        get_profile(&m, &id)
    })())
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchReview {
    profile_id: String,
    binary: String,
    version: String,
    root_path: Option<PathBuf>,
    arguments: Vec<String>,
    working_directory: Option<String>,
    shell_program: Option<String>,
    shell_args: Vec<String>,
    environment_keys: Vec<String>,
    command_sources: Vec<String>,
    fingerprint: String,
}
fn effective_launch_config(root: &Path, graph: &SourceGraph) -> Result<toml::Value> {
    fn merge(base: &mut toml::Value, top: toml::Value) {
        match (base, top) {
            (toml::Value::Array(a), toml::Value::Array(mut b)) => a.append(&mut b),
            (toml::Value::Table(a), toml::Value::Table(b)) => {
                for (k, v) in b {
                    if let Some(old) = a.get_mut(&k) {
                        merge(old, v)
                    } else {
                        a.insert(k, v);
                    }
                }
            }
            (a, b) => *a = b,
        }
    }
    let root = fs::canonicalize(root)?;
    let current: toml::Value =
        toml::from_str(graph.get(&root).context("missing launch config source")?)?;
    let mut result = toml::Value::Table(toml::Table::new());
    if let Some(imports) = current
        .get("import")
        .or_else(|| current.get("general").and_then(|t| t.get("import")))
    {
        for value in imports.as_array().context("invalid import list")? {
            let child = resolve(&root, value.as_str().context("invalid import path")?)?;
            merge(&mut result, effective_launch_config(&child, graph)?);
        }
    }
    merge(&mut result, current);
    Ok(result)
}
fn native_shell(v: &toml::Value) -> Result<(Option<String>, Vec<String>)> {
    if let Some(shell) = v
        .get("shell")
        .or_else(|| v.get("terminal").and_then(|t| t.get("shell")))
    {
        if let Some(p) = shell.as_str() {
            return Ok((Some(p.into()), vec![]));
        }
        let program = shell
            .get("program")
            .and_then(toml::Value::as_str)
            .context("invalid configured shell program; check with Doctor")?;
        let args = shell
            .get("args")
            .map(|a| {
                a.as_array()
                    .context("invalid shell argument list")
                    .and_then(|a| {
                        a.iter()
                            .map(|s| {
                                s.as_str()
                                    .map(str::to_owned)
                                    .context("invalid shell argument")
                            })
                            .collect()
                    })
            })
            .transpose()?
            .unwrap_or_default();
        return Ok((Some(program.into()), args));
    }
    #[cfg(unix)]
    {
        Ok((
            std::env::var("SHELL").ok().filter(|s| !s.is_empty()),
            vec![],
        ))
    }
    #[cfg(windows)]
    {
        Ok((Some("powershell".into()), vec![]))
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok((None, vec![]))
    }
}
fn launch_data(
    m: &Manifest,
    id: &str,
    exe: Option<&str>,
) -> Result<(LaunchReview, Vec<String>, BTreeMap<String, String>)> {
    use std::hash::{Hash, Hasher};
    let p = get_profile(m, id)?;
    ensure!(
        matches!(p.status, Status::Ready | Status::ReadOnly | Status::BuiltIn),
        "configuration invalid; check with Config Doctor"
    );
    let rt = inspect_runtime(exe);
    let binary = rt.executable.context("Alacritty executable not found")?;
    let version = rt.version.context("Alacritty version unavailable")?;
    ensure!(
        version.starts_with("0.17.")
            || version.starts_with("0.16.")
            || version.starts_with("0.15."),
        "unverified Alacritty version"
    );
    if id == DEFAULT_ID {
        ensure!(
            discover_for(Some(&version)) == p.root_path,
            "Alacritty native default discovery changed for selected binary; refresh profile"
        );
    }
    let settings = &p.launch_settings;
    validate_settings(settings)?;
    let mut args = vec![];
    let mut review_args = vec![];
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hash);
    binary.hash(&mut hash);
    version.hash(&mut hash);
    p.root_path.hash(&mut hash);
    let mut env = BTreeSet::new();
    let mut command_sources = vec![];
    let mut effective = toml::Value::Table(toml::Table::new());
    if let Some(path) = &p.root_path {
        if id != DEFAULT_ID {
            args.extend(["--config-file".into(), path.to_string_lossy().into_owned()]);
        }
        let graph = read_graph(path)?;
        effective = effective_launch_config(path, &graph)?;
        for (file, raw) in graph {
            file.hash(&mut hash);
            raw.hash(&mut hash);
            let v: toml::Value = toml::from_str(&raw)?;
            if let Some(t) = v.get("env").and_then(toml::Value::as_table) {
                env.extend(t.keys().cloned());
            }
            // Existing executable content is not invoked during review. Explicitly identify files that may invoke programs.
            if v.get("shell").is_some()
                || v.get("terminal").and_then(|t| t.get("shell")).is_some()
                || raw.contains("command")
                || raw.contains("program")
            {
                command_sources.push(file.to_string_lossy().into_owned());
            }
        }
    }
    if let Some(dir) = &settings.working_directory {
        args.extend(["--working-directory".into(), dir.clone()]);
    }
    review_args.extend(args.clone());
    for key in settings.env.keys() {
        let collision = effective
            .get("env")
            .and_then(toml::Value::as_table)
            .is_some_and(|t| {
                t.keys().any(|k| {
                    if cfg!(windows) {
                        k.eq_ignore_ascii_case(key)
                    } else {
                        k == key
                    }
                })
            });
        ensure!(
            !collision,
            "launch environment conflicts with a saved TOML variable; edit configuration or remove the launch override"
        );
        env.insert(key.clone());
    }
    settings.env.hash(&mut hash);
    if let Some(program) = &settings.shell_program {
        args.extend(["--command".into(), program.clone()]);
        args.extend(settings.shell_args.clone());
        review_args.extend(["--command".into(), program.clone()]);
        review_args.extend(settings.shell_args.clone());
    }
    let (shell_program, shell_args) = if settings.shell_program.is_some() {
        (settings.shell_program.clone(), settings.shell_args.clone())
    } else {
        native_shell(&effective)?
    };
    let working_directory = settings
        .working_directory
        .clone()
        .or_else(|| {
            effective
                .get("working_directory")
                .or_else(|| {
                    effective
                        .get("general")
                        .and_then(|t| t.get("working_directory"))
                })
                .and_then(toml::Value::as_str)
                .filter(|v| *v != "None")
                .map(str::to_owned)
        })
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .map(|p| p.to_string_lossy().into_owned())
        });
    if let Some(dir) = &working_directory {
        ensure!(
            Path::new(dir).is_dir(),
            "configured working directory does not exist; review launch settings"
        );
    }
    shell_program.hash(&mut hash);
    shell_args.hash(&mut hash);
    working_directory.hash(&mut hash);
    args.hash(&mut hash);
    let metadata = fs::metadata(&binary)?;
    root_identity(Path::new(&binary))?
        .file_identity
        .hash(&mut hash);
    metadata.len().hash(&mut hash);
    metadata.modified()?.hash(&mut hash);
    let fingerprint = format!("{:016x}", hash.finish());
    Ok((
        LaunchReview {
            profile_id: id.into(),
            binary,
            version,
            root_path: p.root_path,
            arguments: review_args,
            working_directory,
            shell_program,
            shell_args,
            environment_keys: env.into_iter().collect(),
            command_sources,
            fingerprint,
        },
        args,
        settings.env.clone(),
    ))
}
#[tauri::command]
pub fn prepare_profile_launch(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    executable: Option<String>,
) -> std::result::Result<LaunchReview, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let m = registry(&manifest_path(&app)?)?;
        Ok(launch_data(&m, &id, executable.as_deref())?.0)
    })())
}
#[tauri::command]
pub fn launch_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    executable: Option<String>,
    fingerprint: String,
) -> std::result::Result<u32, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let m = registry(&manifest_path(&app)?)?;
        let (review, args, environment) = launch_data(&m, &id, executable.as_deref())?;
        ensure!(
            review.fingerprint == fingerprint,
            "launch details changed; review again"
        );
        let mut child = Command::new(review.binary)
            .args(args)
            .envs(environment)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Alacritty could not be started")?;
        let pid = child.id();
        // Detect obvious startup errors without claiming that a GUI window is verified.
        std::thread::sleep(std::time::Duration::from_millis(180));
        if child.try_wait()?.is_some() {
            bail!("Alacritty exited before its window could be verified");
        }

        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(pid)
    })())
}

pub(crate) fn binding_for_path(app: &AppHandle, path: &Path) -> Result<Option<ProfileBinding>> {
    let identity = root_identity(path)?;
    let mp = manifest_path(app)?;
    if let Some(root) = discover().or_else(default_target)
        && root_identity(&root).is_ok_and(|r| r.same_file(&identity))
    {
        return Ok(Some(ProfileBinding {
            profile_id: DEFAULT_ID.into(),
            manifest_path: mp,
            root_path: Some(identity.canonical_path),
        }));
    }
    // An invalid registry must not make the old Open workflow unavailable.
    if let Ok(m) = registry(&mp) {
        for entry in m.profiles {
            if root_identity(&entry.root_path).is_ok_and(|r| r.same_file(&identity)) {
                return Ok(Some(ProfileBinding {
                    profile_id: entry.id,
                    manifest_path: mp,
                    root_path: Some(identity.canonical_path),
                }));
            }
        }
    }
    Ok(None)
}
/// A virtual profile must still be native Default and no actual native
/// configuration may have appeared since selection (including invalid/YAML).
pub(crate) fn verify_builtin_preview(binding: &ProfileBinding) -> Result<()> {
    ensure!(
        binding.profile_id == DEFAULT_ID && binding.root_path.is_none() && discover().is_none(),
        "Default discovery changed; reselect before previewing"
    );
    Ok(())
}

pub(crate) fn verify_binding(binding: &ProfileBinding, graph: &ConfigGraph) -> Result<()> {
    ensure!(
        binding.root_path.as_ref() == Some(&graph.root_path),
        "selected profile root changed; reselect before saving"
    );
    let mut shared = BTreeSet::new();
    let root = if binding.profile_id == DEFAULT_ID {
        discover().context("native Default discovery changed; reload before editing")?
    } else {
        let m = registry(&binding.manifest_path)?;
        let p = m
            .profiles
            .into_iter()
            .find(|p| p.id == binding.profile_id)
            .context("profile removed; reselect before editing")?;
        if let Some(default) = discover() {
            ensure!(
                !root_identity(&default)?.same_file(&root_identity(&p.root_path)?),
                "profile now aliases Default; reselect"
            );
        }
        if p.kind == Kind::Shared {
            for source in &p.shared_sources {
                shared.extend(read_graph(source)?.keys().cloned());
            }
        }
        p.root_path
    };
    let identity = root_identity(&root)?;
    ensure!(
        identity == graph.revision().root_identity,
        "profile binding or file identity changed; reload before editing"
    );
    ensure!(
        &shared == graph.shared_source_paths(),
        "shared profile ownership changed; reload before editing"
    );
    Ok(())
}
#[tauri::command]
pub fn resolve_profile_for_path(
    app: AppHandle,
    path: String,
) -> std::result::Result<Option<String>, String> {
    string_err(binding_for_path(&app, Path::new(&path)).map(|b| b.map(|b| b.profile_id)))
}
#[tauri::command]
pub fn recover_profile_registry(
    app: AppHandle,
    state: State<'_, AppState>,
) -> std::result::Result<String, String> {
    string_err((|| {
        let _write = state.write_guard().map_err(anyhow::Error::msg)?;
        let path = manifest_path(&app)?;
        ensure!(
            state
                .selected_binding()
                .map_err(anyhow::Error::msg)?
                .is_none_or(|b| b.profile_id == DEFAULT_ID),
            "select Default before recovering registry"
        );
        ensure!(registry(&path).is_err(), "registry is already valid");
        // Do not replace a linked manifest or destroy any draft/graph.
        ensure!(
            !fs::symlink_metadata(&path)?.file_type().is_symlink(),
            "linked manifest is not safe to recover"
        );
        crate::config_graph::revision::writable_identity(&fs::canonicalize(&path)?)?;
        let bytes = fs::read(&path)?;
        ensure!(
            bytes.len() <= 16 * 1024 * 1024,
            "manifest exceeds recovery size limit"
        );
        let backup = path.with_file_name(format!("profiles-invalid-{}.json", Uuid::new_v4()));
        let mut out = private_new_file(&backup)?;
        out.write_all(&bytes)?;
        out.sync_all()?;
        ensure!(
            fs::read(&path)? == bytes,
            "manifest changed while recovering"
        );
        atomic_registry(&path, &Manifest::default())?;
        Ok(backup.to_string_lossy().into_owned())
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    #[cfg(unix)]
    #[test]
    fn native_discovery_prefixed_xdg_before_unprefixed_and_yml_only() {
        let home = PathBuf::from("/fixture/home");
        let user = PathBuf::from("/fixture/config");
        let system = PathBuf::from("/fixture/xdg");
        let paths = unix_candidates(
            "toml",
            Some(user.clone()),
            vec![system.clone()],
            Some(home),
            false,
        );
        assert_eq!(paths[0], user.join("alacritty/alacritty.toml"));
        assert_eq!(paths[1], system.join("alacritty/alacritty.toml"));
        assert_eq!(paths[2], user.join("alacritty.toml"));
        assert!(!paths.iter().any(|p| p.starts_with("/etc/alacritty")));
        let candidate = |suffix: &str| vec![PathBuf::from(format!("/fixture/alacritty.{suffix}"))];
        assert!(
            select_default(candidate, |p| p.extension().is_some_and(|x| x == "yaml")).is_none()
        );
        assert!(
            select_default(candidate, |p| p.extension().is_some_and(|x| x == "yml"))
                .unwrap()
                .ends_with("alacritty.yml")
        );
    }
    #[test]
    fn recent_profiles_order_is_bounded_and_default_stays_pinned() {
        let mut m = Manifest::default();
        for id in ["a", "b", "c", "d", "e", "f", "b", DEFAULT_ID] {
            m.record_opened(id);
        }
        assert_eq!(m.last_opened.as_deref(), Some(DEFAULT_ID));
        assert_eq!(m.recent_ids, vec!["b", "f", "e", "d", "c"]);
    }
    #[test]
    fn manifest_reserved_id_and_corruption_original_preserved() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("profiles.json");
        assert!(registry(&path).unwrap().profiles.is_empty());
        let m = Manifest {
            last_opened: Some(DEFAULT_ID.into()),
            ..Manifest::default()
        };
        atomic_registry(&path, &m).unwrap();
        assert_eq!(
            registry(&path).unwrap().last_opened.as_deref(),
            Some(DEFAULT_ID)
        );
        fs::write(&path, b"not JSON").unwrap();
        assert!(registry(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"not JSON");
        assert!(entry_id(DEFAULT_ID).is_err());
    }
    #[test]
    fn default_creation_prevalidates_manifest_before_creating_parent_or_file() {
        let temp = TempDir::new().unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        let manifest = root.join("profiles-v1.json");
        let target = root.join("new-config/alacritty/alacritty.toml");
        let corrupt = b"{not valid json";
        fs::write(&manifest, corrupt).unwrap();

        assert!(create_default_file(&manifest, &target).is_err());
        assert!(!root.join("new-config").exists());
        assert!(!target.exists());
        assert_eq!(fs::read(&manifest).unwrap(), corrupt);

        // No registry on first use is valid; no manifest is created until
        // the normal select_impl writes it after discovery is verified.
        fs::remove_file(&manifest).unwrap();
        let initial = create_default_file(&manifest, &target).unwrap();
        assert!(initial.profiles.is_empty());
        assert_eq!(
            fs::read_to_string(&target).unwrap(),
            "# Alacritty configuration\n"
        );
        assert!(!manifest.exists());
    }
    #[test]
    fn independent_graph_copy_repeated_nested_references_and_comments() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("root.toml");
        let base = temp.path().join("base file.toml");
        let nested = temp.path().join("nested.toml");
        let original =
            "[general]\nimport=['base file.toml','base file.toml'] # imports\n[font]\nsize=13\n";
        fs::write(&root, original).unwrap();
        fs::write(
            &base,
            "[general]\nimport=['nested.toml']\n[env]\nSECRET='fixture'\n",
        )
        .unwrap();
        fs::write(&nested, "# unknown kept\n[unknown]\nfoo='bar'\n").unwrap();
        let dest = Destination::create(temp.path().join("copy")).unwrap();
        copy_graph(&root, &dest, true).unwrap();
        let raw = fs::read_to_string(dest.root()).unwrap();
        assert!(raw.contains("# imports"));
        let doc: DocumentMut = raw.parse().unwrap();
        let imports = import_paths(&doc).unwrap();
        assert_eq!(imports[0], imports[1]);
        let copied = fs::read_to_string(dest.path.join(&imports[0])).unwrap();
        assert!(!copied.contains("SECRET"));
        assert_eq!(fs::read_to_string(root).unwrap(), original);
        assert!(fs::read_to_string(base).unwrap().contains("SECRET"));
        assert!(fs::read_to_string(nested).unwrap().contains("unknown kept"));
    }
    #[test]
    fn missing_import_collision_and_traversal_rejected() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("bad.toml");
        fs::write(&root, "[general]\nimport=['missing.toml']\n").unwrap();
        let d = temp.path().join("new");
        {
            let dest = Destination::create(d.clone()).unwrap();
            assert!(copy_graph(&root, &dest, false).is_err());
        }
        assert!(!d.exists());
        assert!(Destination::create(temp.path().to_owned()).is_err());
        let package = temp.path().join("pkg");
        fs::create_dir(&package).unwrap();
        fs::write(package.join("profile.json"),r#"{"schemaVersion":1,"name":"P","description":"","root":"alacritty.toml","launchSettings":{}}"#).unwrap();
        fs::write(
            package.join("alacritty.toml"),
            "[general]\nimport=['../bad.toml']\n",
        )
        .unwrap();
        assert!(inspect_package(&package).is_err());
    }
    #[test]
    fn selected_registry_root_change_rejects_old_editor_binding() {
        let temp = TempDir::new().unwrap();
        let a = temp.path().join("a.toml");
        let b = temp.path().join("b.toml");
        fs::write(&a, "[window]\nopacity=0.8\n").unwrap();
        fs::write(&b, "[window]\nopacity=0.7\n").unwrap();
        let graph = ConfigGraph::load(&a).unwrap();
        let id = Uuid::new_v4().to_string();
        let path = temp.path().join("profiles.json");
        let mut manifest = Manifest {
            profiles: vec![Entry {
                id: id.clone(),
                name: "Work".into(),
                description: String::new(),
                kind: Kind::External,
                root_path: a.clone(),
                launch_settings: LaunchSettings::default(),
                shared_sources: vec![],
            }],
            ..Manifest::default()
        };
        atomic_registry(&path, &manifest).unwrap();
        let binding = ProfileBinding {
            profile_id: id,
            manifest_path: path.clone(),
            root_path: Some(graph.root_path.clone()),
        };
        assert!(verify_binding(&binding, &graph).is_ok());
        manifest.profiles[0].root_path = b;
        atomic_registry(&path, &manifest).unwrap();
        assert!(verify_binding(&binding, &graph).is_err());
        assert_eq!(fs::read_to_string(a).unwrap(), "[window]\nopacity=0.8\n");
    }
    #[test]
    fn settings_fail_safely() {
        let mut s = LaunchSettings::default();
        s.shell_args.push("argument".into());
        assert!(validate_settings(&s).is_err());
        s.shell_args.clear();
        s.env
            .insert("XDG_CONFIG_HOME".into(), "/tmp/elsewhere".into());
        assert!(validate_settings(&s).is_err());
    }
}
