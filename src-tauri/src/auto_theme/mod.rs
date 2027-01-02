//! Native system-color policy commands and foreground monitor. The state never
//! treats a webview's color preference as an OS signal. User file writes only
//! through checked graph transactions shared with Save and Profiles.
pub mod background;
mod login;
mod model;
pub use model::is_slot_backup;
mod system;
pub use background::{allow_close_to_tray, restore_background};

use crate::{
    config_graph::{ConfigGraph, content_hash, normalized, root_identity},
    config_types::Colors,
    dto::ConfigStateDto,
    state::AppState,
    theme_catalog::ThemeCatalog,
};
use anyhow::{Context, Result, ensure};
use model::{Draft, Mode, Plan, PlanDto, Policy};
use model::{
    colors_of, plan_disable, plan_edit, plan_enable, plan_restore_slot, slot_backups,
    verify_other_roots, verify_plan_sources,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Registry {
    schema_version: u32,
    policies: BTreeMap<PathBuf, Policy>,
}

struct Inner {
    registry: Registry,
    lock: Option<File>,
    pending: Option<Plan>,
    error: Option<String>,
    observed: Option<Mode>,
    confirmations: u8,
    login_launch: bool,
    login_registration_valid: bool,
    foreground_grants: BTreeSet<PathBuf>,
    last_validation: Option<Instant>,
    reload_warnings: BTreeSet<PathBuf>,
}

pub struct AutoThemeState {
    data_dir: PathBuf,
    inner: Mutex<Inner>,
}

impl AutoThemeState {
    pub fn new(data_dir: PathBuf) -> Self {
        let mut registry = Registry {
            schema_version: 1,
            policies: BTreeMap::new(),
        };
        let mut error = None;
        let path = data_dir.join("auto-theme-policies.json");
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                let read = (|| -> Result<Registry> {
                    ensure!(
                        meta.is_file()
                            && !meta.file_type().is_symlink()
                            && meta.len() <= 1024 * 1024,
                        "unsafe automatic-theme registry"
                    );
                    let canonical = normalized(&data_dir)?.join("auto-theme-policies.json");
                    let (raw, _) =
                        crate::preview_source::read_snapshot_file(&canonical, 1024 * 1024)?;
                    let r: Registry = serde_json::from_str(&raw)?;
                    ensure!(
                        r.schema_version == 1,
                        "unsupported automatic-theme registry version"
                    );
                    for (root, policy) in &r.policies {
                        ensure!(
                            &policy.root == root,
                            "invalid automatic-theme registry identity"
                        );
                    }
                    Ok(r)
                })();
                match read {
                    Ok(value) => registry = value,
                    Err(_) => error = Some("registryInvalid".into()),
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => error = Some("registryInvalid".into()),
        }
        Self {
            data_dir,
            inner: Mutex::new(Inner {
                registry,
                lock: None,
                pending: None,
                error,
                observed: None,
                confirmations: 0,
                login_launch: std::env::args_os().any(|arg| arg == "--auto-theme-login"),
                login_registration_valid: false,
                foreground_grants: BTreeSet::new(),
                last_validation: None,
                reload_warnings: BTreeSet::new(),
            }),
        }
    }
    fn lock(&self) -> Result<MutexGuard<'_, Inner>> {
        self.inner
            .lock()
            .map_err(|_| anyhow::anyhow!("automatic theme state unavailable"))
    }
    fn writable_lock(&self, inner: &mut Inner) -> Result<()> {
        ensure!(
            inner.error.is_none(),
            "automatic-theme registry unavailable; recover it before writing"
        );
        if inner.lock.is_some() {
            return Ok(());
        }
        fs::create_dir_all(&self.data_dir)?;
        let lock_path = self.data_dir.join("auto-theme.lock");
        if let Ok(meta) = fs::symlink_metadata(&lock_path) {
            ensure!(
                meta.is_file() && !meta.file_type().is_symlink(),
                "unsafe automatic-theme lock"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(meta.nlink() == 1, "unsafe automatic-theme lock link");
            }
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(lock_path)?;
        file.try_lock().map_err(|_| {
            anyhow::anyhow!("another application instance owns automatic-theme writes")
        })?;
        // Reload after obtaining the process lock; previous read may predate an
        // earlier instance's atomic update. Corruption is never overwritten.
        let path = self.data_dir.join("auto-theme-policies.json");
        if path.exists() {
            let meta = fs::symlink_metadata(&path)?;
            ensure!(
                meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= 1024 * 1024,
                "unsafe automatic-theme registry"
            );
            let current: Registry = serde_json::from_str(&fs::read_to_string(&path)?)?;
            ensure!(
                current.schema_version == 1,
                "unsupported automatic-theme registry version"
            );
            ensure!(
                serde_json::to_vec(&current)? == serde_json::to_vec(&inner.registry)?,
                "automatic-theme registry changed; restart application before writing"
            );
        }
        inner.lock = Some(file);
        Ok(())
    }
    fn persist(&self, inner: &mut Inner) -> Result<()> {
        self.writable_lock(inner)?;
        let raw = serde_json::to_vec(&inner.registry)?;
        ensure!(
            raw.len() <= 1024 * 1024,
            "automatic-theme registry limit exceeded"
        );
        let path = self.data_dir.join("auto-theme-policies.json");
        if let Ok(meta) = fs::symlink_metadata(&path) {
            ensure!(
                meta.is_file() && !meta.file_type().is_symlink(),
                "unsafe automatic-theme registry"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(meta.nlink() == 1, "unsafe automatic-theme registry link");
            }
        }
        let mut tmp = tempfile::NamedTempFile::new_in(&self.data_dir)?;
        tmp.write_all(&raw)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

impl AutoThemeState {
    /// Read-only preview of a saved or proposed slot. Called while holding the
    /// shared writer and graph locks. Reads the actual registry and managed
    /// sources without claiming the selected slot is the currently active file.
    pub(crate) fn preview_slot(
        &self,
        graph: &ConfigGraph,
        profile_id: &str,
        slot: crate::preview_source::AutoSlot,
        has_draft: bool,
    ) -> Result<crate::preview_source::AutoSlotSnapshot> {
        use crate::preview_source::{AutoSlot, AutoSlotSnapshot, read_snapshot_file};
        ensure!(
            profile_id != crate::profiles::DEFAULT_ID,
            "Default cannot own automatic slots"
        );
        let inner = self.lock()?;
        ensure!(
            inner.error.is_none(),
            "automatic-theme registry unavailable"
        );
        // A plain read must never acquire writable_lock (which creates files).
        let registry_path = self.data_dir.join("auto-theme-policies.json");
        match fs::symlink_metadata(&registry_path) {
            Ok(meta) => {
                ensure!(
                    meta.is_file() && !meta.file_type().is_symlink(),
                    "unsafe automatic-theme registry"
                );
                let registry_path = normalized(&self.data_dir)?.join("auto-theme-policies.json");
                let (raw, _) = read_snapshot_file(&registry_path, 1024 * 1024)?;
                let registry: Registry =
                    serde_json::from_str(&raw).context("automatic-theme registry invalid")?;
                ensure!(
                    serde_json::to_vec(&registry)? == serde_json::to_vec(&inner.registry)?,
                    "automatic-theme registry changed; reload before previewing"
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                ensure!(
                    inner.registry.policies.is_empty(),
                    "automatic-theme registry changed"
                );
            }
            Err(e) => return Err(e.into()),
        }
        let Some(policy) = inner.registry.policies.get(&graph.root_path) else {
            ensure!(
                has_draft && graph.root_path.is_file() && graph.is_complete(),
                "saved automatic slot is unavailable"
            );
            return Ok(AutoSlotSnapshot {
                slot,
                colors: None,
                disk_slot: None,
                fingerprint: content_hash(&format!("proposed:{profile_id}")),
            });
        };
        ensure!(
            policy.profile_id == profile_id && policy.conflict.is_none(),
            "automatic-theme source or profile changed"
        );
        // An ordinary font draft may coexist with a stored Auto slot. Verify
        // policy against the real disk graph, not the in-memory draft graph.
        graph.verify_revision(&graph.revision())?;
        let disk = ConfigGraph::load(&graph.root_path)?;
        policy.verify(&disk)?;
        let (light, dark) = policy.read_slots()?;
        let raw = match slot {
            AutoSlot::Light => light,
            AutoSlot::Dark => dark,
        };
        let mut value: toml::Value = toml::from_str(&raw)?;
        crate::config_graph::normalize_color_aliases(&mut value);
        let colors = value
            .get("colors")
            .cloned()
            .context("saved slot has no colors")?;
        graph.verify_revision(&graph.revision())?;
        let disk_slot = match policy.applied_mode {
            Mode::Light => AutoSlot::Light,
            Mode::Dark => AutoSlot::Dark,
        };
        let fingerprint = content_hash(&serde_json::to_string(&(
            policy,
            inner.observed,
            content_hash(&raw),
        ))?);
        Ok(AutoSlotSnapshot {
            slot,
            colors: Some(colors),
            fingerprint,
            disk_slot: Some(disk_slot),
        })
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotStatus {
    path: PathBuf,
    source_path: Option<PathBuf>,
    colors: Option<Colors>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoStatus {
    pub root_path: PathBuf,
    pub status: &'static str,
    pub system_mode: Option<Mode>,
    pub expected_mode: Option<Mode>,
    pub disk_mode: Option<Mode>,
    pub terminal_verified: bool,
    pub reason: Option<String>,
    pub managed: bool,
    pub paused: bool,
    pub light: Option<SlotStatus>,
    pub dark: Option<SlotStatus>,
    pub active_path: Option<PathBuf>,
    pub live_reload: bool,
    pub reload_notification_failed: bool,
    pub root_metadata_reload: bool,
    pub allow_tray: bool,
    pub allow_login_start: bool,
    pub slot_backups: Vec<PathBuf>,
}

fn login_blocked(inner: &Inner, policy: &Policy) -> bool {
    inner.login_launch
        && (!policy.allow_login_start || !inner.login_registration_valid)
        && !inner.foreground_grants.contains(&policy.root)
}
fn status(
    root: &Path,
    graph: Option<&ConfigGraph>,
    inner: &Inner,
    mode: Option<Mode>,
    editor_busy: bool,
) -> AutoStatus {
    let policy = inner.registry.policies.get(root);
    let blocked = policy.is_some_and(|p| login_blocked(inner, p));
    let reason = inner
        .error
        .clone()
        .or_else(|| policy.and_then(|p| p.conflict.clone()))
        .or_else(|| {
            if policy.is_some_and(|p| p.paused) {
                Some("userPaused".into())
            } else {
                None
            }
        })
        .or_else(|| {
            if blocked {
                Some(
                    if inner.login_registration_valid {
                        "loginNotAuthorized"
                    } else {
                        "loginRegistrationInvalid"
                    }
                    .into(),
                )
            } else {
                None
            }
        })
        .or_else(|| {
            if editor_busy && policy.is_some() {
                Some("editorBusy".into())
            } else {
                None
            }
        })
        .or_else(|| {
            if mode.is_none() {
                Some("systemUnavailable".into())
            } else {
                None
            }
        })
        .or_else(|| {
            if !root.exists() {
                Some("noConfig".into())
            } else {
                None
            }
        })
        .or_else(|| {
            if graph.is_some_and(|g| g.read_only) {
                Some("readOnly".into())
            } else {
                None
            }
        });
    let safe_policy = policy.filter(|p| p.validate_location().is_ok());
    let read = |path: &Path| {
        fs::metadata(path)
            .ok()
            .filter(|m| m.len() <= 2 * 1024 * 1024)
            .and_then(|_| fs::read_to_string(path).ok())
    };
    let slot = |path: PathBuf, hash: &str, source_path: Option<PathBuf>| SlotStatus {
        source_path,
        colors: read(&path)
            .filter(|raw| content_hash(raw) == hash)
            .and_then(|raw| colors_of(&raw, &path).ok()),
        path,
    };
    let disk = safe_policy.and_then(|p| {
        read(&p.active_path()).and_then(|raw| {
            if content_hash(&raw) == p.active_hash {
                Some(p.applied_mode)
            } else {
                None
            }
        })
    });
    let reason = reason.or_else(|| {
        if policy.is_some() && disk.is_none() {
            Some("configChanged".into())
        } else {
            None
        }
    });
    let state = if inner.error.is_some()
        || policy.is_some_and(|p| p.conflict.is_some())
        || (policy.is_some() && disk.is_none())
    {
        "error"
    } else if policy.is_none() {
        "off"
    } else if policy.is_some_and(|p| p.paused) || editor_busy || mode.is_none() || blocked {
        "paused"
    } else if disk.is_some() && disk == mode {
        "active"
    } else {
        "ready"
    };
    AutoStatus {
        root_path: root.to_owned(),
        status: state,
        system_mode: mode,
        expected_mode: mode,
        disk_mode: disk,
        terminal_verified: false,
        reason,
        managed: policy.is_some(),
        paused: policy.is_some_and(|p| p.paused),
        light: safe_policy.map(|p| slot(p.light_path(), &p.light_hash, p.light_source.clone())),
        dark: safe_policy.map(|p| slot(p.dark_path(), &p.dark_hash, p.dark_source.clone())),
        active_path: policy.map(Policy::active_path),
        live_reload: policy
            .map(|p| p.live_reload)
            .or_else(|| graph.map(|g| g.merged.general.live_config_reload))
            .unwrap_or(true),
        root_metadata_reload: policy.is_some_and(|p| p.root_metadata_reload),
        reload_notification_failed: inner.reload_warnings.contains(root)
            || policy.is_some_and(|p| p.reload_notification_failed),
        allow_tray: policy.is_some_and(|p| p.allow_tray),
        allow_login_start: policy.is_some_and(|p| p.allow_login_start),
        slot_backups: graph
            .zip(policy)
            .map(|(g, p)| slot_backups(g, p))
            .unwrap_or_default(),
    }
}

fn actual_root(graph: Option<&ConfigGraph>, path: &Path) -> Result<PathBuf> {
    let current = graph.context("configuration has not been loaded")?;
    let normalized = normalized(path)?;
    ensure!(
        normalized == current.root_path,
        "configuration target changed; reopen automatic themes"
    );
    Ok(normalized)
}
fn id() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}
fn public_error<T>(result: Result<T>) -> std::result::Result<T, String> {
    // User-facing errors use bounded curated context (never dump raw TOML or
    // subprocess output). File diagnostics remain explicitly on Doctor.
    result.map_err(|e| e.to_string())
}
fn ownership(app: &AppHandle, root: &Path) -> Result<(String, Vec<(String, PathBuf)>)> {
    let roots = crate::profiles::registered_roots(app)?;
    let identity = root_identity(root)?;
    let matches = roots
        .iter()
        .filter_map(|(id, path)| {
            root_identity(path)
                .ok()
                .filter(|r| r.same_file(&identity))
                .map(|_| id.clone())
        })
        .collect::<Vec<_>>();
    ensure!(
        matches.len() == 1,
        "automatic themes require one uniquely registered Profile; open Profiles to register or resolve the conflict"
    );
    Ok((matches[0].clone(), roots))
}

#[tauri::command]
pub fn auto_status(
    root_path: PathBuf,
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
) -> std::result::Result<AutoStatus, String> {
    public_error((|| {
        let mode = system::mode(&app);
        let graph = state
            .graph
            .lock()
            .map_err(|_| anyhow::anyhow!("configuration unavailable"))?;
        let root = normalized(&root_path)?;
        let view = graph.as_ref().filter(|g| g.root_path == root);
        let inner = automatic.lock()?;
        Ok(status(
            &root,
            view,
            &inner,
            mode,
            state.editor_busy() || view.is_some_and(|g| g.dirty),
        ))
    })())
}

#[tauri::command]
pub fn auto_plan(
    root_path: PathBuf,
    draft: Draft,
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
) -> std::result::Result<PlanDto, String> {
    public_error((|| {
        let mode = system::mode(&app);
        let _writer = state.write_guard().map_err(anyhow::Error::msg)?;
        let graph = state
            .graph
            .lock()
            .map_err(|_| anyhow::anyhow!("configuration unavailable"))?;
        let root = actual_root(graph.as_ref(), &root_path)?;
        let graph = graph.as_ref().context("configuration unavailable")?;
        crate::commands::config::verify_active_binding(&state, graph)?;
        ensure!(
            !graph.dirty,
            "save or discard ordinary configuration changes first"
        );
        let (profile_id, roots) = ownership(&app, &root)?;
        let mut inner = automatic.lock()?;
        ensure!(
            inner.error.is_none(),
            "automatic-theme registry unavailable"
        );
        let catalog = ThemeCatalog::load(
            &graph.config_dir(),
            state.runtime_paths.resource_dir.as_deref(),
        )?;
        let plan=match (inner.registry.policies.get(&root),draft.disable){
            (Some(policy),Some(choice))=>{
                ensure!(policy.profile_id==profile_id,"Profile identity changed");
                plan_disable(graph,policy,choice,mode,id())?
            }
            (Some(policy),None)=>{
                ensure!(policy.profile_id==profile_id,"Profile identity changed");
                if let Some(backup)=draft.restore_backup.as_deref(){
                    ensure!(draft.light.is_none()&&draft.dark.is_none(),"choose either a slot backup or new color edits");
                    plan_restore_slot(graph,policy,backup,mode,id())?
                }else{plan_edit(graph,policy,&draft,mode,&catalog,id())?}
            }
            (None,None) if draft.restore_backup.is_some()=>anyhow::bail!("automatic theme is not enabled"),
            (None,None)=>plan_enable(graph,profile_id,&draft,mode.context("system appearance is unavailable; keep Manual mode or try again after enabling your system appearance preference")?,&catalog,id())?,
            (None,Some(_))=>anyhow::bail!("automatic theme is already disabled")
        };
        if plan.dto.kind != "keep"
            && let Some(policy) = plan.policy.as_ref().or(plan.previous.as_ref())
        {
            verify_other_roots(&root, &policy.active_path(), &roots)?;
        }
        let dto = plan.dto.clone();
        inner.pending = Some(plan);
        Ok(dto)
    })())
}

#[tauri::command]
pub fn auto_cancel(
    plan_id: String,
    automatic: State<'_, AutoThemeState>,
) -> std::result::Result<(), String> {
    public_error((|| {
        let mut inner = automatic.lock()?;
        if inner.pending.as_ref().is_some_and(|p| p.dto.id == plan_id) {
            inner.pending = None;
        }
        Ok(())
    })())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoChangeEvent {
    pub root_path: PathBuf,
    pub config: Option<ConfigStateDto>,
}

#[tauri::command]
pub fn auto_confirm(
    plan_id: String,
    root_path: PathBuf,
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
) -> std::result::Result<AutoStatus, String> {
    public_error((|| {
        let mode = system::mode(&app);
        let _writer = state.write_guard().map_err(anyhow::Error::msg)?;
        let mut graph = state
            .graph
            .lock()
            .map_err(|_| anyhow::anyhow!("configuration unavailable"))?;
        let root = actual_root(graph.as_ref(), &root_path)?;
        let graph = graph.as_mut().context("configuration unavailable")?;
        crate::commands::config::verify_active_binding(&state, graph)?;
        let (profile_id, roots) = ownership(&app, &root)?;
        let mut inner = automatic.lock()?;
        let plan = inner
            .pending
            .take()
            .filter(|p| p.dto.id == plan_id)
            .context("automatic theme review expired")?;
        ensure!(
            plan.expected.root_identity.canonical_path == root && !graph.dirty,
            "configuration target changed; review the plan again"
        );
        if let Some(expected) = plan.require_mode {
            ensure!(
                mode == Some(expected),
                "system appearance changed; review the plan again"
            );
        }
        graph.verify_revision(&plan.expected)?;
        verify_plan_sources(&plan)?;
        if plan.dto.kind != "keep"
            && let Some(previous) = &plan.previous
        {
            previous.verify(graph)?;
        }
        let target = plan
            .policy
            .as_ref()
            .or(plan.previous.as_ref())
            .context("automatic-theme plan has no owner")?;
        ensure!(
            target.profile_id == profile_id,
            "Profile identity changed; review the plan again"
        );
        if plan.dto.kind != "keep" {
            verify_other_roots(&root, &target.active_path(), &roots)?;
        }
        automatic.writable_lock(&mut inner)?;
        let before_background = background::desired(&inner);
        // Durable interrupted marker *before* the disk write: a crash cannot
        // resume an uncommitted or partially committed automatic policy.
        let old = inner.registry.policies.get(&root).cloned();
        let mut interrupted = target.clone();
        interrupted.conflict = Some("transactionInterrupted".into());
        inner.registry.policies.insert(root.clone(), interrupted);
        if let Err(e) = automatic.persist(&mut inner) {
            match old {
                Some(p) => {
                    inner.registry.policies.insert(root.clone(), p);
                }
                None => {
                    inner.registry.policies.remove(&root);
                }
            }
            return Err(e);
        }
        let notify_path = if plan.writes.contains_key(&root) {
            Some(root.clone())
        } else if plan.writes.contains_key(&target.active_path()) {
            Some(target.active_path())
        } else {
            None
        };
        let notify_compat_root =
            target.root_metadata_reload && notify_path.as_ref().is_some_and(|path| path != &root);
        let result = if plan.writes.is_empty() {
            Ok(())
        } else {
            graph.commit_managed_files_with_aux(&plan.expected, plan.writes, plan.aux)
        };
        if let Err(e) = result {
            // The transaction may have rolled back. Keep it visibly paused
            // rather than assuming the disk still matches its old revision.
            if let Some(mut p) = old {
                p.conflict = Some("transactionFailed".into());
                inner.registry.policies.insert(root.clone(), p);
            } else if let Some(p) = inner.registry.policies.get_mut(&root) {
                p.conflict = Some("transactionFailed".into());
            }
            let _ = automatic.persist(&mut inner);
            return Err(e);
        }
        let notification_failed = notify_path.as_ref().map(|path| {
            let path_failed = model::notify_final_path(graph, path).is_err();
            let root_failed = notify_compat_root && model::notify_final_path(graph, &root).is_err();
            path_failed || root_failed
        });
        if let Some(mut next) = plan.policy {
            next.update_expected(graph);
            if let Some(failed) = notification_failed {
                next.reload_notification_failed = failed;
            }
            inner.reload_warnings.remove(&root);
            inner.registry.policies.insert(root.clone(), next);
            inner.foreground_grants.insert(root.clone());
        } else {
            inner.registry.policies.remove(&root);
            inner.foreground_grants.remove(&root);
            if notification_failed == Some(true) {
                inner.reload_warnings.insert(root.clone());
            } else {
                inner.reload_warnings.remove(&root);
            }
        }
        if let Err(e) = automatic.persist(&mut inner) {
            inner.error = Some("registryWriteFailed".into());
            return Err(e);
        }
        let _ = app.emit(
            "auto-theme-changed",
            AutoChangeEvent {
                root_path: root.clone(),
                config: Some(ConfigStateDto::from_graph(graph)),
            },
        );
        if let Err(err) = background::reconcile(&app, before_background, &inner) {
            inner.error = Some("backgroundCleanupFailed".into());
            return Err(err);
        }
        Ok(status(&root, Some(graph), &inner, mode, false))
    })())
}

#[tauri::command]
pub fn auto_pause(
    root_path: PathBuf,
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
) -> std::result::Result<AutoStatus, String> {
    public_error((|| {
        let mode = system::mode(&app);
        let _writer = state.write_guard().map_err(anyhow::Error::msg)?;
        let graph = state
            .graph
            .lock()
            .map_err(|_| anyhow::anyhow!("configuration unavailable"))?;
        let root = actual_root(graph.as_ref(), &root_path)?;
        let mut inner = automatic.lock()?;
        automatic.writable_lock(&mut inner)?;
        inner
            .registry
            .policies
            .get_mut(&root)
            .context("automatic theme is not enabled")?
            .paused = true;
        automatic.persist(&mut inner)?;
        Ok(status(&root, graph.as_ref(), &inner, mode, false))
    })())
}

#[tauri::command]
pub fn auto_resume(
    root_path: PathBuf,
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
) -> std::result::Result<AutoStatus, String> {
    public_error((|| {
        let mode = system::mode(&app);
        let _writer = state.write_guard().map_err(anyhow::Error::msg)?;
        ensure!(
            !state.editor_busy(),
            "save or discard changes before resuming"
        );
        let graph = state
            .graph
            .lock()
            .map_err(|_| anyhow::anyhow!("configuration unavailable"))?;
        let root = actual_root(graph.as_ref(), &root_path)?;
        let graph = graph.as_ref().context("configuration unavailable")?;
        crate::commands::config::verify_active_binding(&state, graph)?;
        let (profile_id, roots) = ownership(&app, &root)?;
        let mut inner = automatic.lock()?;
        automatic.writable_lock(&mut inner)?;
        let policy = inner
            .registry
            .policies
            .get_mut(&root)
            .context("automatic theme is not enabled")?;
        ensure!(policy.profile_id == profile_id, "Profile identity changed");
        verify_other_roots(&root, &policy.active_path(), &roots)?;
        if policy.conflict.as_deref() == Some("transactionInterrupted") {
            policy.recover_interrupted_active()?;
        }
        policy.verify_current(graph)?;
        policy.paused = false;
        policy.conflict = None;
        policy.update_expected(graph);
        inner.foreground_grants.insert(root.clone());
        automatic.persist(&mut inner)?;
        // Monitor catches latest stable OS signal, not an old queued event.
        Ok(status(&root, Some(graph), &inner, mode, false))
    })())
}

/// Call after a successful explicit global Save, under the native editor
/// writer guard. No external change is silently accepted: the existing active
/// import, slots, and exclusive color source must still match.
pub fn accept_editor_save(app: &AppHandle, graph: &ConfigGraph) {
    let Some(automatic) = app.try_state::<AutoThemeState>() else {
        return;
    };
    let Ok(mut inner) = automatic.lock() else {
        return;
    };
    if !inner.registry.policies.contains_key(&graph.root_path) {
        return;
    }
    if automatic.writable_lock(&mut inner).is_err() {
        inner.error = Some("registryWriteFailed".into());
        return;
    }
    let Some(policy) = inner.registry.policies.get_mut(&graph.root_path) else {
        return;
    };
    let verified = (|| -> Result<()> {
        ensure!(
            !graph.dirty && graph.is_complete() && !graph.read_only,
            "configuration not ready"
        );
        ensure!(
            graph.current_imports() == policy.managed_imports,
            "managed import changed"
        );
        model::verify_managed_colors(policy, &graph.snapshot()?)?;
        policy.read_slots()?;
        Ok(())
    })();
    if verified.is_ok() && policy.conflict.is_none() {
        policy.update_expected(graph);
    } else {
        policy.conflict = Some("configChanged".into());
    }
    if automatic.persist(&mut inner).is_err() {
        inner.error = Some("registryWriteFailed".into());
    }
}

/// Caller owns native writer guard. Removing a Profile unregisters this policy,
/// never deleting the terminal's existing files or stopping other profiles.
pub fn stop_profile_policy(app: &AppHandle, root: &Path) -> Result<()> {
    let Some(automatic) = app.try_state::<AutoThemeState>() else {
        return Ok(());
    };
    let root = normalized(root)?;
    let mut inner = automatic.lock()?;
    if !inner.registry.policies.contains_key(&root) {
        return Ok(());
    }
    automatic.writable_lock(&mut inner)?;
    let before_background = background::desired(&inner);
    let old = inner.registry.policies.remove(&root);
    inner.foreground_grants.remove(&root);
    if let Err(err) = automatic.persist(&mut inner) {
        if let Some(p) = old {
            inner.registry.policies.insert(root, p);
        }
        return Err(err);
    }
    if let Err(err) = background::reconcile(app, before_background, &inner) {
        inner.error = Some("backgroundCleanupFailed".into());
        return Err(err);
    }
    Ok(())
}

fn monitor_tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let automatic = app.state::<AutoThemeState>();
    {
        let Ok(inner) = automatic.lock() else { return };
        if inner.registry.policies.is_empty() || inner.error.is_some() {
            return;
        }
    }
    let mode = system::mode(app);
    // Wry native window getters dispatch synchronously to the event loop;
    // never hold a writer lock across them (UI commands may wait for writer).
    let window_visible = app
        .get_webview_window("main")
        .is_some_and(|w| w.is_visible().unwrap_or(false));
    let Ok(_writer) = state.write_guard() else {
        return;
    };
    let Ok(mut current) = state.graph.lock() else {
        return;
    };
    let Ok(mut inner) = automatic.lock() else {
        return;
    };
    if inner.observed == mode {
        inner.confirmations = inner.confirmations.saturating_add(1)
    } else {
        inner.observed = mode;
        inner.confirmations = 1;
    }
    if mode.is_none() || inner.confirmations < 2 {
        return;
    }
    let Some(mode) = mode else { return };
    if automatic.writable_lock(&mut inner).is_err() {
        inner.error = Some("writerUnavailable".into());
        return;
    }
    let roots = match crate::profiles::registered_roots(app) {
        Ok(roots) => roots,
        Err(_) => {
            inner.error = Some("profileRegistryInvalid".into());
            return;
        }
    };
    let full_scan = inner
        .last_validation
        .is_none_or(|last| last.elapsed() >= Duration::from_secs(5));
    if full_scan {
        inner.last_validation = Some(Instant::now());
    }
    let candidates = inner.registry.policies.keys().cloned().collect::<Vec<_>>();
    for root in candidates {
        let Some(mut policy) = inner.registry.policies.get(&root).cloned() else {
            continue;
        };
        if policy.paused || policy.conflict.is_some() || login_blocked(&inner, &policy) {
            continue;
        }
        if policy.applied_mode == mode && !full_scan {
            continue;
        }
        if !policy.allow_tray && !window_visible {
            continue;
        }
        let editing = current.as_ref().is_some_and(|g| g.root_path == root);
        if editing && (state.editor_busy() || current.as_ref().is_some_and(|g| g.dirty)) {
            continue;
        }
        let mut external;
        let graph = if editing {
            current.as_mut().expect("editing graph")
        } else {
            match ConfigGraph::load(&root) {
                Ok(g) => {
                    external = g;
                    &mut external
                }
                Err(_) => {
                    policy.conflict = Some("configChanged".into());
                    inner.registry.policies.insert(root.clone(), policy);
                    let _ = automatic.persist(&mut inner);
                    continue;
                }
            }
        };
        let validate = (|| -> Result<()> {
            let actual = roots
                .iter()
                .find(|(id, _)| id == &policy.profile_id)
                .context("Profile removed or default changed")?;
            ensure!(
                root_identity(&actual.1)?.same_file(&root_identity(&root)?),
                "Profile changed root"
            );
            if policy.applied_mode != mode {
                verify_other_roots(&root, &policy.active_path(), &roots)?;
            }
            policy.verify(graph)?;
            Ok(())
        })();
        if validate.is_err() {
            policy.conflict = Some("configChanged".into());
            inner.registry.policies.insert(root.clone(), policy);
            if automatic.persist(&mut inner).is_err() {
                inner.error = Some("registryWriteFailed".into());
                return;
            }
            continue;
        }
        if policy.applied_mode == mode {
            continue;
        }
        // Persist interrupted marker first. A crash leaves a recoverable,
        // explicitly paused policy rather than auto-accepting changed files.
        let mut marker = policy.clone();
        marker.conflict = Some("transactionInterrupted".into());
        inner.registry.policies.insert(root.clone(), marker);
        if automatic.persist(&mut inner).is_err() {
            inner.error = Some("registryWriteFailed".into());
            return;
        }
        let changed = match model::switch(graph, &mut policy, mode) {
            Ok(changed) => changed,
            Err(_) => {
                policy.conflict = Some("transactionFailed".into());
                false
            }
        };
        inner.registry.policies.insert(root.clone(), policy);
        if automatic.persist(&mut inner).is_err() {
            inner.error = Some("registryWriteFailed".into());
            return;
        }
        if changed {
            let config = editing.then(|| ConfigStateDto::from_graph(graph));
            let _ = app.emit(
                "auto-theme-changed",
                AutoChangeEvent {
                    root_path: root,
                    config,
                },
            );
        }
    }
}

pub fn spawn_monitor(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("alacritty-auto-theme".into())
        .spawn(move || {
            #[cfg(target_os = "linux")]
            let mut portal: Option<system::PortalWatch> = None;
            let mut ticks = 0_u32;
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let enabled = app
                    .state::<AutoThemeState>()
                    .lock()
                    .ok()
                    .is_some_and(|inner| {
                        inner.error.is_none() && !inner.registry.policies.is_empty()
                    });
                if !enabled {
                    #[cfg(target_os = "linux")]
                    {
                        portal = None;
                    }
                    ticks = 0;
                    continue;
                }
                ticks = ticks.wrapping_add(1);
                #[cfg(target_os = "linux")]
                {
                    if portal.is_none() && (ticks == 1 || ticks.is_multiple_of(25)) {
                        portal = system::PortalWatch::new();
                    }
                    if portal.as_ref().is_some_and(|watch| watch.take_change()) {
                        monitor_tick(&app);
                        continue;
                    }
                }
                if ticks.is_multiple_of(4) {
                    monitor_tick(&app)
                }
            }
        });
}

/// Generic theme/import edits must not bypass the reviewed color-slot policy.
/// Called under the shared native graph writer lock.
pub fn guard_manual_theme(app: &AppHandle, graph: &ConfigGraph) -> Result<()> {
    let Some(automatic) = app.try_state::<AutoThemeState>() else {
        return Ok(());
    };
    let inner = automatic.lock()?;
    let suspicious = inner.error.is_some()
        && graph.active_theme_path.as_ref().is_some_and(|path| {
            path.components()
                .any(|p| p.as_os_str() == ".alacritty-config-ui-auto")
        });
    ensure!(
        !inner.registry.policies.contains_key(&graph.root_path) && !suspicious,
        "automatic theme owns these color imports; edit the selected slot or disable automatic themes first"
    );
    Ok(())
}
pub fn guard_editor_update(
    app: &AppHandle,
    graph: &ConfigGraph,
    next: &crate::config_types::EditorConfig,
) -> Result<()> {
    if graph.merged.colors != next.colors || graph.merged.general.import != next.general.import {
        guard_manual_theme(app, graph)?;
    }
    Ok(())
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use crate::preview_source::{
        AutoSlot, ExtraSource, PreviewSource, SourceRequest, capture_graph,
    };
    use tempfile::TempDir;

    #[test]
    fn managed_preview_reads_real_slot_and_registry_without_notifications() {
        let temp = TempDir::new().unwrap();
        let base = fs::canonicalize(temp.path()).unwrap();
        let root = base.join("root.toml");
        fs::write(&root, "[font]\nsize=14.0\n").unwrap();
        fs::create_dir(base.join("themes")).unwrap();
        let light = base.join("themes/light.toml");
        let dark = base.join("themes/dark.toml");
        fs::write(&light, "[colors.primary]\nbackground='#EEEEEE'\n").unwrap();
        fs::write(&dark, "[colors.primary]\nbackground='#222222'\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let catalog = ThemeCatalog::load(&base, None).unwrap();
        let draft = Draft {
            light: Some(model::SlotDraft {
                source_path: Some(light.clone()),
                colors: None,
            }),
            dark: Some(model::SlotDraft {
                source_path: Some(dark.clone()),
                colors: None,
            }),
            disable: None,
            restore_backup: None,
            root_metadata_reload: false,
        };
        let plan = plan_enable(
            &graph,
            "work".into(),
            &draft,
            Mode::Light,
            &catalog,
            "fixture".into(),
        )
        .unwrap();
        graph
            .commit_managed_files_with_aux(&plan.expected, plan.writes, plan.aux)
            .unwrap();
        let mut policy = plan.policy.unwrap();
        policy.update_expected(&graph);
        let data = base.join("appdata");
        fs::create_dir(&data).unwrap();
        let registry = Registry {
            schema_version: 1,
            policies: BTreeMap::from([(root.clone(), policy.clone())]),
        };
        let registry_path = data.join("auto-theme-policies.json");
        fs::write(&registry_path, serde_json::to_string(&registry).unwrap()).unwrap();
        let automatic = AutoThemeState::new(data.clone());
        let tracked = [
            root,
            light,
            dark,
            policy.light_path(),
            policy.dark_path(),
            policy.active_path(),
            registry_path.clone(),
        ];
        let file_stamp = |path: &Path| {
            (
                fs::read(path).unwrap(),
                fs::metadata(path).unwrap().modified().unwrap(),
                root_identity(path).unwrap(),
            )
        };
        let before = tracked.iter().map(|p| file_stamp(p)).collect::<Vec<_>>();
        let mut edited = graph.merged.clone();
        edited.font.size = 20.;
        graph.update(edited).unwrap();
        let request = SourceRequest {
            source: PreviewSource::AutoSlot {
                slot: AutoSlot::Dark,
                draft_colors: None,
            },
            revision: Some(graph.revision()),
            profile_id: Some("work".into()),
            editor_generation: 5,
        };
        let snapshot = automatic
            .preview_slot(&graph, "work", AutoSlot::Dark, false)
            .unwrap();
        let frozen =
            capture_graph(&graph, &request, Some("work"), ExtraSource::Auto(snapshot)).unwrap();
        assert_eq!(frozen.stamp.disk_slot, Some(AutoSlot::Light));
        assert_eq!(frozen.stamp.auto_slot, Some(AutoSlot::Dark));
        assert_eq!(frozen.visual.font.size, 20.);
        assert_eq!(frozen.visual.colors.primary.background.to_hex(), "#222222");
        assert!(graph.dirty);
        assert_eq!(
            tracked.iter().map(|p| file_stamp(p)).collect::<Vec<_>>(),
            before
        );
        assert!(!data.join("auto-theme.lock").exists());
        assert!(
            automatic
                .preview_slot(&graph, "other-profile", AutoSlot::Dark, false)
                .is_err()
        );
        // Nonactive slot replacement must invalidate this exact source even
        // when the disk-active file and root still match the graph.
        fs::write(
            policy.dark_path(),
            "[colors.primary]\nbackground='#666666'\n",
        )
        .unwrap();
        assert!(
            automatic
                .preview_slot(&graph, "work", AutoSlot::Dark, false)
                .is_err()
        );
        fs::write(&registry_path, "{malformed").unwrap();
        assert!(
            automatic
                .preview_slot(&graph, "work", AutoSlot::Dark, false)
                .is_err()
        );
        assert!(!data.join("auto-theme.lock").exists());
    }

    #[test]
    fn proposed_preview_never_creates_registry_directory_or_lock() {
        let temp = TempDir::new().unwrap();
        let base = fs::canonicalize(temp.path()).unwrap();
        let root = base.join("root.toml");
        fs::write(&root, "[font]\nsize=14.0\n").unwrap();
        let graph = ConfigGraph::load(&root).unwrap();
        let data = base.join("not-created");
        let automatic = AutoThemeState::new(data.clone());
        assert!(
            automatic
                .preview_slot(&graph, "work", AutoSlot::Light, false)
                .is_err()
        );
        assert!(
            automatic
                .preview_slot(&graph, "system-default", AutoSlot::Light, true)
                .is_err()
        );
        let proposed = automatic
            .preview_slot(&graph, "work", AutoSlot::Light, true)
            .unwrap();
        assert!(proposed.colors.is_none() && proposed.disk_slot.is_none());
        assert!(!data.exists());
        assert!(graph.is_complete() && !graph.dirty);
    }
}
