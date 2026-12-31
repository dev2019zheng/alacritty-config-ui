use std::{
    fs::{File, OpenOptions},
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::config_graph::ConfigGraph;

#[derive(Clone, Debug, Default)]
pub struct RuntimePaths {
    pub resource_dir: Option<PathBuf>,
}

/// Stable editor selection metadata, separate from the current graph. A Default
/// selection follows native discovery; an ordinary Open has no profile binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileBinding {
    pub profile_id: String,
    pub manifest_path: PathBuf,
    pub root_path: Option<PathBuf>,
}

pub struct AppState {
    pub graph: Mutex<Option<ConfigGraph>>,
    pub runtime_paths: RuntimePaths,
    selected_binding: Mutex<Option<ProfileBinding>>,
    // One conservative coordinator for all configuration mutations, including
    // profile metadata and background theme writes. Acquire BEFORE graph lock.
    writer: Mutex<()>,
    // Retained until application exit, preventing another instance from
    // touching a shared file while a UI draft is still browser-local.
    _instance_lock: Option<File>,
    editor_busy: AtomicBool,
}

pub type WriterGuard<'a> = MutexGuard<'a, ()>;

impl AppState {
    pub fn new(runtime_paths: RuntimePaths) -> Self {
        Self {
            graph: Mutex::default(),
            runtime_paths,
            selected_binding: Mutex::default(),
            writer: Mutex::default(),
            _instance_lock: None,
            editor_busy: AtomicBool::default(),
        }
    }
    pub fn new_with_lock(runtime_paths: RuntimePaths, lock_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&lock_dir)
            .map_err(|_| "configuration writer lock directory unavailable")?;
        let canonical = lock_dir
            .canonicalize()
            .map_err(|_| "configuration writer lock directory unavailable")?;
        let path = canonical.join("configuration-instance.lock");
        if std::fs::symlink_metadata(&path).is_ok() {
            crate::config_graph::revision::writable_identity(&path)
                .map_err(|_| "configuration writer lock path is unsafe")?;
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options
            .open(&path)
            .map_err(|_| "configuration writer lock unavailable")?;
        crate::config_graph::revision::writable_identity(&path)
            .map_err(|_| "configuration writer lock path is unsafe")?;
        file.try_lock().map_err(
            |_| "another Alacritty Config UI instance is running; close it before starting again",
        )?;
        Ok(Self {
            _instance_lock: Some(file),
            ..Self::new(runtime_paths)
        })
    }
    pub fn write_guard(&self) -> Result<WriterGuard<'_>, String> {
        self.writer
            .lock()
            .map_err(|_| "configuration writer unavailable".to_owned())
    }
    /// Call while holding the global writer for a stable selection read.
    pub fn selected_binding(&self) -> Result<Option<ProfileBinding>, String> {
        self.selected_binding
            .lock()
            .map(|binding| binding.clone())
            .map_err(|_| "profile selection unavailable".to_owned())
    }
    /// Graph and binding replacements are coordinated under the same writer.
    /// Do not call until the new selection has been loaded and validated.
    pub fn set_selected_binding(&self, binding: Option<ProfileBinding>) -> Result<(), String> {
        *self
            .selected_binding
            .lock()
            .map_err(|_| "profile selection unavailable".to_owned())? = binding;
        Ok(())
    }
    pub fn editor_busy(&self) -> bool {
        self.editor_busy.load(Ordering::Acquire)
    }
    pub fn set_editor_busy(&self, busy: bool) -> Result<(), String> {
        let _writer = self.write_guard()?;
        self.editor_busy.store(busy, Ordering::Release);
        Ok(())
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new(RuntimePaths::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_selection_binding_can_be_detached_without_affecting_graph() {
        let state = AppState::default();
        let _writer = state.write_guard().unwrap();
        let binding = ProfileBinding {
            profile_id: "system-default".into(),
            manifest_path: "profiles.json".into(),
            root_path: Some("root.toml".into()),
        };
        assert!(state.selected_binding().unwrap().is_none());
        state.set_selected_binding(Some(binding.clone())).unwrap();
        assert_eq!(state.selected_binding().unwrap(), Some(binding));
        state.set_selected_binding(None).unwrap();
        assert!(state.selected_binding().unwrap().is_none());
        assert!(state.graph.lock().unwrap().is_none());
    }
    #[test]
    fn shared_app_data_lock_rejects_second_writer_and_recovers_on_drop() {
        let temp = tempfile::TempDir::new().unwrap();
        let a = AppState::new_with_lock(RuntimePaths::default(), temp.path().to_owned()).unwrap();
        assert!(AppState::new_with_lock(RuntimePaths::default(), temp.path().to_owned()).is_err());
        a.set_editor_busy(true).unwrap();
        assert!(a.editor_busy());
        // Lock is held even when no native mutation is running.
        assert!(AppState::new_with_lock(RuntimePaths::default(), temp.path().to_owned()).is_err());
        drop(a);
        let b = AppState::new_with_lock(RuntimePaths::default(), temp.path().to_owned()).unwrap();
        assert!(b.write_guard().is_ok());
        assert!(!b.editor_busy());
    }
}
