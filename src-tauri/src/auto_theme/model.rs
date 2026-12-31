//! Automatic terminal color snapshots. All mutation plans are validated against
//! the shared native graph/revision before any user configuration is changed.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};
use toml::Value as Toml;
use toml_edit::{DocumentMut, Item, Table, Value};

use crate::{
    config_graph::{
        ConfigGraph, GraphRevision, GraphSnapshot, ImportStatus, content_hash, normalized,
        parse_theme, resolve_import_path, root_identity,
    },
    config_types::Colors,
    theme_catalog::ThemeCatalog,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DisableChoice {
    RestoreOriginal,
    KeepCurrent,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotDraft {
    pub source_path: Option<PathBuf>,
    pub colors: Option<Colors>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub light: Option<SlotDraft>,
    pub dark: Option<SlotDraft>,
    pub disable: Option<DisableChoice>,
    pub restore_backup: Option<PathBuf>,
    #[serde(default)]
    pub root_metadata_reload: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub profile_id: String,
    pub root: PathBuf,
    pub directory: PathBuf,
    pub original_imports: Vec<String>,
    pub original_import_source: Option<String>,
    pub original_general_present: bool,
    pub managed_imports: Vec<String>,
    pub original_removed: BTreeMap<PathBuf, String>,
    pub expected: BTreeMap<PathBuf, Option<String>>,
    #[serde(default)]
    pub expected_identities: BTreeMap<PathBuf, Option<String>>,
    #[serde(default)]
    pub light_source: Option<PathBuf>,
    #[serde(default)]
    pub dark_source: Option<PathBuf>,
    #[serde(default)]
    pub light_identity: Option<String>,
    #[serde(default)]
    pub dark_identity: Option<String>,
    pub light_hash: String,
    pub dark_hash: String,
    pub active_hash: String,
    pub applied_mode: Mode,
    pub paused: bool,
    pub conflict: Option<String>,
    pub live_reload: bool,
    #[serde(default)]
    pub reload_notification_failed: bool,
    #[serde(default)]
    pub root_metadata_reload: bool,
    pub allow_tray: bool,
    pub allow_login_start: bool,
}

impl Policy {
    pub fn light_path(&self) -> PathBuf {
        self.directory.join("light.toml")
    }
    pub fn dark_path(&self) -> PathBuf {
        self.directory.join("dark.toml")
    }
    pub fn active_path(&self) -> PathBuf {
        self.directory.join("active.toml")
    }
    pub fn hash_for(&self, mode: Mode) -> &str {
        match mode {
            Mode::Light => &self.light_hash,
            Mode::Dark => &self.dark_hash,
        }
    }
    pub fn update_expected(&mut self, graph: &ConfigGraph) {
        self.expected = graph.revision().snapshot_hashes;
        let identities = self
            .expected
            .keys()
            .map(|path| Ok((path.clone(), root_identity(path)?.file_identity)))
            .collect::<Result<_>>();
        match identities {
            Ok(value) => self.expected_identities = value,
            Err(_) => self.conflict = Some("configChanged".into()),
        }
        match (
            root_identity(&self.light_path()),
            root_identity(&self.dark_path()),
        ) {
            (Ok(light), Ok(dark)) => {
                self.light_identity = light.file_identity;
                self.dark_identity = dark.file_identity;
            }
            _ => self.conflict = Some("configChanged".into()),
        }
        self.live_reload = graph.merged.general.live_config_reload;
    }
    pub fn validate_location(&self) -> Result<()> {
        ensure!(
            normalized(&self.root)? == self.root,
            "root identity changed"
        );
        let parent = self.root.parent().context("root has no parent")?;
        let base = parent.join(".alacritty-config-ui-auto");
        ensure!(
            self.directory.parent() == Some(base.as_path())
                && normalized(&self.directory)? == self.directory,
            "managed directory changed identity"
        );
        for path in [self.active_path(), self.light_path(), self.dark_path()] {
            ensure!(normalized(&path)? == path, "managed file identity changed");
            let metadata = fs::symlink_metadata(&path)?;
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "managed target is not a regular file"
            );
            crate::config_graph::revision::writable_identity(&path)?;
        }
        Ok(())
    }
    pub fn read_slots(&self) -> Result<(String, String)> {
        self.validate_location()?;
        ensure!(
            self.light_identity.is_some()
                && self.dark_identity.is_some()
                && root_identity(&self.light_path())?.file_identity == self.light_identity
                && root_identity(&self.dark_path())?.file_identity == self.dark_identity,
            "managed snapshot identity changed"
        );
        let light = checked_file(&self.light_path(), &self.light_hash)?;
        let dark = checked_file(&self.dark_path(), &self.dark_hash)?;
        checked_file(&self.active_path(), &self.active_hash)?;
        validate_colors_only(&light, &self.light_path())?;
        validate_colors_only(&dark, &self.dark_path())?;
        Ok((light, dark))
    }
    /// After a process interruption, a user-initiated Resume can recognize an
    /// active file which is exactly one of the two already authorized snapshots.
    pub fn recover_interrupted_active(&mut self) -> Result<()> {
        self.validate_location()?;
        checked_file(&self.light_path(), &self.light_hash)?;
        checked_file(&self.dark_path(), &self.dark_hash)?;
        ensure!(
            fs::metadata(self.active_path())?.len() <= 2 * 1024 * 1024,
            "managed active file exceeds limit"
        );
        let hash = content_hash(&fs::read_to_string(self.active_path())?);
        if hash == self.light_hash {
            self.applied_mode = Mode::Light;
        } else if hash == self.dark_hash {
            self.applied_mode = Mode::Dark;
        } else {
            bail!("active colors do not match either reviewed snapshot");
        }
        self.active_hash = hash;
        self.light_identity = root_identity(&self.light_path())?.file_identity;
        self.dark_identity = root_identity(&self.dark_path())?.file_identity;
        Ok(())
    }
    pub fn verify(&self, graph: &ConfigGraph) -> Result<()> {
        ensure!(
            graph.root_path == self.root && !graph.dirty && graph.is_complete(),
            "managed root not ready"
        );
        ensure!(!graph.read_only, "managed root is read-only");
        ensure!(
            graph.revision().snapshot_hashes == self.expected,
            "configuration changed on disk"
        );
        ensure!(
            self.expected_identities.len() == self.expected.len(),
            "configuration identity must be reviewed"
        );
        for (path, expected) in &self.expected_identities {
            ensure!(
                &root_identity(path)?.file_identity == expected,
                "configuration file identity changed"
            );
        }
        self.verify_current(graph)
    }
    /// Explicit Resume can adopt a freshly loaded, non-color edit only after
    /// the managed imports/slots and old colors all still verify.
    pub fn verify_current(&self, graph: &ConfigGraph) -> Result<()> {
        ensure!(
            graph.root_path == self.root && !graph.dirty && graph.is_complete() && !graph.read_only,
            "managed root not ready"
        );
        graph.verify_revision(&graph.revision())?;
        ensure!(
            graph.current_imports() == self.managed_imports,
            "managed import changed"
        );
        let snapshot = graph.snapshot()?;
        verify_managed_colors(self, &snapshot)?;
        self.read_slots()?;
        for (path, expected) in &self.original_removed {
            checked_file(path, expected)?;
        }
        Ok(())
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: PathBuf,
    pub before: Option<String>,
    pub after: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanDto {
    pub id: String,
    pub kind: &'static str,
    pub changes: Vec<Change>,
    pub system_mode: Option<Mode>,
    pub backup: bool,
    pub root_metadata_reload: bool,
}

pub struct Plan {
    pub dto: PlanDto,
    pub expected: GraphRevision,
    pub writes: BTreeMap<PathBuf, String>,
    pub aux: BTreeMap<PathBuf, Option<String>>,
    pub policy: Option<Policy>,
    pub previous: Option<Policy>,
    pub require_mode: Option<Mode>,
    pub source_hashes: BTreeMap<PathBuf, String>,
}

fn checked_file(path: &Path, expected: &str) -> Result<String> {
    ensure!(normalized(path)? == path, "configuration path changed");
    ensure!(
        fs::metadata(path)?.len() <= 2 * 1024 * 1024,
        "configuration source is too large"
    );
    let raw = fs::read_to_string(path)?;
    ensure!(
        content_hash(&raw) == expected,
        "configuration source changed on disk"
    );
    Ok(raw)
}

fn doc(snapshot: &GraphSnapshot, path: &Path) -> Result<String> {
    snapshot
        .documents
        .iter()
        .find(|d| d.path == path)
        .and_then(|d| d.raw.clone())
        .context("configuration source missing")
}
fn parse(raw: &str) -> Result<Toml> {
    toml::from_str(raw).context("invalid configuration document")
}
fn root_import_info(raw: &str) -> Result<(DocumentMut, Vec<String>, bool, bool)> {
    let value = parse(raw)?;
    let legacy = value.get("import").is_some();
    let general = value.get("general");
    ensure!(
        !(legacy && general.and_then(|g| g.get("import")).is_some()),
        "ambiguous legacy and general imports; inspect Config Doctor"
    );
    let imports: Vec<String> = value
        .get("import")
        .or_else(|| general.and_then(|g| g.get("import")))
        .cloned()
        .map(Toml::try_into)
        .transpose()?
        .unwrap_or_default();
    Ok((raw.parse()?, imports, legacy, general.is_some()))
}
fn import_item(document: &DocumentMut, legacy: bool) -> Option<&Item> {
    if legacy {
        document.get("import")
    } else {
        document.get("general")?.as_table_like()?.get("import")
    }
}
fn put_import(document: &mut DocumentMut, legacy: bool, item: Item) -> Result<()> {
    if legacy {
        document.insert("import", item);
        return Ok(());
    }
    if document.get("general").is_none() {
        document.insert("general", Item::Table(Table::new()));
    }
    let table = document
        .get_mut("general")
        .and_then(Item::as_table_like_mut)
        .context("general is not a table")?;
    table.insert("import", item);
    Ok(())
}
fn remove_import(document: &mut DocumentMut, legacy: bool, had_general: bool) -> Result<()> {
    if legacy {
        document.remove("import");
        return Ok(());
    }
    if let Some(table) = document
        .get_mut("general")
        .and_then(Item::as_table_like_mut)
    {
        table.remove("import");
        if !had_general && table.is_empty() {
            document.remove("general");
        }
    }
    Ok(())
}
fn display_import(document: &DocumentMut, legacy: bool) -> String {
    import_item(document, legacy)
        .map(|item| {
            format!(
                "{} = {}",
                if legacy { "import" } else { "general.import" },
                item
            )
        })
        .unwrap_or_else(|| "(no effective import)".into())
}
fn validate_colors_only(raw: &str, path: &Path) -> Result<Colors> {
    let value = parse(raw)?;
    let table = value.as_table().context("theme must be a table")?;
    ensure!(
        table.len() == 1 && table.get("colors").is_some_and(Toml::is_table),
        "snapshot is not color-only"
    );
    parse_theme(raw, path)?
        .colors
        .context("theme has no colors")
}
fn normalize_aliases(value: &mut Toml) {
    if let Some(colors) = value.get_mut("colors").and_then(Toml::as_table_mut) {
        for (section, from, to) in [
            ("cursor", "foreground", "text"),
            ("cursor", "background", "cursor"),
            ("vi_mode_cursor", "foreground", "text"),
            ("vi_mode_cursor", "background", "cursor"),
            ("selection", "foreground", "text"),
        ] {
            if let Some(section) = colors.get_mut(section).and_then(Toml::as_table_mut)
                && let Some(v) = section.remove(from)
            {
                section.insert(to.into(), v);
            }
        }
    }
}
pub fn colors_of(raw: &str, path: &Path) -> Result<Colors> {
    validate_colors_only(raw, path)
}

fn merge_color_diff(
    working: &mut toml::Table,
    before: &serde_json::Value,
    after: &serde_json::Value,
) -> Result<()> {
    let before = before.as_object().context("invalid palette before")?;
    let after = after.as_object().context("invalid palette after")?;
    for (key, wanted) in after {
        let old = before.get(key).unwrap_or(&serde_json::Value::Null);
        if wanted == old {
            continue;
        }
        if wanted.is_null() {
            if let Some(existing) = working.get(key).and_then(Toml::as_table) {
                let old_table = old
                    .as_object()
                    .context("cannot clear unknown palette values")?;
                ensure!(
                    existing.keys().all(|k| old_table.contains_key(k)),
                    "cannot remove unknown colors"
                );
            }
            working.remove(key);
        } else if wanted.is_object() && old.is_object() {
            let entry = working
                .entry(key.clone())
                .or_insert_with(|| Toml::Table(toml::Table::new()));
            merge_color_diff(
                entry.as_table_mut().context("invalid nested color value")?,
                old,
                wanted,
            )?;
        } else {
            working.insert(key.clone(), Toml::try_from(wanted)?);
        }
    }
    Ok(())
}

fn slot_from_source(
    draft: &SlotDraft,
    old: Option<&str>,
    catalog: &ThemeCatalog,
) -> Result<(String, Option<(PathBuf, String)>)> {
    let (source_raw, source_hash) = if let Some(path) = &draft.source_path {
        let found = catalog
            .entries
            .iter()
            .find(|entry| &entry.path == path)
            .context("selected theme no longer exists in catalog")?;
        ensure!(
            fs::metadata(&found.path)?.len() <= 2 * 1024 * 1024,
            "theme file too large"
        );
        let src = fs::read_to_string(&found.path)?;
        let hash = content_hash(&src);
        let parsed = parse(&src)?;
        let colors = parsed
            .get("colors")
            .filter(|v| v.is_table())
            .cloned()
            .context("selected theme has no colors")?;
        let mut table = toml::Table::new();
        table.insert("colors".into(), colors);
        (
            toml::to_string_pretty(&table)?,
            Some((found.path.clone(), hash)),
        )
    } else {
        (
            old.context("both Light and Dark themes must be selected")?
                .to_owned(),
            None,
        )
    };
    let mut value = parse(&source_raw)?;
    normalize_aliases(&mut value);
    let path = Path::new("snapshot.toml");
    let canonical = toml::to_string_pretty(&value)?;
    let current = validate_colors_only(&canonical, path)?;
    if let Some(colors) = &draft.colors {
        let before = serde_json::to_value(&current)?;
        let after = serde_json::to_value(colors)?;
        let table = value
            .get_mut("colors")
            .and_then(Toml::as_table_mut)
            .context("invalid palette")?;
        merge_color_diff(table, &before, &after)?;
    }
    let result = toml::to_string_pretty(&value)?;
    let merged = validate_colors_only(&result, path)?;
    if let Some(desired) = &draft.colors {
        ensure!(
            &merged == desired,
            "edited colors could not be represented exactly"
        );
    }
    Ok((result, source_hash))
}

// A root's own colors override every import. An imported mixed or nested
// color source cannot be detached without possibly removing non-color data.
fn inspect_enable(
    snapshot: &GraphSnapshot,
    root: &Path,
    imports: &[String],
) -> Result<(BTreeSet<usize>, BTreeMap<PathBuf, String>)> {
    let root_raw = doc(snapshot, root)?;
    ensure!(
        parse(&root_raw)?.get("colors").is_none(),
        "root colors override imports; inspect Config Doctor"
    );
    ensure!(
        snapshot
            .references
            .iter()
            .all(|r| r.status == ImportStatus::Loaded),
        "configuration imports are incomplete; inspect Config Doctor"
    );
    let direct: Vec<PathBuf> = imports
        .iter()
        .map(|p| resolve_import_path(root, p).and_then(|p| normalized(&p)))
        .collect::<Result<_>>()?;
    let mut remove = BTreeSet::new();
    let mut original_removed = BTreeMap::new();
    for source in &snapshot.documents {
        if source.path == root {
            continue;
        }
        let Some(raw) = source.raw.as_deref() else {
            bail!("missing imported file; inspect Config Doctor")
        };
        let value = parse(raw)?;
        if value.get("colors").is_none() {
            continue;
        }
        ensure!(
            value
                .as_table()
                .is_some_and(|t| t.len() == 1 && t["colors"].is_table()),
            "mixed color source cannot be detached safely; inspect Config Doctor"
        );
        let references = snapshot
            .references
            .iter()
            .filter(|r| r.path == source.path)
            .collect::<Vec<_>>();
        ensure!(
            references.len() == 1 && references[0].depth == 1,
            "nested or repeated theme import; inspect Config Doctor"
        );
        let indexes = direct
            .iter()
            .enumerate()
            .filter(|(_, p)| **p == source.path)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        ensure!(
            indexes.len() == 1,
            "ambiguous color import; inspect Config Doctor"
        );
        remove.insert(indexes[0]);
        original_removed.insert(source.path.clone(), content_hash(raw));
    }
    Ok((remove, original_removed))
}
pub fn verify_managed_colors(policy: &Policy, snapshot: &GraphSnapshot) -> Result<()> {
    ensure!(
        snapshot
            .references
            .iter()
            .all(|r| r.status == ImportStatus::Loaded),
        "configuration imports are incomplete"
    );
    let active = policy.active_path();
    let refs = snapshot
        .references
        .iter()
        .filter(|r| r.path == active)
        .collect::<Vec<_>>();
    ensure!(
        refs.len() == 1 && refs[0].depth == 1,
        "managed active import changed ownership"
    );
    for source in &snapshot.documents {
        let Some(raw) = source.raw.as_deref() else {
            bail!("configuration import missing")
        };
        if source.path == active {
            validate_colors_only(raw, &active)?;
            continue;
        }
        ensure!(
            parse(raw)?.get("colors").is_none(),
            "another configuration layer overrides managed colors"
        );
    }
    Ok(())
}

pub fn verify_other_roots(root: &Path, active: &Path, others: &[(String, PathBuf)]) -> Result<()> {
    let identity = root_identity(root)?;
    for (_, path) in others {
        let other_identity = root_identity(path)?;
        if other_identity.same_file(&identity) {
            continue;
        }
        let graph =
            ConfigGraph::load(path).context("another profile cannot be inspected safely")?;
        ensure!(
            graph.is_complete(),
            "another profile has an incomplete graph; inspect Config Doctor"
        );
        let snapshot = graph.snapshot()?;
        for doc in snapshot.documents {
            ensure!(
                !doc.identity.same_file(&identity)
                    && !active
                        .parent()
                        .is_some_and(|managed| doc.path.starts_with(managed)),
                "managed root or color snapshots are shared with another profile"
            );
        }
    }
    Ok(())
}

pub fn plan_enable(
    graph: &ConfigGraph,
    profile_id: String,
    draft: &Draft,
    mode: Mode,
    catalog: &ThemeCatalog,
    id: String,
) -> Result<Plan> {
    ensure!(
        !graph.dirty && !graph.read_only && graph.is_complete(),
        "save a complete writable configuration before enabling automatic themes"
    );
    let snapshot = graph.snapshot()?;
    graph.verify_revision(&snapshot.revision)?;
    let root = &graph.root_path;
    let root_raw = doc(&snapshot, root)?;
    let (mut document, imports, legacy, had_general) = root_import_info(&root_raw)?;
    let (removed, original_removed) = inspect_enable(&snapshot, root, &imports)?;
    let before_import = import_item(&document, legacy).map(ToString::to_string);
    let before_review = display_import(&document, legacy);
    let mut next = import_item(&document, legacy)
        .and_then(Item::as_array)
        .cloned()
        .unwrap_or_default();
    for index in removed.iter().rev() {
        next.remove(*index);
    }
    // A fresh unique directory per enabled lifecycle. Never reuse orphaned
    // snapshots while they might still be imported as ordinary user themes.
    let directory = graph.root_dir().join(".alacritty-config-ui-auto").join(&id);
    ensure!(
        normalized(&directory)? == directory && !directory.exists(),
        "managed destination collision"
    );
    let active = directory.join("active.toml");
    let active_string = active
        .to_str()
        .context("managed path cannot be encoded")?
        .to_owned();
    next.push(active_string);
    put_import(&mut document, legacy, Item::Value(Value::Array(next)))?;
    let after_review = display_import(&document, legacy);
    let root_after = document.to_string();
    let (_, managed_imports, _, _) = root_import_info(&root_after)?;
    let (light, ls) = slot_from_source(
        draft.light.as_ref().context("select a Light theme")?,
        None,
        catalog,
    )?;
    let (dark, ds) = slot_from_source(
        draft.dark.as_ref().context("select a Dark theme")?,
        None,
        catalog,
    )?;
    ensure!(light != dark, "select distinct Light and Dark palettes");
    let active_raw = if mode == Mode::Light { &light } else { &dark };
    let policy = Policy {
        profile_id,
        root: root.clone(),
        directory,
        original_imports: imports.clone(),
        original_import_source: before_import,
        original_general_present: had_general,
        managed_imports: managed_imports.clone(),
        original_removed,
        expected: BTreeMap::new(),
        expected_identities: BTreeMap::new(),
        light_source: ls.as_ref().map(|(path, _)| path.clone()),
        dark_source: ds.as_ref().map(|(path, _)| path.clone()),
        light_identity: None,
        dark_identity: None,
        light_hash: content_hash(&light),
        dark_hash: content_hash(&dark),
        active_hash: content_hash(active_raw),
        applied_mode: mode,
        paused: false,
        conflict: None,
        live_reload: graph.merged.general.live_config_reload,
        reload_notification_failed: false,
        root_metadata_reload: draft.root_metadata_reload,
        allow_tray: false,
        allow_login_start: false,
    };
    let writes = BTreeMap::from([
        (root.clone(), root_after),
        (policy.light_path(), light.clone()),
        (policy.dark_path(), dark.clone()),
        (policy.active_path(), active_raw.clone()),
    ]);
    let changes = vec![
        Change {
            path: root.clone(),
            before: Some(before_review),
            after: after_review,
        },
        Change {
            path: policy.light_path(),
            before: None,
            after: light.clone(),
        },
        Change {
            path: policy.dark_path(),
            before: None,
            after: dark.clone(),
        },
        Change {
            path: policy.active_path(),
            before: None,
            after: active_raw.clone(),
        },
    ];
    Ok(Plan {
        dto: PlanDto {
            id,
            kind: "enable",
            root_metadata_reload: policy.root_metadata_reload,
            changes,
            system_mode: Some(mode),
            backup: true,
        },
        expected: snapshot.revision,
        writes,
        aux: BTreeMap::new(),
        policy: Some(policy),
        previous: None,
        require_mode: Some(mode),
        source_hashes: ls.into_iter().chain(ds).collect(),
    })
}

pub fn plan_edit(
    graph: &ConfigGraph,
    policy: &Policy,
    draft: &Draft,
    system_mode: Option<Mode>,
    catalog: &ThemeCatalog,
    id: String,
) -> Result<Plan> {
    policy.verify(graph)?;
    let (old_light, old_dark) = policy.read_slots()?;
    let (light, ls) = if let Some(slot) = &draft.light {
        slot_from_source(slot, Some(&old_light), catalog)?
    } else {
        (old_light.clone(), None)
    };
    let (dark, ds) = if let Some(slot) = &draft.dark {
        slot_from_source(slot, Some(&old_dark), catalog)?
    } else {
        (old_dark.clone(), None)
    };
    let light_source = ls
        .as_ref()
        .map(|(p, _)| p.clone())
        .or_else(|| policy.light_source.clone());
    let dark_source = ds
        .as_ref()
        .map(|(p, _)| p.clone())
        .or_else(|| policy.dark_source.clone());
    plan_slot_values(
        graph,
        policy,
        system_mode,
        id,
        "edit",
        (old_light, old_dark),
        (light, dark),
        (light_source, dark_source),
        ls.into_iter().chain(ds).collect(),
    )
}

#[allow(clippy::too_many_arguments)]
fn plan_slot_values(
    graph: &ConfigGraph,
    policy: &Policy,
    system_mode: Option<Mode>,
    id: String,
    kind: &'static str,
    old: (String, String),
    values: (String, String),
    sources: (Option<PathBuf>, Option<PathBuf>),
    source_hashes: BTreeMap<PathBuf, String>,
) -> Result<Plan> {
    let (old_light, old_dark) = old;
    let (light, dark) = values;
    let (light_source, dark_source) = sources;
    validate_colors_only(&light, &policy.light_path())?;
    validate_colors_only(&dark, &policy.dark_path())?;
    ensure!(light != dark, "select distinct Light and Dark palettes");
    let old_active = checked_file(&policy.active_path(), &policy.active_hash)?;
    // Slot-only edits never switch selected mode. The current disk slot is
    // updated only if its palette changed. OS catch-up is separate after Save.
    let active = if policy.applied_mode == Mode::Light {
        &light
    } else {
        &dark
    };
    let mut next = policy.clone();
    next.light_source = light_source;
    next.dark_source = dark_source;
    next.light_hash = content_hash(&light);
    next.dark_hash = content_hash(&dark);
    next.active_hash = content_hash(active);
    let mut writes = BTreeMap::new();
    let mut changes = Vec::new();
    for (path, before, after) in [
        (policy.light_path(), &old_light, &light),
        (policy.dark_path(), &old_dark, &dark),
        (policy.active_path(), &old_active, active),
    ] {
        if before != after {
            writes.insert(path.clone(), after.clone());
            changes.push(Change {
                path,
                before: Some(before.clone()),
                after: after.clone(),
            });
        }
    }
    ensure!(!changes.is_empty(), "no color changes to save");
    Ok(Plan {
        dto: PlanDto {
            id,
            kind,
            root_metadata_reload: policy.root_metadata_reload,
            changes,
            system_mode,
            backup: true,
        },
        expected: graph.revision(),
        writes,
        aux: BTreeMap::from([
            (policy.light_path(), Some(old_light)),
            (policy.dark_path(), Some(old_dark)),
        ]),
        policy: Some(next),
        previous: Some(policy.clone()),
        require_mode: None,
        source_hashes,
    })
}

#[derive(Deserialize)]
struct RecoveryManifest {
    root: PathBuf,
    files: Vec<RecoveryFile>,
}
#[derive(Deserialize)]
struct RecoveryFile {
    path: PathBuf,
    previous: Option<String>,
}
fn read_recovery(root: &Path, path: &Path) -> Result<(RecoveryManifest, String)> {
    let directory = root
        .parent()
        .context("root has no directory")?
        .join(".alacritty-config-ui-backups");
    ensure!(
        path.parent() == Some(directory.as_path())
            && normalized(path)? == path
            && path.extension().is_some_and(|e| e == "json"),
        "backup does not belong to this root"
    );
    let metadata = fs::symlink_metadata(path)?;
    ensure!(
        metadata.is_file()
            && !metadata.file_type().is_symlink()
            && metadata.len() <= 2 * 1024 * 1024,
        "unsafe or oversized backup"
    );
    let raw = fs::read_to_string(path)?;
    let backup: RecoveryManifest = serde_json::from_str(&raw).context("invalid backup manifest")?;
    ensure!(backup.root == root, "backup belongs to another root");
    let hash = content_hash(&raw);
    Ok((backup, hash))
}

/// General graph restore must not offer a backup containing previous data
/// for non-imported automatic theme snapshots. Those are restored only via
/// the explicit automatic slot review below.
pub fn is_slot_backup(root: &Path, path: &Path) -> bool {
    read_recovery(root, path).ok().is_some_and(|(backup, _)| {
        backup.files.iter().any(|entry| {
            entry.previous.is_some()
                && entry
                    .path
                    .components()
                    .any(|p| p.as_os_str() == ".alacritty-config-ui-auto")
                && entry
                    .path
                    .file_name()
                    .is_some_and(|n| n == "light.toml" || n == "dark.toml")
        })
    })
}
fn belongs_to_policy(backup: &RecoveryManifest, policy: &Policy) -> bool {
    let light = policy.light_path();
    let dark = policy.dark_path();
    let active = policy.active_path();
    backup
        .files
        .iter()
        .any(|f| f.previous.is_some() && (f.path == light || f.path == dark))
        && backup.files.iter().all(|f| {
            f.previous.is_some() && (f.path == light || f.path == dark || f.path == active)
        })
}
pub fn slot_backups(graph: &ConfigGraph, policy: &Policy) -> Vec<PathBuf> {
    let directory = match graph.root_path.parent() {
        Some(p) => p.join(".alacritty-config-ui-backups"),
        None => return Vec::new(),
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut paths = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect::<Vec<_>>();
    paths.sort_unstable_by(|a, b| b.cmp(a));
    paths
        .into_iter()
        .take(128)
        .filter(|path| {
            read_recovery(&graph.root_path, path)
                .ok()
                .is_some_and(|(backup, _)| belongs_to_policy(&backup, policy))
        })
        .take(12)
        .collect()
}
pub fn plan_restore_slot(
    graph: &ConfigGraph,
    policy: &Policy,
    backup_path: &Path,
    system_mode: Option<Mode>,
    id: String,
) -> Result<Plan> {
    policy.verify(graph)?;
    let (backup, hash) = read_recovery(&graph.root_path, backup_path)?;
    ensure!(
        belongs_to_policy(&backup, policy),
        "backup is not an automatic color snapshot backup for this policy"
    );
    let old = policy.read_slots()?;
    let mut next = old.clone();
    let mut sources = (policy.light_source.clone(), policy.dark_source.clone());
    for entry in backup.files {
        if entry.path == policy.light_path() {
            next.0 = entry.previous.context("backup slot missing")?;
            sources.0 = None;
        } else if entry.path == policy.dark_path() {
            next.1 = entry.previous.context("backup slot missing")?;
            sources.1 = None;
        }
    }
    plan_slot_values(
        graph,
        policy,
        system_mode,
        id,
        "restore-slot",
        old,
        next,
        sources,
        BTreeMap::from([(backup_path.to_owned(), hash)]),
    )
}

pub fn plan_disable(
    graph: &ConfigGraph,
    policy: &Policy,
    choice: DisableChoice,
    system_mode: Option<Mode>,
    id: String,
) -> Result<Plan> {
    let mut changes = Vec::new();
    let mut writes = BTreeMap::new();
    if choice == DisableChoice::RestoreOriginal {
        policy.verify(graph)?;
        let snapshot = graph.snapshot()?;
        let raw = doc(&snapshot, &graph.root_path)?;
        let (mut document, _, legacy, _) = root_import_info(&raw)?;
        let before_review = display_import(&document, legacy);
        if let Some(raw_item) = &policy.original_import_source {
            let restored: DocumentMut = format!("import = {raw_item}\n").parse()?;
            put_import(
                &mut document,
                legacy,
                restored
                    .get("import")
                    .cloned()
                    .context("original import missing")?,
            )?;
        } else {
            remove_import(&mut document, legacy, policy.original_general_present)?;
        }
        let after_review = display_import(&document, legacy);
        let after = document.to_string();
        let (_, restored, _, _) = root_import_info(&after)?;
        ensure!(
            restored == policy.original_imports,
            "original import cannot be restored exactly"
        );
        writes.insert(graph.root_path.clone(), after);
        changes.push(Change {
            path: graph.root_path.clone(),
            before: Some(before_review),
            after: after_review,
        });
    } else {
        changes.push(Change {
            path: policy.active_path(),
            before: None,
            after: "Keep all files unchanged; stop managing this policy.".into(),
        });
    }
    Ok(Plan {
        dto: PlanDto {
            id,
            kind: if choice == DisableChoice::RestoreOriginal {
                "restore"
            } else {
                "keep"
            },
            changes,
            system_mode,
            backup: !writes.is_empty(),
            root_metadata_reload: false,
        },
        expected: graph.revision(),
        writes,
        aux: BTreeMap::new(),
        policy: None,
        previous: Some(policy.clone()),
        require_mode: None,
        source_hashes: if choice == DisableChoice::RestoreOriginal {
            policy.original_removed.clone()
        } else {
            BTreeMap::new()
        },
    })
}

pub fn verify_plan_sources(plan: &Plan) -> Result<()> {
    for (path, hash) in &plan.source_hashes {
        checked_file(path, hash)?;
    }
    Ok(())
}

/// Only notify a configuration path that this transaction has actually
/// replaced. Alacritty 0.17 ignores RenameMode::From/Both, so a filesystem
/// that coalesces atomic replacement solely into rename events may not reload.
/// A metadata event on the final checked path avoids an in-place byte write.
/// The caller holds the shared writer and passes only the just-written root
/// on a reviewed root edit or the app-owned active file after a color change.
/// An opted-in compatibility policy may also request a metadata-only root
/// notification after active changes, without rewriting root contents.
pub fn notify_final_path(graph: &ConfigGraph, path: &Path) -> Result<()> {
    if !graph.merged.general.live_config_reload {
        return Ok(());
    }
    let revision = graph.revision();
    graph.verify_revision(&revision)?;
    ensure!(
        !graph.dirty && graph.file_status(path).1,
        "reload notification target is not writable"
    );
    ensure!(
        path == graph.root_path
            || path.file_name().is_some_and(|n| n == "active.toml")
                && path
                    .components()
                    .any(|p| p.as_os_str() == ".alacritty-config-ui-auto"),
        "reload notification target is not a managed path"
    );
    crate::config_graph::revision::writable_identity(path)?;
    let identity = root_identity(path)?;
    let expected = revision
        .snapshot_hashes
        .get(path)
        .and_then(Option::as_ref)
        .context("reload target is not a loaded source")?;
    let mut file = fs::OpenOptions::new().read(true).write(true).open(path)?;
    let expected_permissions = file.metadata()?.permissions();
    let verify = |file: &mut fs::File| -> Result<()> {
        ensure!(
            file.metadata()?.permissions() == expected_permissions,
            "reload target permissions changed"
        );
        ensure!(
            opened_identity(file)?
                == identity
                    .file_identity
                    .as_deref()
                    .context("reload target identity unavailable")?,
            "reload target changed identity"
        );
        ensure!(
            root_identity(path)? == identity,
            "reload target path changed"
        );
        file.seek(SeekFrom::Start(0))?;
        let mut raw = String::new();
        file.take(2 * 1024 * 1024 + 1).read_to_string(&mut raw)?;
        ensure!(
            raw.len() <= 2 * 1024 * 1024 && content_hash(&raw) == *expected,
            "reload target content changed"
        );
        Ok(())
    };
    verify(&mut file)?;
    file.set_modified(SystemTime::now())?;
    verify(&mut file)?;
    graph.verify_revision(&revision)?;
    Ok(())
}
#[cfg(unix)]
fn opened_identity(file: &fs::File) -> Result<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.nlink() == 1 && !meta.permissions().readonly(),
        "unsafe reload notification file"
    );
    Ok(format!("{}:{}", meta.dev(), meta.ino()))
}
#[cfg(windows)]
fn opened_identity(file: &fs::File) -> Result<String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && !meta.permissions().readonly(),
        "unsafe reload notification file"
    );
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::zeroed();
    // SAFETY: the owned open file keeps its handle valid; success initializes info.
    ensure!(
        unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } != 0,
        "reload target identity unavailable"
    );
    let info = unsafe { info.assume_init() };
    ensure!(info.nNumberOfLinks == 1, "reload target has multiple links");
    Ok(format!(
        "{}:{}:{}",
        info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
    ))
}
#[cfg(not(any(unix, windows)))]
fn opened_identity(_file: &fs::File) -> Result<String> {
    bail!("reload target identity unavailable")
}

