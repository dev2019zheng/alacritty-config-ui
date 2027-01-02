//! Font Doctor native command boundary. Static font evidence never implies
//! that a live Alacritty process rendered a glyph. Reports are scoped to a
//! graph revision, and adoption/undo are explicit in-memory graph operations.
mod engine;

use crate::{
    auto_theme::AutoThemeState,
    commands::{config::verify_active_binding, preview_source::capture_source},
    config_graph::{ConfigGraph, GraphRevision},
    dto::ConfigStateDto,
    preview_source::{FontRole, FrozenSource, SourceKind, SourceRequest, SourceStamp},
    state::AppState,
};
use engine::{FaceIdentity, FaceReport, Inspection};
use serde::Serialize;
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, State};
use uuid::Uuid;

const MAX_REPORTS: usize = 4;
const REPORT_TTL: Duration = Duration::from_secs(180);
const UNDO_TTL: Duration = Duration::from_secs(180);

#[derive(Clone)]
struct Candidate {
    role: FontRole,
    identity: FaceIdentity,
}
#[derive(Clone)]
struct ReportToken {
    id: String,
    stamp: SourceStamp,
    fingerprint: String,
    candidates: Vec<Candidate>,
    expires: Instant,
}
struct Undo {
    id: String,
    post: GraphRevision,
    profile: Option<String>,
    before: ConfigGraph,
    expires: Instant,
}
#[derive(Default)]
struct Registry {
    active: Option<(String, Arc<AtomicBool>)>,
    pending_cancel: VecDeque<String>,
    reports: VecDeque<ReportToken>,
    undo: Option<Undo>,
}
#[derive(Clone, Default)]
pub struct FontDoctorState {
    inner: Arc<Mutex<Registry>>,
}
struct ActiveJob {
    id: String,
    flag: Arc<AtomicBool>,
    inner: Arc<Mutex<Registry>>,
}
impl Drop for ActiveJob {
    fn drop(&mut self) {
        if let Ok(mut registry) = self.inner.lock()
            && registry
                .active
                .as_ref()
                .is_some_and(|(id, flag)| id == &self.id && Arc::ptr_eq(flag, &self.flag))
        {
            registry.active = None;
        }
    }
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
fn safe_error(_: impl std::fmt::Display) -> String {
    "Font diagnosis could not be completed safely. Refresh the configuration and system fonts."
        .into()
}
fn check_source(
    app: &AppHandle,
    state: &AppState,
    automatic: &AutoThemeState,
    request: &SourceRequest,
) -> Result<FrozenSource, String> {
    capture_source(app, state, automatic, request).map_err(safe_error)
}
impl Registry {
    fn expire(&mut self) {
        let now = Instant::now();
        self.reports.retain(|r| r.expires > now);
        if self.undo.as_ref().is_some_and(|undo| undo.expires <= now) {
            self.undo = None;
        }
    }
}
impl FontDoctorState {
    fn begin(&self, id: String) -> Result<ActiveJob, String> {
        if !valid_id(&id) {
            return Err("Invalid font job identifier".into());
        }
        let mut registry = self.inner.lock().map_err(safe_error)?;
        registry.expire();
        if registry.active.is_some() {
            return Err("Font diagnosis busy; retry".into());
        }
        let cancelled = registry
            .pending_cancel
            .iter()
            .position(|v| v == &id)
            .and_then(|i| registry.pending_cancel.remove(i))
            .is_some();
        let flag = Arc::new(AtomicBool::new(cancelled));
        registry.active = Some((id.clone(), flag.clone()));
        Ok(ActiveJob {
            id,
            flag,
            inner: self.inner.clone(),
        })
    }
    fn report(&self, id: &str) -> Result<ReportToken, String> {
        let mut registry = self.inner.lock().map_err(safe_error)?;
        registry.expire();
        registry
            .reports
            .iter()
            .find(|r| r.id == id)
            .cloned()
            .ok_or("Font report expired; check again".into())
    }
}
/// Await a native blocking operation with a separate bounded watchdog. OS font
/// calls can block despite cooperative loop checks; returning a diagnostic
/// releases the UI, not the sole worker guard. An unresponsive native call
/// remains exclusive until it actually returns, avoiding thread accumulation.
async fn run_worker<T: Send + 'static>(
    job: ActiveJob,
    timeout: Duration,
    work: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    let watch_sender = sender.clone();
    let watch_flag = job.flag.clone();
    let done = Arc::new(AtomicBool::new(false));
    let watch_done = done.clone();
    std::thread::Builder::new()
        .name("font-doctor-watchdog".into())
        .spawn(move || {
            let start = Instant::now();
            loop {
                if watch_done.load(Ordering::Acquire) {
                    return;
                }
                let failure = if watch_flag.load(Ordering::Relaxed) {
                    Some("Font diagnosis cancelled")
                } else if start.elapsed() >= timeout {
                    watch_flag.store(true, Ordering::Relaxed);
                    Some("Font diagnosis timed out; native font query is still finishing")
                } else {
                    None
                };
                if let Some(message) = failure {
                    let _ = watch_sender.blocking_send(Err(message.into()));
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        })
        .map_err(|_| "Cannot start font diagnosis watchdog")?;
    let _worker = tauri::async_runtime::spawn_blocking(move || {
        let result = catch_unwind(AssertUnwindSafe(|| work(&job.flag)))
            .unwrap_or_else(|_| Err("System font discovery failed".into()));
        let result = if job.flag.load(Ordering::Relaxed) {
            Err("Font diagnosis cancelled".into())
        } else {
            result
        };
        done.store(true, Ordering::Release);
        // Release the sole active worker before the completion result so an
        // immediate validation can acquire the slot after a normal successful
        // scan. Timeout/cancel never executes this release path prematurely.
        drop(job);
        let _ = sender.blocking_send(result);
    });
    receiver
        .recv()
        .await
        .ok_or("System font discovery failed")?
}

async fn inspect(
    doctor: &FontDoctorState,
    source: &FrozenSource,
    scalar: Option<u32>,
    job_id: String,
) -> Result<Inspection, String> {
    engine::custom_scalar(scalar)?;
    let job = doctor.begin(job_id)?;
    let requests = source.font_requests.clone();
    let builtin = source.visual.font.builtin_box_drawing;
    run_worker(job, Duration::from_secs(21), move |cancel| {
        engine::inspect(&requests, scalar, builtin, cancel)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontDoctorReport {
    report_id: String,
    source_stamp: SourceStamp,
    checked_at_epoch_ms: u64,
    sample_version: &'static str,
    /// This static file check does not execute Alacritty; installed version
    /// remains unknown. Tagged built-in coverage is independent of live proof.
    version: Option<String>,
    builtin_box_drawing: bool,
    builtin_evidence: &'static str,
    inventory_evidence: &'static str,
    faces: Vec<FaceReport>,
    scalar: Option<u32>,
}

#[tauri::command]
pub fn font_doctor_cancel(job_id: String, doctor: State<'_, FontDoctorState>) {
    if !valid_id(&job_id) {
        return;
    }
    if let Ok(mut registry) = doctor.inner.lock() {
        if let Some((id, flag)) = registry.active.as_ref()
            && id == &job_id
        {
            flag.store(true, Ordering::Relaxed);
        } else if !registry.pending_cancel.contains(&job_id) {
            if registry.pending_cancel.len() >= 16 {
                registry.pending_cancel.pop_front();
            }
            registry.pending_cancel.push_back(job_id);
        }
    }
}

#[tauri::command]
pub async fn font_doctor_check(
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
    doctor: State<'_, FontDoctorState>,
    request: SourceRequest,
    scalar: Option<u32>,
    job_id: String,
) -> Result<FontDoctorReport, String> {
    engine::custom_scalar(scalar)?;
    let source = check_source(&app, &state, &automatic, &request)?;
    let mut result = inspect(&doctor, &source, scalar, job_id.clone()).await?;
    let current = check_source(&app, &state, &automatic, &request)?;
    if current.stamp != source.stamp {
        return Err("Font report expired; check again".into());
    }
    // Reports from saved/trial/builtin/auto candidate sources remain useful
    // evidence, but adoption may only target a currently verified draft graph.
    if source.stamp.kind != SourceKind::Draft {
        for face in &mut result.faces {
            for candidate in &mut face.candidates {
                candidate.adoptable = false;
            }
            if let Some(candidate) = &mut face.selected {
                candidate.adoptable = false;
            }
        }
    }
    let id = Uuid::new_v4().simple().to_string();
    let candidates = result
        .faces
        .iter()
        .flat_map(|face| {
            face.candidates
                .iter()
                .filter(|identity| identity.adoptable)
                .map(|identity| Candidate {
                    role: face.requested.role,
                    identity: identity.clone(),
                })
        })
        .collect();
    let mut registry = doctor.inner.lock().map_err(safe_error)?;
    registry.expire();
    if let Some(index) = registry
        .pending_cancel
        .iter()
        .position(|value| value == &job_id)
    {
        registry.pending_cancel.remove(index);
        return Err("Font diagnosis cancelled".into());
    }
    while registry.reports.len() >= MAX_REPORTS {
        registry.reports.pop_front();
    }
    registry.reports.push_back(ReportToken {
        id: id.clone(),
        stamp: source.stamp.clone(),
        fingerprint: result.fingerprint,
        candidates,
        expires: Instant::now() + REPORT_TTL,
    });
    Ok(FontDoctorReport {
        report_id: id,
        source_stamp: source.stamp,
        checked_at_epoch_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .min(u64::MAX as u128) as u64,
        sample_version: engine::FORMAT_VERSION,
        version: None,
        builtin_box_drawing: source.visual.font.builtin_box_drawing,
        builtin_evidence: "targetVersionsOnly",
        inventory_evidence: result.inventory_evidence,
        faces: result.faces,
        scalar,
    })
}

#[tauri::command]
pub async fn font_doctor_validate(
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
    doctor: State<'_, FontDoctorState>,
    report_id: String,
    request: SourceRequest,
) -> Result<bool, String> {
    let Ok(token) = doctor.report(&report_id) else {
        return Ok(false);
    };
    let Ok(source) = check_source(&app, &state, &automatic, &request) else {
        return Ok(false);
    };
    if source.stamp != token.stamp {
        return Ok(false);
    }
    let observed = inspect(&doctor, &source, None, Uuid::new_v4().simple().to_string()).await?;
    let Ok(after) = check_source(&app, &state, &automatic, &request) else {
        return Ok(false);
    };
    let valid = doctor.report(&report_id).is_ok()
        && after.stamp == token.stamp
        && observed.fingerprint == token.fingerprint;
    if !valid && let Ok(mut registry) = doctor.inner.lock() {
        registry.reports.retain(|r| r.id != report_id);
    }
    Ok(valid)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontAdoption {
    config: ConfigStateDto,
    undo_id: String,
}
#[tauri::command]
pub async fn font_doctor_adopt(
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
    doctor: State<'_, FontDoctorState>,
    report_id: String,
    candidate_id: String,
    request: SourceRequest,
) -> Result<FontAdoption, String> {
    let token = doctor.report(&report_id)?;
    let candidate = token
        .candidates
        .iter()
        .find(|c| c.identity.id == candidate_id)
        .ok_or("Font candidate unavailable; check again")?
        .clone();
    let source = check_source(&app, &state, &automatic, &request)?;
    if source.stamp != token.stamp || source.stamp.kind != SourceKind::Draft {
        return Err("Font report expired; check again".into());
    }
    let result = inspect(&doctor, &source, None, Uuid::new_v4().simple().to_string()).await?;
    // The exact native handle/collection index and inventory must still agree.
    let available = result
        .faces
        .iter()
        .filter(|face| face.requested.role == candidate.role)
        .flat_map(|face| face.candidates.iter())
        .any(|identity| {
            identity.adoptable
                && identity.id == candidate_id
                && identity.fingerprint == candidate.identity.fingerprint
        });
    if !available || result.fingerprint != token.fingerprint {
        return Err("Installed font changed; check again".into());
    }
    let current = check_source(&app, &state, &automatic, &request)?;
    if current.stamp != token.stamp {
        return Err("Font report expired; check again".into());
    }
    let revision = current.stamp.revision.as_ref().ok_or("No current draft")?;
    let _writer = state.write_guard()?;
    if !state.editor_busy() {
        return Err("Acquire the configuration edit gate before adopting a font".into());
    }
    let profile = state.selected_binding()?.map(|binding| binding.profile_id);
    if profile != token.stamp.profile_id {
        return Err("Font report belongs to another profile".into());
    }
    let mut lock = state.graph.lock().map_err(safe_error)?;
    let graph = lock.as_mut().ok_or("No current draft")?;
    verify_active_binding(&state, graph).map_err(safe_error)?;
    graph.verify_revision(revision).map_err(safe_error)?;
    let mut registry = doctor.inner.lock().map_err(safe_error)?;
    registry.expire();
    if !registry.reports.iter().any(|r| r.id == report_id) {
        return Err("Font report expired; check again".into());
    }
    let mut next = graph.clone();
    let style = candidate
        .identity
        .style
        .as_deref()
        .ok_or("Selected font style is unknown")?;
    next.stage_font_doctor_face(revision,candidate.role,&candidate.identity.family,style).map_err(|_|"Font cannot be changed without changing another face or an unsafe source; use the Font editor".to_owned())?;
    crate::auto_theme::guard_editor_update(&app, graph, &next.merged).map_err(safe_error)?;
    let before = graph.clone();
    let post = next.revision();
    let undo_id = Uuid::new_v4().simple().to_string();
    *graph = next;
    registry.undo = Some(Undo {
        id: undo_id.clone(),
        post,
        profile,
        before,
        expires: Instant::now() + UNDO_TTL,
    });
    registry.reports.clear();
    Ok(FontAdoption {
        config: ConfigStateDto::from_graph(graph),
        undo_id,
    })
}
#[tauri::command]
pub fn font_doctor_undo(
    app: AppHandle,
    state: State<'_, AppState>,
    doctor: State<'_, FontDoctorState>,
    undo_id: String,
    request: SourceRequest,
) -> Result<ConfigStateDto, String> {
    let _writer = state.write_guard()?;
    if !state.editor_busy() || request.source.kind() != SourceKind::Draft {
        return Err("No active font undo draft".into());
    }
    let mut graph_guard = state.graph.lock().map_err(safe_error)?;
    let graph = graph_guard.as_mut().ok_or("No current draft")?;
    verify_active_binding(&state, graph).map_err(safe_error)?;
    let profile = state.selected_binding()?.map(|binding| binding.profile_id);
    let mut registry = doctor.inner.lock().map_err(safe_error)?;
    registry.expire();
    let undo = registry
        .undo
        .as_ref()
        .filter(|undo| {
            undo.id == undo_id
                && undo.profile == profile
                && undo.profile == request.profile_id
                && request.revision.as_ref() == Some(&undo.post)
        })
        .ok_or("Font undo expired or configuration changed")?;
    let mut restored = graph.clone();
    restored
        .undo_font_doctor_face(&undo.post, undo.before.clone())
        .map_err(safe_error)?;
    crate::auto_theme::guard_editor_update(&app, graph, &restored.merged).map_err(safe_error)?;
    *graph = restored;
    registry.undo = None;
    registry.reports.clear();
    Ok(ConfigStateDto::from_graph(graph))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_cancel_worker_limit_and_release_are_bounded() {
        let state = FontDoctorState::default();
        state
            .inner
            .lock()
            .unwrap()
            .pending_cancel
            .push_back("cancelled".into());
        let job = state.begin("cancelled".into()).unwrap();
        assert!(job.flag.load(Ordering::Relaxed));
        assert!(state.begin("other".into()).is_err());
        drop(job);
        let active = state.begin("other".into()).unwrap();
        assert!(!active.flag.load(Ordering::Relaxed));
        assert!(!valid_id("not valid"));
        drop(active);
        assert!(state.inner.lock().unwrap().active.is_none());
    }

    #[test]
    fn watchdog_times_out_without_releasing_blocked_worker() {
        let state = FontDoctorState::default();
        let job = state.begin("slow".into()).unwrap();
        let (started, started_rx) = std::sync::mpsc::channel();
        let (release, release_rx) = std::sync::mpsc::channel();
        let outcome = tauri::async_runtime::block_on(run_worker(
            job,
            Duration::from_millis(100),
            move |_| {
                let _ = started.send(());
                let _ = release_rx.recv_timeout(Duration::from_secs(2));
                Ok(())
            },
        ));
        assert!(outcome.unwrap_err().contains("timed out"));
        started_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(
            state.begin("retry".into()).is_err(),
            "watchdog must retain worker ownership"
        );
        release.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            if let Ok(job) = state.begin("retry".into()) {
                drop(job);
                break;
            }
            assert!(Instant::now() < deadline, "worker did not release");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
