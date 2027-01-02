//! Native Preview Lab. The manager owns only its own two bounded preview
//! sessions, independent of the editor graph and existing Alacritty runtime.
mod config;
mod process;
mod resources;
#[path = "../../preview-helper/scalar.rs"]
mod scalar;

use anyhow::{Context, Result, ensure};
use config::{Projection, Scenario, Scene, Side};
use process::{LivePreview, Runtime};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{
    auto_theme::AutoThemeState,
    commands::preview_source::capture_source,
    preview_source::{SourceKind, SourceRequest, SourceStamp},
    state::AppState,
};

const MAX_SESSIONS: usize = 2;
const PLAN_TTL: Duration = Duration::from_secs(60);
const MAX_HISTORY: usize = 8;

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn cleaned_error(error: anyhow::Error) -> String {
    // No raw logs are included by the process layer; further limit any local
    // OS failure diagnostics, excluding multiline payloads.
    error
        .to_string()
        .lines()
        .next()
        .unwrap_or("Native preview failed.")
        .chars()
        .take(240)
        .collect()
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativePreviewPlan {
    id: String,
    stamp: SourceStamp,
    title: String,
    side: Side,
    executable: String,
    version: String,
    platform: String,
    scene: Scene,
    scalar: Option<u32>,
    scenario: Scenario,
    visual: toml10::Value,
    forced: Vec<String>,
    expires_at: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    Spawned,
    HelperReady,
    Failed,
    Closed,
    Expired,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativePreviewSession {
    id: String,
    stamp: SourceStamp,
    title: String,
    side: Side,
    version: String,
    platform: String,
    phase: Phase,
    helper_ready: bool,
    cleanup_pending: bool,
    window_verified: bool,
    stale: bool,
    user_observed: bool,
    pid: Option<u32>,
    helper_pid: Option<u32>,
    started_at: u64,
    expires_at: u64,
    error: Option<String>,
}
struct Planned {
    dto: NativePreviewPlan,
    request: SourceRequest,
    runtime: Runtime,
    selected: Option<String>,
    projection: Projection,
    expiration: Instant,
}
struct Session {
    dto: NativePreviewSession,
    request: SourceRequest,
    live: Option<LivePreview>,
    cleanup_target: Option<(Phase, Option<String>)>,
    cleanup_attempts: u8,
    retry_at: Instant,
}
impl Session {
    fn end(&mut self, phase: Phase, error: Option<String>) {
        self.dto.phase = phase;
        self.dto.error = error.clone();
        if let Some(live) = self.live.as_mut() {
            match live.stop() {
                Ok(()) => {
                    self.live.take();
                    self.cleanup_target = None;
                    self.dto.cleanup_pending = false;
                }
                Err(e) => {
                    // Keep the ownership handle and capacity reservation if
                    // any cleanup is uncertain. Never forget a live session
                    // merely because its first shutdown attempt failed.
                    self.cleanup_target = Some((phase, error));
                    self.dto.cleanup_pending = true;
                    self.cleanup_attempts = self.cleanup_attempts.saturating_add(1);
                    self.retry_at = Instant::now() + Duration::from_secs(2);
                    self.dto.phase = Phase::Failed;
                    self.dto.error = Some(format!(
                        "Owned preview cleanup incomplete: {}",
                        cleaned_error(e)
                    ));
                }
            }
        }
    }
    fn tick(&mut self) {
        if let Some((phase, error)) = self.cleanup_target.clone() {
            if self.cleanup_attempts < 3 && Instant::now() >= self.retry_at {
                self.end(phase, error);
            }
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if live.expired() {
            self.end(Phase::Expired, None);
            return;
        }
        match live.tick() {
            Ok(true) => {
                let helper = live.helper_pid();
                self.dto.helper_pid = helper;
                if helper.is_some() {
                    self.dto.helper_ready = true;
                    self.dto.phase = Phase::HelperReady;
                }
                // This endpoint reports verified process/helper evidence only.
                // Window mapping/rendered pixels are separate native/manual QA.
            }
            Ok(false) => self.end(Phase::Closed, None),
            Err(e) => self.end(Phase::Failed, Some(cleaned_error(e))),
        }
    }
}
#[derive(Default)]
struct Registry {
    plans: BTreeMap<String, Planned>,
    starting: BTreeSet<String>,
    epoch: u64,
    sessions: BTreeMap<String, Session>,
}
impl Registry {
    fn purge(&mut self) {
        self.plans.retain(|_, p| Instant::now() < p.expiration);
        let mut closed: Vec<_> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.live.is_none())
            .map(|(id, s)| (id.clone(), s.dto.started_at))
            .collect();
        closed.sort_by_key(|(_, time)| *time);
        let remove = closed.len().saturating_sub(MAX_HISTORY);
        for (id, _) in closed.into_iter().take(remove) {
            self.sessions.remove(&id);
        }
    }
    fn used(&self) -> usize {
        self.plans.len()
            + self.starting.len()
            + self.sessions.values().filter(|s| s.live.is_some()).count()
    }
}
pub struct PreviewManager {
    registry: Arc<Mutex<Registry>>,
}
impl Default for PreviewManager {
    fn default() -> Self {
        Self::new()
    }
}
impl PreviewManager {
    pub fn new() -> Self {
        let registry = Arc::new(Mutex::new(Registry::default()));
        let weak = Arc::downgrade(&registry);
        // Background supervision/TTL is independent of whether any page is
        // polling. No graph locks are acquired by this lifecycle thread.
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(150));
                let Some(registry) = weak.upgrade() else {
                    break;
                };
                let Ok(mut reg) = registry.lock() else { break };
                for session in reg.sessions.values_mut() {
                    session.tick();
                }
                reg.purge();
            }
        });
        Self { registry }
    }
    fn lock(&self) -> Result<MutexGuard<'_, Registry>> {
        self.registry
            .lock()
            .map_err(|_| anyhow::anyhow!("Native preview manager unavailable."))
    }
    pub fn close_all_owned(&self) -> std::result::Result<(), String> {
        let mut reg = self.lock().map_err(cleaned_error)?;
        reg.epoch = reg.epoch.wrapping_add(1);
        reg.plans.clear();
        reg.starting.clear();
        let mut incomplete = false;
        for session in reg.sessions.values_mut().filter(|s| s.live.is_some()) {
            session.end(Phase::Closed, None);
            incomplete |= session.live.is_some();
        }
        reg.purge();
        if incomplete {
            Err("An owned preview could not be fully cleaned; no unverified process or path was touched.".into())
        } else {
            Ok(())
        }
    }
}
impl Drop for PreviewManager {
    fn drop(&mut self) {
        let _ = self.close_all_owned();
    }
}