pub fn switch(graph: &mut ConfigGraph, policy: &mut Policy, mode: Mode) -> Result<bool> {
    policy.verify(graph)?;
    if policy.applied_mode == mode {
        return Ok(false);
    }
    let (light, dark) = policy.read_slots()?;
    let selected = if mode == Mode::Light { &light } else { &dark };
    let hash = content_hash(selected);
    ensure!(hash == policy.hash_for(mode), "slot changed on disk");
    graph.commit_managed_files_with_aux(
        &graph.revision(),
        BTreeMap::from([(policy.active_path(), selected.clone())]),
        BTreeMap::from([
            (policy.light_path(), Some(light)),
            (policy.dark_path(), Some(dark)),
        ]),
    )?;
    policy.applied_mode = mode;
    policy.active_hash = hash;
    policy.update_expected(graph);
    let active_failed = notify_final_path(graph, &policy.active_path()).is_err();
    // Explicit per-policy authorization is recorded at first enable. It is
    // never inferred merely from the existence of a live reload setting.
    let root_failed =
        policy.root_metadata_reload && notify_final_path(graph, &policy.root).is_err();
    policy.reload_notification_failed = active_failed || root_failed;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme_catalog::{ThemeEntry, ThemeSource};
    use tempfile::TempDir;

    #[test]
    fn compatibility_opt_in_notifies_root_metadata_only_once_per_changed_active() {
        let (_temp, mut graph, catalog, mut draft, root_raw, _) = fixture();
        let root = graph.root_path.clone();
        fs::write(
            &root,
            root_raw.replace("live_config_reload=false", "live_config_reload=true"),
        )
        .unwrap();
        graph = ConfigGraph::load(&root).unwrap();
        draft.root_metadata_reload = true;
        let plan = plan_enable(
            &graph,
            "test".into(),
            &draft,
            Mode::Light,
            &catalog,
            "session-notify".into(),
        )
        .unwrap();
        assert!(plan.dto.root_metadata_reload);
        let mut policy = plan.policy.unwrap();
        graph
            .commit_managed_files_with_aux(&plan.expected, plan.writes, plan.aux)
            .unwrap();
        policy.update_expected(&graph);
        let raw = fs::read_to_string(&root).unwrap();
        let identity = root_identity(&root).unwrap();
        let before = fs::metadata(&root).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(25));
        assert!(switch(&mut graph, &mut policy, Mode::Dark).unwrap());
        assert!(!policy.reload_notification_failed);
        assert_eq!(fs::read_to_string(&root).unwrap(), raw);
        assert_eq!(root_identity(&root).unwrap(), identity);
        let changed = fs::metadata(&root).unwrap().modified().unwrap();
        assert!(changed > before);
        assert!(!switch(&mut graph, &mut policy, Mode::Dark).unwrap());
        assert_eq!(fs::metadata(&root).unwrap().modified().unwrap(), changed);
        policy.root_metadata_reload = false;
        assert!(switch(&mut graph, &mut policy, Mode::Light).unwrap());
        assert_eq!(fs::metadata(&root).unwrap().modified().unwrap(), changed);
    }
    #[test]
    fn final_path_notification_changes_only_writable_checked_target_metadata() {
        let temp = TempDir::new().unwrap();
        let directory = fs::canonicalize(temp.path()).unwrap();
        let root = directory.join("root.toml");
        let active_dir = directory.join(".alacritty-config-ui-auto/session");
        fs::create_dir_all(&active_dir).unwrap();
        let active = active_dir.join("active.toml");
        fs::write(&root,"[general]\nimport=['.alacritty-config-ui-auto/session/active.toml']\nlive_config_reload=true\n").unwrap();
        fs::write(&active, "[colors.primary]\nbackground='#111111'\n").unwrap();
        let graph = ConfigGraph::load(&root).unwrap();
        let before_root = fs::metadata(&root).unwrap().modified().unwrap();
        let before_active = fs::metadata(&active).unwrap().modified().unwrap();
        let identity = root_identity(&active).unwrap();
        let raw = fs::read_to_string(&active).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(25));
        notify_final_path(&graph, &active).unwrap();
        assert_eq!(fs::read_to_string(&active).unwrap(), raw);
        assert_eq!(root_identity(&active).unwrap(), identity);
        assert_eq!(
            fs::metadata(&root).unwrap().modified().unwrap(),
            before_root
        );
        assert!(fs::metadata(&active).unwrap().modified().unwrap() > before_active);
        fs::write(&active, "# external\n").unwrap();
        let external_mtime = fs::metadata(&active).unwrap().modified().unwrap();
        assert!(notify_final_path(&graph, &active).is_err());
        assert_eq!(
            fs::metadata(&active).unwrap().modified().unwrap(),
            external_mtime
        );
        assert_eq!(fs::read_to_string(&active).unwrap(), "# external\n");
    }

    fn fixture() -> (TempDir, ConfigGraph, ThemeCatalog, Draft, String, String) {
        let temp = TempDir::new().unwrap();
        let base = fs::canonicalize(temp.path()).unwrap();
        let root = base.join("root.toml");
        let theme = base.join("old.toml");
        let other = base.join("base.toml");
        let old = "[colors.primary]\nbackground='#111111'\n";
        let root_raw = "# root settings\n[general]\nimport=['old.toml', 'base.toml'] # keep comment\nlive_config_reload=false\n[window]\ntitle='test'\n";
        fs::write(&root, root_raw).unwrap();
        fs::write(&theme, old).unwrap();
        fs::write(&other, "[scrolling]\nhistory=9000\n").unwrap();
        let mut catalog = ThemeCatalog::default();
        for (name, color) in [("light", "#eeeeee"), ("dark", "#222222")] {
            let path = base.join(format!("{name}.toml"));
            let raw = format!("[colors.primary]\nbackground='{color}'\n[font]\nsize=15.0\n");
            fs::write(&path, &raw).unwrap();
            catalog.entries.push(ThemeEntry {
                name: name.into(),
                path: path.clone(),
                source: ThemeSource::LocalTheme,
                fragment: parse_theme(&raw, &path).unwrap(),
                explicit_fields: Vec::new(),
            });
        }
        let draft = Draft {
            light: Some(SlotDraft {
                source_path: Some(catalog.entries[0].path.clone()),
                colors: None,
            }),
            dark: Some(SlotDraft {
                source_path: Some(catalog.entries[1].path.clone()),
                colors: None,
            }),
            disable: None,
            restore_backup: None,
            root_metadata_reload: false,
        };
        let graph = ConfigGraph::load(&root).unwrap();
        (temp, graph, catalog, draft, root_raw.into(), old.into())
    }

    #[test]
    fn enable_switch_and_disable_roundtrip_preserve_sources() {
        let (_temp, mut graph, catalog, draft, root_raw, old) = fixture();
        let root = graph.root_path.clone();
        let parent = root.parent().unwrap();
        let plan = plan_enable(
            &graph,
            "test".into(),
            &draft,
            Mode::Light,
            &catalog,
            "session-1".into(),
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&root).unwrap(), root_raw);
        let mut policy = plan.policy.unwrap();
        graph
            .commit_managed_files_with_aux(&plan.expected, plan.writes, plan.aux)
            .unwrap();
        policy.update_expected(&graph);
        assert_eq!(graph.merged.colors.primary.background.to_hex(), "#EEEEEE");
        assert_eq!(
            graph.merged.font.size,
            crate::config_types::EditorConfig::default().font.size
        );
        for i in 0..10 {
            let mode = if i % 2 == 0 { Mode::Dark } else { Mode::Light };
            assert!(switch(&mut graph, &mut policy, mode).unwrap());
            assert!(!switch(&mut graph, &mut policy, mode).unwrap());
        }
        assert_eq!(fs::read_to_string(parent.join("old.toml")).unwrap(), old);
        assert_eq!(
            fs::read_to_string(parent.join("base.toml")).unwrap(),
            "[scrolling]\nhistory=9000\n"
        );
        let root_enabled = fs::read_to_string(&root).unwrap();
        assert!(root_enabled.contains("# keep comment"));
        let plan = plan_disable(
            &graph,
            &policy,
            DisableChoice::RestoreOriginal,
            Some(Mode::Dark),
            "disable".into(),
        )
        .unwrap();
        graph
            .commit_managed_files_with_aux(&plan.expected, plan.writes, plan.aux)
            .unwrap();
        assert_eq!(graph.current_imports(), ["old.toml", "base.toml"]);
        assert_eq!(graph.merged.colors.primary.background.to_hex(), "#111111");
        assert_eq!(graph.merged.window.title, "test");
    }
    #[test]
    fn unsafe_root_colors_or_mixed_import_rejected_without_writes() {
        let (_temp, graph, catalog, draft, root_raw, _old) = fixture();
        let root = graph.root_path.clone();
        let raw = format!("{root_raw}\n[colors.primary]\nbackground='#333333'\n");
        fs::write(&root, &raw).unwrap();
        let graph = ConfigGraph::load(root.clone()).unwrap();
        assert!(
            plan_enable(
                &graph,
                "test".into(),
                &draft,
                Mode::Light,
                &catalog,
                "s".into()
            )
            .is_err()
        );
        assert_eq!(fs::read_to_string(root).unwrap(), raw);
        let parent = graph.root_dir();
        assert!(!parent.join(".alacritty-config-ui-auto").exists());
    }
    #[test]
    fn external_edit_and_nonactive_slot_save() {
        let (_temp, mut graph, catalog, draft, _, _) = fixture();
        let plan = plan_enable(
            &graph,
            "test".into(),
            &draft,
            Mode::Light,
            &catalog,
            "session-1".into(),
        )
        .unwrap();
        let mut policy = plan.policy.unwrap();
        graph
            .commit_managed_files_with_aux(&plan.expected, plan.writes, plan.aux)
            .unwrap();
        policy.update_expected(&graph);
        let active = fs::read_to_string(policy.active_path()).unwrap();
        let (light, dark) = policy.read_slots().unwrap();
        let mut edited = colors_of(&dark, &policy.dark_path()).unwrap();
        edited.primary.background = "#323232".parse().unwrap();
        let draft = Draft {
            light: None,
            dark: Some(SlotDraft {
                source_path: None,
                colors: Some(edited),
            }),
            disable: None,
            restore_backup: None,
            root_metadata_reload: false,
        };
        let plan = plan_edit(
            &graph,
            &policy,
            &draft,
            Some(Mode::Light),
            &catalog,
            "edit".into(),
        )
        .unwrap();
        assert_eq!(plan.writes.len(), 1);
        assert!(plan.writes.contains_key(&policy.dark_path()));
        let mut policy = plan.policy.unwrap();
        graph
            .commit_managed_files_with_aux(&plan.expected, plan.writes, plan.aux)
            .unwrap();
        policy.update_expected(&graph);
        assert_eq!(fs::read_to_string(policy.active_path()).unwrap(), active);
        assert_eq!(fs::read_to_string(policy.light_path()).unwrap(), light);
        let backups = slot_backups(&graph, &policy);
        assert_eq!(backups.len(), 1);
        assert!(is_slot_backup(&graph.root_path, &backups[0]));
        let restore = plan_restore_slot(
            &graph,
            &policy,
            &backups[0],
            Some(Mode::Light),
            "restore-slot".into(),
        )
        .unwrap();
        assert_eq!(restore.writes.len(), 1);
        let mut policy = restore.policy.unwrap();
        graph
            .commit_managed_files_with_aux(&restore.expected, restore.writes, restore.aux)
            .unwrap();
        policy.update_expected(&graph);
        assert_eq!(fs::read_to_string(policy.dark_path()).unwrap(), dark);
        assert_eq!(fs::read_to_string(policy.active_path()).unwrap(), active);
        fs::write(policy.active_path(), "# external\n").unwrap();
        assert!(switch(&mut graph, &mut policy, Mode::Dark).is_err());
        assert_eq!(
            fs::read_to_string(policy.active_path()).unwrap(),
            "# external\n"
        );
    }
}
