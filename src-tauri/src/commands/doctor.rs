//! Config Doctor commands. Shared graph revisions and write coordination are authoritative.
use crate::{
    config_graph::GraphRevision,
    doctor::{
        self, Draft, Report,
        migration::{self, MigrationPreview},
    },
    dto::ConfigStateDto,
    state::AppState,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use tauri::State;

static JOBS: OnceLock<Mutex<BTreeMap<String, Arc<AtomicBool>>>> = OnceLock::new();
static IDS: AtomicU64 = AtomicU64::new(1);
static PENDING_CANCEL: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static FIX: Mutex<Option<FixPlan>> = Mutex::new(None);
static MIGRATION: Mutex<Option<(u64, MigrationPreview)>> = Mutex::new(None);
fn jobs() -> &'static Mutex<BTreeMap<String, Arc<AtomicBool>>> {
    JOBS.get_or_init(|| Mutex::new(BTreeMap::new()))
}
fn begin(id: &str) -> Result<Arc<AtomicBool>, String> {
    let mut jobs = jobs().lock().map_err(|_| "Doctor job lock unavailable")?;
    if id.len() > 128 || jobs.len() >= 8 || jobs.contains_key(id) {
        return Err("Too many active Doctor jobs".into());
    }
    let mut pending = PENDING_CANCEL
        .lock()
        .map_err(|_| "Doctor job lock unavailable")?;
    let cancelled = pending
        .iter()
        .position(|candidate| candidate == id)
        .and_then(|index| pending.remove(index))
        .is_some();
    let flag = Arc::new(AtomicBool::new(cancelled));
    jobs.insert(id.into(), flag.clone());
    Ok(flag)
}
fn end(id: &str) {
    if let Ok(mut jobs) = jobs().lock() {
        jobs.remove(id);
    }
}
fn err(_: impl std::fmt::Display) -> String {
    "Doctor operation could not be completed safely. Check the configuration and try again.".into()
}
fn migration_err(error: anyhow::Error) -> String {
    // Only emit stable controlled summaries. Never return parser source, CLI stdout/stderr, env or shell arguments.
    let message = error.to_string();
    const SAFE: &[&str] = &[
        "Migration cancelled",
        "Alacritty CLI cancelled, timed out, or exceeded output limit",
        "Cannot start selected Alacritty CLI",
        "Alacritty CLI rejected the isolated source; no files changed",
        "Migration requires a verified Alacritty 0.15.1, 0.16.1 or 0.17.0 executable",
        "Choose a YAML configuration",
        "Select an installed Alacritty executable",
        "Source must be an ordinary non-symlink file",
        "Cannot read bounded source",
        "Import graph exceeds migration limits",
        "Migration graph exceeds size limit",
        "Migration output exceeds size limit",
        "Cyclic import graph cannot be safely migrated",
        "Both legacy and modern setting are present; migration is ambiguous",
        "Legacy and modern setting are both present across imports; migrate precedence manually",
        "Both legacy and general import are present; migration is ambiguous",
        "Import must contain only strings",
        "Import must be an array",
        "Output directory already exists or is inaccessible",
        "Output parent must exist",
        "Output directory is protected",
        "Choose a new output directory",
        "Source changed; prepare another migration",
        "Cannot atomically publish new directory without overwriting existing files",
        "Published copy was externally modified; inspect the new directory",
        "Published graph was externally modified; inspect the new directory",
        "Migrated graph has skipped or unresolved imports",
        "Converted configuration differs from expected semantic source",
    ];
    if SAFE.contains(&message.as_str()) {
        message
    } else {
        err(error)
    }
}
#[tauri::command]
pub fn doctor_cancel(job_id: String) {
    if job_id.len() > 128 {
        return;
    }
    if let Ok(jobs) = jobs().lock() {
        if let Some(flag) = jobs.get(&job_id) {
            flag.store(true, Ordering::Relaxed);
        } else if let Ok(mut pending) = PENDING_CANCEL.lock() {
            if pending.len() >= 16 {
                pending.pop_front();
            }
            pending.push_back(job_id);
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResponse {
    report: Report,
    revision: Option<GraphRevision>,
}
#[tauri::command]
pub async fn doctor_scan(
    state: State<'_, AppState>,
    job_id: String,
    path: Option<String>,
    version: Option<String>,
    platform: String,
) -> Result<ScanResponse, String> {
    let explicit = path.map(PathBuf::from);
    let snapshot = if explicit.is_none() {
        let graph = state.graph.lock().map_err(err)?;
        graph
            .as_ref()
            .map(|g| g.snapshot())
            .transpose()
            .map_err(err)?
    } else {
        None
    };
    let flag = begin(&job_id)?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let (draft, revision, root) = if let Some(s) = snapshot {
            let root = s.revision.root_identity.canonical_path.clone();
            let draft: Draft = s.documents.into_iter().map(|d| (d.path, d.raw)).collect();
            (Some(draft), Some(s.revision), Some(root))
        } else {
            (None, None, explicit)
        };
        let report = doctor::scan(root.as_deref(), draft.as_ref(), version, platform, &flag);
        ScanResponse { report, revision }
    })
    .await
    .map_err(err);
    end(&job_id);
    result
}
/// Validate a completed report against the current graph or independent disk file snapshots.
#[tauri::command]
pub fn doctor_validate_report(
    state: State<'_, AppState>,
    revision: Option<GraphRevision>,
    stamps: Vec<doctor::SourceStamp>,
) -> bool {
    if let Some(revision) = revision {
        state
            .graph
            .lock()
            .ok()
            .and_then(|g| {
                g.as_ref().map(|graph| {
                    graph.verify_revision(&revision).is_ok()
                        && crate::commands::config::verify_active_binding(&state, graph).is_ok()
                })
            })
            .unwrap_or(false)
    } else {
        doctor::stamps_current(&stamps)
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixPreview {
    token: u64,
    file: PathBuf,
    before: String,
    after: String,
}
struct FixPlan {
    token: u64,
    revision: GraphRevision,
    file: PathBuf,
    after: String,
}
#[tauri::command]
pub fn doctor_prepare_fix(
    state: State<'_, AppState>,
    revision: GraphRevision,
    version: Option<String>,
    platform: String,
) -> Result<FixPreview, String> {
    let guard = state.graph.lock().map_err(err)?;
    let graph = guard.as_ref().ok_or("No active configuration")?;
    crate::commands::config::verify_active_binding(&state, graph).map_err(err)?;
    graph
        .verify_revision(&revision)
        .map_err(|_| "Report expired. Recheck the configuration.")?;
    let snap = graph.snapshot().map_err(err)?;
    let root = graph.root_path.clone();
    let raw = snap
        .documents
        .iter()
        .find(|d| d.path == root && d.writable)
        .and_then(|d| d.raw.as_deref())
        .ok_or("Root is not safely writable")?;
    let draft: Draft = snap
        .documents
        .iter()
        .map(|d| (d.path.clone(), d.raw.clone()))
        .collect();
    let report = doctor::scan(
        Some(&root),
        Some(&draft),
        version,
        platform,
        &AtomicBool::new(false),
    );
    if report.status != "complete"
        || !report
            .diagnostics
            .iter()
            .any(|d| d.code == "legacyReload" && d.fixability == "preview")
    {
        return Err("Fix is not unambiguous for this configuration".into());
    }
    let (after, value) = doctor::move_reload(raw).map_err(err)?;
    let token = IDS.fetch_add(1, Ordering::Relaxed);
    *FIX.lock().map_err(err)? = Some(FixPlan {
        token,
        revision,
        file: root.clone(),
        after,
    });
    Ok(FixPreview {
        token,
        file: root,
        before: format!("live_config_reload = {value}"),
        after: format!("[general]\nlive_config_reload = {value}"),
    })
}
#[tauri::command]
pub fn doctor_apply_fix(state: State<'_, AppState>, token: u64) -> Result<ConfigStateDto, String> {
    let _writer = state.write_guard().map_err(err)?;
    let mut graph = state.graph.lock().map_err(err)?;
    let graph = graph.as_mut().ok_or("No active configuration")?;
    crate::commands::config::verify_active_binding(&state, graph).map_err(err)?;
    let mut plan = FIX.lock().map_err(err)?;
    let fix = plan
        .as_ref()
        .filter(|p| p.token == token)
        .ok_or("Fix preview expired")?;
    graph
        .stage_raw_file(&fix.revision, &fix.file, &fix.after)
        .map_err(|_| "Fix expired or a source is no longer writable. Recheck the configuration.")?;
    *plan = None;
    Ok(ConfigStateDto::from_graph(graph))
}
#[tauri::command]
pub fn doctor_discard_fix(token: u64) {
    if let Ok(mut fix) = FIX.lock()
        && fix.as_ref().is_some_and(|p| p.token == token)
    {
        *fix = None;
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationResponse {
    token: u64,
    preview: MigrationPreview,
}
#[tauri::command]
pub async fn doctor_prepare_migration(
    job_id: String,
    path: String,
    executable: String,
) -> Result<MigrationResponse, String> {
    let flag = begin(&job_id)?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let preview = migration::prepare(&PathBuf::from(path), &PathBuf::from(executable), &flag)
            .map_err(migration_err)?;
        if flag.load(Ordering::Relaxed) {
            return Err("Migration cancelled".into());
        }
        let token = IDS.fetch_add(1, Ordering::Relaxed);
        *MIGRATION.lock().map_err(err)? = Some((token, preview.clone()));
        Ok(MigrationResponse { token, preview })
    })
    .await
    .map_err(err);
    end(&job_id);
    result?
}
#[tauri::command]
pub fn doctor_save_migration(
    state: State<'_, AppState>,
    token: u64,
    target: String,
) -> Result<String, String> {
    // Save is serialized with other writers and revalidates source bytes before and after.
    let _writer = state.write_guard().map_err(err)?;
    let mut plan = MIGRATION.lock().map_err(err)?;
    let (_, preview) = plan
        .as_ref()
        .filter(|(id, _)| *id == token)
        .ok_or("Migration preview expired")?;
    let root = migration::save(preview, &PathBuf::from(target)).map_err(migration_err)?;
    *plan = None;
    Ok(root.to_string_lossy().into_owned())
}
#[tauri::command]
pub fn doctor_discard_migration(token: u64) {
    if let Ok(mut plan) = MIGRATION.lock()
        && plan.as_ref().is_some_and(|(id, _)| *id == token)
    {
        *plan = None;
    }
}