fn label(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Saved => "Saved",
        SourceKind::Draft => "Draft",
        SourceKind::ThemeTrial => "Theme trial",
        SourceKind::AutoSlot => "Auto slot",
        SourceKind::Builtin => "Built-in model",
    }
}
fn capture(
    app: &AppHandle,
    request: &SourceRequest,
) -> Result<crate::preview_source::FrozenSource> {
    capture_source(app,&app.state::<AppState>(),&app.state::<AutoThemeState>(),request)
        .map_err(|_|anyhow::anyhow!("Preview source changed or could not be verified. Reopen, refresh, or diagnose the configuration."))
}

#[allow(clippy::too_many_arguments)]
fn prepare_impl(
    app: &AppHandle,
    request: SourceRequest,
    scene: Scene,
    scalar: Option<u32>,
    scenario: Scenario,
    executable: Option<String>,
    side: Side,
) -> Result<NativePreviewPlan> {
    if let Some(value) = scalar {
        ensure!(
            scalar::allowed_scalar(value).is_some(),
            "Only a single safe Unicode scalar is supported."
        );
    }
    if let Some(path) = &executable {
        ensure!(path.len() <= 4096, "Alacritty executable path is too long.");
    }
    let manager = app.state::<PreviewManager>();
    let epoch = {
        let mut reg = manager.lock()?;
        reg.purge();
        ensure!(
            reg.used() < MAX_SESSIONS,
            "At most two planned/active native previews are allowed; close or cancel a preview first."
        );
        reg.epoch
    };
    let source = capture(app, &request)?;
    let runtime = process::probe(executable.as_deref())?;
    ensure!(
        capture(app, &request)?.stamp == source.stamp,
        "Preview source changed during preparation."
    );
    let id = Uuid::new_v4().simple().to_string();
    let title = format!(
        "Alacritty Preview · {}/{} · {}",
        side.label(),
        label(source.stamp.kind),
        &id[..8]
    );
    let projection = config::project(
        &source.raw_visual,
        &source.visual.window,
        runtime.platform,
        scenario,
        &title,
    )?;
    let dto = NativePreviewPlan {
        id: id.clone(),
        stamp: source.stamp,
        title,
        side,
        executable: runtime
            .path
            .to_str()
            .context("Native executable path is not UTF-8.")?
            .into(),
        version: runtime.version.clone(),
        platform: runtime.platform.label().into(),
        scene,
        scalar,
        scenario,
        visual: projection.visual.clone(),
        forced: projection.forced.clone(),
        expires_at: epoch_ms() + PLAN_TTL.as_millis() as u64,
    };
    let mut reg = manager.lock()?;
    reg.purge();
    ensure!(
        reg.epoch == epoch && reg.used() < MAX_SESSIONS,
        "Native preview capacity changed or preview was closed; prepare a new plan."
    );
    reg.plans.insert(
        id,
        Planned {
            dto: dto.clone(),
            request,
            runtime,
            selected: executable,
            projection,
            expiration: Instant::now() + PLAN_TTL,
        },
    );
    Ok(dto)
}

