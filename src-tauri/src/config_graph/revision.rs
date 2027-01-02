//! Shared snapshot identity and revision contracts. Raw source bytes are native-only.
use super::{ConfigGraph, Documents, collect, disk_read, normalized, save};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RootIdentity {
    pub canonical_path: PathBuf,
    pub file_identity: Option<String>,
}
impl RootIdentity {
    pub fn same_file(&self, other: &Self) -> bool {
        self.canonical_path == other.canonical_path
            || self
                .file_identity
                .as_ref()
                .zip(other.file_identity.as_ref())
                .is_some_and(|(a, b)| a == b)
    }
}

/// Identity of the opened file itself, not merely its current pathname.
#[cfg(unix)]
pub(crate) fn open_file_identity(file: &fs::File) -> Result<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = file.metadata()?;
    ensure!(meta.is_file(), "preview source is not a regular file");
    Ok(format!("{}:{}", meta.dev(), meta.ino()))
}

#[cfg(windows)]
pub(crate) fn open_file_identity(file: &fs::File) -> Result<String> {
    Ok(windows_file_id(file)?.0)
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn open_file_identity(_file: &fs::File) -> Result<String> {
    anyhow::bail!("file identity unavailable")
}

/// Returns the identity and link count of an existing regular file. Unsupported
/// identity queries fail closed: callers must not manage arbitrary aliases.
#[cfg(unix)]
fn file_id(path: &Path) -> Result<(String, u64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path)?;
    ensure!(meta.is_file(), "configuration target is not a regular file");
    Ok((format!("{}:{}", meta.dev(), meta.ino()), meta.nlink()))
}
#[cfg(windows)]
fn file_id(path: &Path) -> Result<(String, u64)> {
    windows_file_id(&super::open_regular_read(path)?)
}
#[cfg(windows)]
fn windows_file_id(file: &fs::File) -> Result<(String, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    ensure!(
        file.metadata()?.is_file(),
        "configuration target is not a regular file"
    );
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::zeroed();
    // SAFETY: file owns and keeps a valid handle alive; the struct is initialized by the API on success.
    ensure!(
        unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } != 0,
        "cannot determine file identity"
    );
    let info = unsafe { info.assume_init() };
    Ok((
        format!(
            "{}:{}:{}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        ),
        u64::from(info.nNumberOfLinks),
    ))
}
#[cfg(not(any(unix, windows)))]
fn file_id(_path: &Path) -> Result<(String, u64)> {
    anyhow::bail!("file identity unavailable")
}

pub fn root_identity(path: &Path) -> Result<RootIdentity> {
    let canonical_path = normalized(path)?;
    let file_identity = match fs::symlink_metadata(path) {
        Ok(_) => Some(file_id(&canonical_path)?.0),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(err.into()),
    };
    Ok(RootIdentity {
        canonical_path,
        file_identity,
    })
}

pub(crate) fn writable_identity(path: &Path) -> Result<()> {
    ensure!(
        normalized(path)? == path,
        "configuration target changed path identity"
    );
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(
                meta.is_file() && !meta.file_type().is_symlink(),
                "configuration target must be a regular non-link file"
            );
            ensure!(
                file_id(path)?.1 == 1,
                "hard-linked configuration cannot be safely managed"
            );
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err.into()),
    }
    Ok(())
}