fn start_impl(
    app: &AppHandle,
    plan_id: String,
    request: SourceRequest,
) -> Result<NativePreviewSession> {
    let manager = app.state::<PreviewManager>();
    let plan = {
        let mut reg = manager.lock()?;
        reg.purge();
        let p = reg
            .plans
            .remove(&plan_id)
            .context("Preview plan expired or was cancelled. Prepare a new plan.")?;
        reg.starting.insert(plan_id.clone());
        p
    };
    let result = (|| -> Result<NativePreviewSession> {
        ensure!(
            Instant::now() < plan.expiration && request == plan.request,
            "Preview request changed. Prepare a new plan."
        );
        ensure!(
            capture(app, &request)?.stamp == plan.dto.stamp,
            "Preview source changed. Prepare a new plan."
        );
        let runtime = process::probe(plan.selected.as_deref())?;
        ensure!(
            runtime == plan.runtime,
            "Selected Alacritty changed. Prepare a new plan."
        );
        // Capture after the binary probe; stale revisions must fail before any
        // scratch creation or launch. Manager lock is independent afterward.
        ensure!(
            capture(app, &request)?.stamp == plan.dto.stamp,
            "Preview source changed. Prepare a new plan."
        );
        let mut reg = manager.lock()?;
        ensure!(
            reg.starting.remove(&plan_id) && Instant::now() < plan.expiration,
            "Preview plan expired or was cancelled."
        );
        let live = LivePreview::start(
            &runtime,
            &plan.projection,
            &plan.dto.title,
            Uuid::new_v4().simple().to_string(),
            plan.dto.scene,
            plan.dto.scalar,
            plan.dto.scenario,
        )?;
        let started_at = epoch_ms();
        let dto = NativePreviewSession {
            id: plan_id.clone(),
            stamp: plan.dto.stamp,
            title: plan.dto.title,
            side: plan.dto.side,
            version: runtime.version,
            platform: runtime.platform.label().into(),
            phase: Phase::Spawned,
            helper_ready: false,
            cleanup_pending: false,
            window_verified: false,
            stale: false,
            user_observed: false,
            pid: Some(live.pid()),
            helper_pid: None,
            started_at,
            expires_at: started_at + process::SESSION_TTL.as_millis() as u64,
            error: None,
        };
        reg.sessions.insert(
            plan_id.clone(),
            Session {
                dto: dto.clone(),
                request,
                live: Some(live),
                cleanup_target: None,
                cleanup_attempts: 0,
                retry_at: Instant::now(),
            },
        );
        Ok(dto)
    })();
    if result.is_err()
        && let Ok(mut reg) = manager.lock()
    {
        reg.starting.remove(&plan_id);
    }
    // Detect an edit racing the very small final spawn interval. The private
    // preview is closed and never reported as an accepted current result.
    if let Ok(dto) = &result {
        let original = {
            manager
                .lock()?
                .sessions
                .get(&plan_id)
                .map(|s| s.request.clone())
        };
        if original.is_some_and(|r| !capture(app, &r).is_ok_and(|source| source.stamp == dto.stamp))
        {
            if let Ok(mut reg) = manager.lock()
                && let Some(s) = reg.sessions.get_mut(&plan_id)
            {
                s.dto.stale = true;
                s.end(Phase::Closed, None);
            }
            anyhow::bail!("Preview source changed during launch; prepare a new plan.");
        }
    }
    result
}

fn status_impl(
    app: &AppHandle,
    request: Option<SourceRequest>,
) -> Result<Vec<NativePreviewSession>> {
    let manager = app.state::<PreviewManager>();
    let snapshots = {
        let reg = manager.lock()?;
        reg.sessions
            .iter()
            .filter(|(_, s)| s.live.is_some() && !s.dto.stale)
            .map(|(id, s)| (id.clone(), s.dto.stamp.clone(), s.request.clone()))
            .collect::<Vec<_>>()
    };
    // Recheck native source (its own kind, graph/slot/theme identity), without
    // holding the manager mutex or confusing Saved/Draft A/B distinctions.
    let mut stale = Vec::new();
    for (id, stamp, old) in snapshots {
        let scope_changed = request.as_ref().is_some_and(|r| {
            r.profile_id != old.profile_id
                || r.revision != old.revision
                || r.editor_generation != old.editor_generation
        });
        if scope_changed || !capture(app, &old).is_ok_and(|source| source.stamp == stamp) {
            stale.push((id, stamp));
        }
    }
    let mut reg = manager.lock()?;
    for (id, old) in stale {
        if let Some(session) = reg.sessions.get_mut(&id)
            && session.dto.stamp == old
        {
            session.dto.stale = true;
        }
    }
    reg.purge();
    let mut items: Vec<_> = reg.sessions.values().map(|s| s.dto.clone()).collect();
    items.sort_by_key(|s| s.started_at);
    Ok(items)
}