pub fn content_hash(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);
pub(super) fn next_epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphRevision {
    pub root_identity: RootIdentity,
    pub epoch: String,
    pub draft_revision: String,
    pub snapshot_hashes: BTreeMap<PathBuf, Option<String>>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ImportStatus {
    Loaded,
    Missing,
    Invalid,
    DepthLimit,
    Cycle,
    Unreadable,
    Limit,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphReference {
    pub path: PathBuf,
    pub parent: Option<PathBuf>,
    pub depth: usize,
    pub status: ImportStatus,
}
// No Debug/Serialize for source docs: never emit configuration contents by accident.
#[derive(Clone)]
pub struct SourceDocument {
    pub path: PathBuf,
    pub raw: Option<String>,
    pub writable: bool,
    pub identity: RootIdentity,
}
#[derive(Clone)]
pub struct GraphSnapshot {
    pub revision: GraphRevision,
    pub references: Vec<GraphReference>,
    pub documents: Vec<SourceDocument>,
}

impl ConfigGraph {
    pub fn revision(&self) -> GraphRevision {
        // Hash full visible draft state incl changes not yet materialized into source documents.
        let mut digest = Sha256::new();
        digest.update(self.draft_counter.to_le_bytes());
        digest.update(serde_json::to_vec(&self.merged).expect("serializable editor model"));
        digest.update(serde_json::to_vec(&self.staged).expect("serializable draft paths"));
        GraphRevision {
            root_identity: self.root_identity.clone(),
            epoch: self.epoch.to_string(),
            draft_revision: format!("{:x}", digest.finalize()),
            snapshot_hashes: self
                .originals
                .iter()
                .map(|(path, raw)| (path.clone(), raw.as_deref().map(content_hash)))
                .collect(),
        }
    }
    pub fn verify_revision(&self, expected: &GraphRevision) -> Result<()> {
        ensure!(
            &self.revision() == expected,
            "stale configuration revision; refresh and retry"
        );
        self.verify_aliases()?;
        ensure!(
            root_identity(&self.root_path)? == self.root_identity,
            "root file identity changed; reload before continuing"
        );
        for (path, raw) in &self.originals {
            ensure!(
                root_identity(path)? == self.identities[path],
                "configuration source identity changed; reload before continuing"
            );
            ensure!(
                &disk_read(path)? == raw,
                "configuration source changed on disk; reload before continuing"
            );
        }
        Ok(())
    }
    pub(super) fn verify_aliases(&self) -> Result<()> {
        ensure!(
            normalized(&self.requested_root)? == self.root_path,
            "root path alias changed; reload before continuing"
        );
        for (requested, canonical) in &self.aliases {
            ensure!(
                &normalized(requested)? == canonical,
                "import path alias changed; reload before continuing"
            );
        }
        Ok(())
    }
    pub fn is_complete(&self) -> bool {
        self.references
            .iter()
            .all(|r| r.status == ImportStatus::Loaded)
    }
    /// Freeze the actual import-first merged raw values, before editor defaults
    /// are inserted into absent font styles or other optional fields. Native
    /// callers must apply a narrow visual allowlist; never send this to the UI.
    /// This does not modify the graph or any source file.
    pub(crate) fn preview_raw_effective(
        &self,
        expected: &GraphRevision,
        saved: bool,
    ) -> Result<toml::Value> {
        self.verify_revision(expected)?;
        if saved {
            ensure!(
                self.root_identity.file_identity.is_some()
                    && self
                        .originals
                        .get(&self.root_path)
                        .is_some_and(Option::is_some),
                "saved configuration does not exist"
            );
        }
        let staged = if saved {
            Documents::new()
        } else {
            save::patch_draft(self)?
        };
        let loaded = collect(&self.root_path, &staged, self.originals.clone())?;
        ensure!(
            loaded
                .references
                .iter()
                .all(|r| r.status == ImportStatus::Loaded),
            "preview source has incomplete imports; inspect configuration"
        );
        // Reject newly discovered paths/aliases: the reviewed revision must
        // account for every source, not just the already-visible model.
        for path in &loaded.order {
            ensure!(
                self.originals.contains_key(path) && self.identities.contains_key(path),
                "preview source changed; refresh configuration"
            );
        }
        for (requested, canonical) in &loaded.aliases {
            ensure!(
                self.aliases.get(requested) == Some(canonical),
                "preview import alias changed; refresh configuration"
            );
        }
        self.verify_revision(expected)?;
        Ok(loaded.raw_effective)
    }

    pub fn snapshot(&self) -> Result<GraphSnapshot> {
        let staged = save::patch_draft(self)?;
        let loaded = collect(&self.root_path, &staged, self.originals.clone())?;
        let documents = loaded
            .originals
            .iter()
            .filter(|(path, _)| loaded.references.iter().any(|r| &r.path == *path))
            .map(|(path, raw)| {
                Ok(SourceDocument {
                    path: path.clone(),
                    raw: staged.get(path).unwrap_or(raw).clone(),
                    writable: !self.path_read_only(path),
                    identity: self
                        .identities
                        .get(path)
                        .cloned()
                        .unwrap_or(root_identity(path)?),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(GraphSnapshot {
            revision: self.revision(),
            references: loaded.references,
            documents,
        })
    }
    pub fn stage_raw_file(
        &mut self,
        expected: &GraphRevision,
        path: &Path,
        after: &str,
    ) -> Result<()> {
        self.verify_revision(expected)?;
        ensure!(
            self.order.iter().any(|p| p == path) && !self.path_read_only(path),
            "raw edit target is not a writable loaded source"
        );
        ensure!(self.working(path)?.is_some(), "raw edit target missing");
        let mut next = self.clone();
        next.staged = save::patch_draft(self)?;
        next.staged.insert(path.to_owned(), Some(after.to_owned()));
        next.refresh()?;
        next.merged = next.baseline.clone();
        next.dirty = true;
        next.draft_counter = self.draft_counter.wrapping_add(1);
        *self = next;
        Ok(())
    }
    /// Commit explicit managed-file plan, with all expected bytes checked and graph
    /// semantics validated. New files must lie beneath this root's own directory.
    pub fn commit_managed_files(
        &mut self,
        expected: &GraphRevision,
        changes: BTreeMap<PathBuf, String>,
    ) -> Result<()> {
        self.commit_managed_files_with_aux(expected, changes, BTreeMap::new())
    }
    pub fn commit_managed_files_with_aux(
        &mut self,
        expected: &GraphRevision,
        changes: BTreeMap<PathBuf, String>,
        auxiliary_expected: BTreeMap<PathBuf, Option<String>>,
    ) -> Result<()> {
        ensure!(
            !self.dirty && self.is_complete() && !self.read_only,
            "configuration is dirty, incomplete, or read-only"
        );
        self.verify_revision(expected)?;
        let mut originals = self.originals.clone();
        let mut outputs = Documents::new();
        for (path, raw) in auxiliary_expected {
            ensure!(
                normalized(&path)? == path
                    && path.starts_with(self.root_dir())
                    && !self.path_read_only(&path),
                "auxiliary target outside writable root scope"
            );
            ensure!(
                disk_read(&path)? == raw,
                "auxiliary configuration changed on disk"
            );
            if let Some(existing) = originals.get(&path) {
                ensure!(
                    existing == &raw,
                    "auxiliary configuration expectation differs from graph"
                );
            }
            originals.insert(path, raw);
        }
        for (path, raw) in changes {
            ensure!(
                normalized(&path)? == path
                    && path.starts_with(self.root_dir())
                    && !self.path_read_only(&path),
                "managed target outside writable root scope"
            );
            writable_identity(&path)?;
            if !originals.contains_key(&path) {
                ensure!(
                    disk_read(&path)?.is_none(),
                    "managed target already exists outside graph"
                );
                originals.insert(path.clone(), None);
            }
            outputs.insert(path, Some(raw));
        }
        let candidate = collect(&self.root_path, &outputs, originals.clone())?;
        ensure!(
            candidate
                .references
                .iter()
                .all(|r| r.status == ImportStatus::Loaded),
            "managed changes would create incomplete graph"
        );
        ensure!(
            self.shared_sources
                .iter()
                .all(|p| candidate.order.contains(p)),
            "shared baseline cannot be removed or rebound"
        );
        // Snapshot identities for newly introduced paths before shared transaction.
        let mut basis = self.clone();
        basis.order = candidate.order;
        for path in originals.keys() {
            basis
                .identities
                .entry(path.clone())
                .or_insert(root_identity(path)?);
        }
        save::transaction(&basis, &originals, &outputs)?;
        let mut next = ConfigGraph::load(&self.requested_root)?;
        ensure!(
            next.merged == candidate.merged,
            "configuration changed during transaction; reload before continuing"
        );
        next.protected = self.protected.clone();
        next.protect_shared_files(self.shared_sources.iter().cloned())?;
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn native_depth_five_keeps_last_loaded_layer_and_excludes_sixth() {
        let tmp = TempDir::new().unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        for depth in 0..6 {
            fs::write(
                dir.join(format!("layer{depth}.toml")),
                format!(
                    "[general]\nimport=['layer{}.toml']\n{}",
                    depth + 1,
                    if depth == 5 { "[font]\nsize=18\n" } else { "" }
                ),
            )
            .unwrap();
        }
        fs::write(dir.join("layer6.toml"), "[scrolling]\nhistory=123\n").unwrap();
        let mut graph = ConfigGraph::load(dir.join("layer0.toml")).unwrap();
        assert_eq!(graph.merged.font.size, 18.0);
        assert_eq!(
            graph.merged.scrolling.history,
            crate::config_types::EditorConfig::default()
                .scrolling
                .history
        );
        let snapshot = graph.snapshot().unwrap();
        assert_eq!(snapshot.references.len(), 7);
        assert_eq!(
            snapshot.references.last().unwrap().status,
            ImportStatus::DepthLimit
        );
        assert_eq!(snapshot.documents.len(), 6);
        let mut draft = graph.merged.clone();
        draft.font.size = 19.0;
        graph.update(draft).unwrap();
        assert!(graph.save().is_err());
        assert!(
            fs::read_to_string(dir.join("layer5.toml"))
                .unwrap()
                .contains("size=18")
        );
    }
    #[test]
    fn exact_draft_snapshot_revision_rejects_stale_and_same_bytes_replaced() {
        let tmp = TempDir::new().unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        let root = dir.join("root.toml");
        fs::write(&root, "# kept\n[font]\nsize=13\n").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let old = graph.revision();
        let mut draft = graph.merged.clone();
        draft.font.size = 15.0;
        graph.update(draft).unwrap();
        assert!(graph.verify_revision(&old).is_err());
        let snapshot = graph.snapshot().unwrap();
        let raw = snapshot.documents[0].raw.as_deref().unwrap();
        let value: toml::Value = toml::from_str(raw).unwrap();
        assert_eq!(value["font"]["size"].as_float(), Some(15.0));
        graph
            .stage_raw_file(&snapshot.revision, &root, &format!("{raw}\n# appended\n"))
            .unwrap();
        assert_eq!(graph.merged.font.size, 15.0);
        assert!(fs::read_to_string(&root).unwrap().contains("size=13"));
        let expected = graph.revision();
        // Keep prior inode alive so replacement cannot reuse it.
        fs::rename(&root, dir.join("old.toml")).unwrap();
        fs::write(&root, "# kept\n[font]\nsize=13\n").unwrap();
        assert!(graph.verify_revision(&expected).is_err());
        assert!(graph.save().is_err());
    }
    #[test]
    fn hardlink_identity_is_shared_and_managed_write_is_refused() {
        let tmp = TempDir::new().unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        let root = dir.join("root.toml");
        let alias = dir.join("alias.toml");
        fs::write(&root, "[font]\nsize=13\n").unwrap();
        fs::hard_link(&root, &alias).unwrap();
        assert!(
            root_identity(&root)
                .unwrap()
                .same_file(&root_identity(&alias).unwrap())
        );
        let mut graph = ConfigGraph::load(&root).unwrap();
        assert!(graph.read_only);
        assert!(
            graph
                .commit_managed_files(
                    &graph.revision(),
                    BTreeMap::from([(root.clone(), "[font]\nsize=20\n".into())])
                )
                .is_err()
        );
        assert_eq!(fs::read_to_string(&alias).unwrap(), "[font]\nsize=13\n");
    }
    #[test]
    fn shared_base_remains_read_only_across_reload_and_binding_overrides_fail() {
        let tmp = TempDir::new().unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        let root = dir.join("root.toml");
        let base = dir.join("base.toml");
        fs::write(&root, "[general]\nimport=['base.toml']\n").unwrap();
        let base_raw = "[font]\nsize=13\n[[keyboard.bindings]]\nkey='A'\naction='Copy'\n";
        fs::write(&base, base_raw).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        graph.protect_shared_files([base.clone()]).unwrap();
        graph.reload().unwrap();
        let mut draft = graph.merged.clone();
        draft.font.size = 15.0;
        graph.update(draft).unwrap();
        graph.save().unwrap();
        assert_eq!(fs::read_to_string(&base).unwrap(), base_raw);
        assert_eq!(graph.merged.font.size, 15.0);
        let mut draft = graph.merged.clone();
        draft.general.import.clear();
        assert!(graph.update(draft).is_err());
        let mut draft = graph.merged.clone();
        draft.keyboard.bindings.clear();
        graph.update(draft).unwrap();
        assert!(graph.save().is_err());
        assert_eq!(fs::read_to_string(&base).unwrap(), base_raw);
    }
    #[cfg(unix)]
    #[test]
    fn import_alias_retarget_invalidates_snapshot_without_writing_either_target() {
        use std::os::unix::fs::symlink;
        let tmp = TempDir::new().unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        let root = dir.join("root.toml");
        let alias = dir.join("alias.toml");
        let old = dir.join("old.toml");
        let new = dir.join("new.toml");
        fs::write(&root, "[general]\nimport=['alias.toml']\n").unwrap();
        fs::write(&old, "[font]\nsize=13\n").unwrap();
        fs::write(&new, "[font]\nsize=14\n").unwrap();
        symlink(&old, &alias).unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let mut draft = graph.merged.clone();
        draft.font.size = 15.0;
        graph.update(draft).unwrap();
        fs::remove_file(&alias).unwrap();
        symlink(&new, &alias).unwrap();
        assert!(graph.save().is_err());
        assert_eq!(fs::read_to_string(&old).unwrap(), "[font]\nsize=13\n");
        assert_eq!(fs::read_to_string(&new).unwrap(), "[font]\nsize=14\n");
    }
    #[test]
    fn managed_file_commit_checks_auxiliary_bytes_and_keeps_root_backup_isolated() {
        let tmp = TempDir::new().unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        let root = dir.join("root.toml");
        let other = dir.join("other.toml");
        let aux = dir.join("managed/active.toml");
        let slot = dir.join("managed/slot.toml");
        fs::write(&root, "").unwrap();
        fs::write(&other, "").unwrap();
        let mut graph = ConfigGraph::load(&root).unwrap();
        let changes = BTreeMap::from([
            (
                root.clone(),
                "[general]\nimport=['managed/active.toml']\n".into(),
            ),
            (aux.clone(), "[font]\nsize=16\n".into()),
            (slot.clone(), "[font]\nsize=16\n".into()),
        ]);
        graph
            .commit_managed_files(&graph.revision(), changes)
            .unwrap();
        assert_eq!(graph.merged.font.size, 16.0);
        assert_eq!(graph.backups().len(), 1);
        assert!(ConfigGraph::load(&other).unwrap().backups().is_empty());
        let changes = BTreeMap::from([(slot.clone(), "[font]\nsize=17\n".into())]);
        assert!(
            graph
                .commit_managed_files(&graph.revision(), changes.clone())
                .is_err()
        );
        assert!(
            graph
                .commit_managed_files_with_aux(
                    &graph.revision(),
                    changes.clone(),
                    BTreeMap::from([(slot.clone(), Some("bad".into()))])
                )
                .is_err()
        );
        graph
            .commit_managed_files_with_aux(
                &graph.revision(),
                changes,
                BTreeMap::from([(slot.clone(), Some("[font]\nsize=16\n".into()))]),
            )
            .unwrap();
        assert_eq!(fs::read_to_string(slot).unwrap(), "[font]\nsize=17\n");
        assert_eq!(graph.merged.font.size, 16.0);
    }
}