fn close_impl(app: &AppHandle, id: String) -> Result<()> {
    let manager = app.state::<PreviewManager>();
    let mut reg = manager.lock()?;
    let session = reg
        .sessions
        .get_mut(&id)
        .context("Unknown native preview session.")?;
    if session.live.is_some() {
        session.end(Phase::Closed, None);
    }
    ensure!(
        session.live.is_none(),
        "Owned preview cleanup incomplete; no unverified path/process was touched."
    );
    Ok(())
}

#[tauri::command]
pub async fn native_preview_prepare(
    app: AppHandle,
    request: SourceRequest,
    scene: Scene,
    scalar: Option<u32>,
    scenario: Scenario,
    executable: Option<String>,
    side: Side,
) -> std::result::Result<NativePreviewPlan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        prepare_impl(&app, request, scene, scalar, scenario, executable, side)
            .map_err(cleaned_error)
    })
    .await
    .map_err(|_| "Native preview preparation failed.".to_owned())?
}
#[tauri::command]
pub async fn native_preview_start(
    app: AppHandle,
    plan_id: String,
    request: SourceRequest,
) -> std::result::Result<NativePreviewSession, String> {
    tauri::async_runtime::spawn_blocking(move || {
        start_impl(&app, plan_id, request).map_err(cleaned_error)
    })
    .await
    .map_err(|_| "Native preview startup failed.".to_owned())?
}
#[tauri::command]
pub fn native_preview_cancel(
    plan_id: String,
    manager: tauri::State<'_, PreviewManager>,
) -> std::result::Result<(), String> {
    let mut reg = manager.lock().map_err(cleaned_error)?;
    reg.plans.remove(&plan_id);
    reg.starting.remove(&plan_id);
    Ok(())
}
#[tauri::command]
pub async fn native_preview_status(
    app: AppHandle,
    request: Option<SourceRequest>,
) -> std::result::Result<Vec<NativePreviewSession>, String> {
    tauri::async_runtime::spawn_blocking(move || status_impl(&app, request).map_err(cleaned_error))
        .await
        .map_err(|_| "Native preview status unavailable.".to_owned())?
}
#[tauri::command]
pub async fn native_preview_close(
    app: AppHandle,
    session_id: String,
) -> std::result::Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        close_impl(&app, session_id).map_err(cleaned_error)
    })
    .await
    .map_err(|_| "Native preview cleanup failed.".to_owned())?
}
#[tauri::command]
pub async fn native_preview_close_all(app: AppHandle) -> std::result::Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<PreviewManager>().close_all_owned())
        .await
        .map_err(|_| "Native preview cleanup failed.".to_owned())?
}
#[tauri::command]
pub fn native_preview_observe(
    session_id: String,
    manager: tauri::State<'_, PreviewManager>,
) -> std::result::Result<(), String> {
    let mut reg = manager.lock().map_err(cleaned_error)?;
    let s = reg
        .sessions
        .get_mut(&session_id)
        .ok_or_else(|| "Unknown native preview session.".to_owned())?;
    if s.live.is_none() || s.dto.cleanup_pending || !s.dto.helper_ready || s.dto.stale {
        return Err(
            "Preview must be current and helper verified before recording observation.".into(),
        );
    }
    s.dto.user_observed = true; // Never upgrades window_verified / pixels.
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn scalar_policy_covers_pinned_unicode_categories_exhaustively() {
        use unicode_general_category::{GeneralCategory, get_general_category};
        for value in 0..=0x10ffff {
            let Some(ch) = char::from_u32(value) else {
                continue;
            };
            if matches!(
                get_general_category(ch),
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::LineSeparator
                    | GeneralCategory::ParagraphSeparator
            ) || (0xfdd0..=0xfdef).contains(&value)
                || value & 0xffff >= 0xfffe
            {
                assert!(
                    super::scalar::allowed_scalar(value).is_none(),
                    "U+{value:X} must be excluded."
                );
            }
        }
    }
}
