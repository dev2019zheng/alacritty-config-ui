//! Isolated Alacritty CLI migration: CLI never sees a source path or original imports.
use super::{DEPTH_LIMIT, FILE_LIMIT, REFERENCE_LIMIT, TOTAL_LIMIT, read_bounded, resolve_import};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use toml::Value;
use toml_edit::{Array, DocumentMut, Item};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationFile {
    pub source: PathBuf,
    pub destination: String,
    pub before: String,
    pub after: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationPreview {
    pub files: Vec<MigrationFile>,
    pub version: String,
    pub root: String,
    pub warnings: Vec<&'static str>,
}
struct Migrator<'a> {
    exe: &'a Path,
    cancel: &'a AtomicBool,
    stage: tempfile::TempDir,
    files: Vec<MigrationFile>,
    mapped: BTreeMap<PathBuf, usize>,
    stack: BTreeSet<PathBuf>,
    bytes: usize,
    references: usize,
    semantics: Vec<Value>,
    source_graph: Vec<Vec<String>>,
}
fn extension(path: &Path) -> Result<&str> {
    match path.extension().and_then(|e| e.to_str()) {
        Some(s @ ("yml" | "yaml" | "toml")) => Ok(s),
        _ => bail!("Unsupported source extension"),
    }
}
fn cancelled(flag: &AtomicBool) -> Result<()> {
    ensure!(!flag.load(Ordering::Relaxed), "Migration cancelled");
    Ok(())
}
fn cli(exe: &Path, args: &[&str], cwd: &Path, cancel: &AtomicBool) -> Result<String> {
    cancelled(cancel)?;
    let out = tempfile::NamedTempFile::new_in(cwd)?;
    let err = tempfile::NamedTempFile::new_in(cwd)?;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(out.reopen()?)
        .stderr(err.reopen()?);
    // Prevent environment-driven default configuration lookups from escaping staging.
    cmd.env("XDG_CONFIG_HOME", cwd)
        .env("HOME", cwd)
        .env("APPDATA", cwd)
        .env_remove("ALACRITTY_SOCKET");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn().context("Cannot start selected Alacritty CLI")?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if cancel.load(Ordering::Relaxed)
            || Instant::now() >= deadline
            || out.as_file().metadata()?.len() > (4 * FILE_LIMIT) as u64
            || err.as_file().metadata()?.len() > FILE_LIMIT as u64
        {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Alacritty CLI cancelled, timed out, or exceeded output limit");
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                bail!("Cannot wait for Alacritty CLI");
            }
        }
    };
    ensure!(
        status.success(),
        "Alacritty CLI rejected the isolated source; no files changed"
    );
    ensure!(
        out.as_file().metadata()?.len() <= (4 * FILE_LIMIT) as u64,
        "Alacritty CLI output exceeded limit"
    );
    let mut bytes = Vec::new();
    out.reopen()?
        .take((4 * FILE_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 4 * FILE_LIMIT,
        "Alacritty CLI output exceeded limit"
    );
    String::from_utf8(bytes).context("Invalid CLI output encoding")
}
fn import_values(value: &Value) -> Result<Vec<String>> {
    let legacy = value.get("import");
    let modern = value.get("general").and_then(|v| v.get("import"));
    ensure!(
        legacy.is_none() || modern.is_none(),
        "Both legacy and general import are present; migration is ambiguous"
    );
    match legacy.or(modern) {
        None => Ok(vec![]),
        Some(v) => v
            .as_array()
            .context("Import must be an array")?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .context("Import must contain only strings")
            })
            .collect(),
    }
}

pub(super) fn source_value(raw: &str, extension: &str) -> Result<Value> {
    if extension == "toml" {
        return Ok(toml::from_str(raw)?);
    }
    // Mirror the upstream YAML-to-TOML null pruning semantics, not a custom YAML parser.
    // This parser is the same serde_yaml family used in Alacritty 0.15–0.17.
    fn prune(v: &mut serde_yaml::Value) -> bool {
        match v {
            serde_yaml::Value::Null => true,
            serde_yaml::Value::Sequence(items) => {
                items.retain_mut(|v| !prune(v));
                items.is_empty()
            }
            serde_yaml::Value::Mapping(items) => {
                items.retain(|_, v| !prune(v));
                items.is_empty()
            }
            _ => false,
        }
    }
    if raw.trim().is_empty() {
        return Ok(Value::Table(toml::Table::new()));
    }
    let mut yaml: serde_yaml::Value = serde_yaml::from_str(raw.trim_start_matches('\u{feff}'))?;
    if prune(&mut yaml) {
        yaml = serde_yaml::Value::Mapping(serde_yaml::Mapping::new());
    }
    let text = toml::to_string(&yaml)?;
    ensure!(
        text.len() <= FILE_LIMIT,
        "YAML expansion exceeds output quota"
    );
    Ok(toml::from_str(&text)?)
}
const RENAMES: &[(&str, &str, &str)] = &[
    (
        "draw_bold_text_with_bright_colors",
        "colors",
        "draw_bold_text_with_bright_colors",
    ),
    ("key_bindings", "keyboard", "bindings"),
    ("mouse_bindings", "mouse", "bindings"),
    ("live_config_reload", "general", "live_config_reload"),
    ("working_directory", "general", "working_directory"),
    ("ipc_socket", "general", "ipc_socket"),
    ("import", "general", "import"),
    ("shell", "terminal", "shell"),
];
fn normalized_value(mut value: Value) -> Result<Value> {
    let table = value
        .as_table_mut()
        .context("Configuration must be a mapping")?;
    for (old, section, key) in RENAMES {
        if let Some(v) = table.remove(*old) {
            let dest = table
                .entry(*section)
                .or_insert_with(|| Value::Table(toml::Table::new()))
                .as_table_mut()
                .context("Migration target section is not a table")?;
            ensure!(
                !dest.contains_key(*key),
                "Both legacy and modern setting are present; migration is ambiguous"
            );
            dest.insert((*key).into(), v);
        }
    }
    Ok(value)
}
fn without_imports(mut value: Value) -> Value {
    if let Some(t) = value.as_table_mut() {
        t.remove("import");
        if let Some(g) = t.get_mut("general").and_then(Value::as_table_mut) {
            g.remove("import");
            if g.is_empty() {
                t.remove("general");
            }
        }
    }
    value
}
fn check_graph_conflicts(values: &[Value]) -> Result<()> {
    for (old, section, key) in RENAMES {
        if *old == "import" {
            continue;
        }
        let legacy = values.iter().any(|v| v.get(*old).is_some());
        let modern = values
            .iter()
            .any(|v| v.get(*section).and_then(|v| v.get(*key)).is_some());
        ensure!(
            !(legacy && modern),
            "Legacy and modern setting are both present across imports; migrate precedence manually"
        );
    }
    Ok(())
}
fn strip_imports(doc: &mut DocumentMut) -> Result<()> {
    doc.as_table_mut().remove("import");
    if let Some(item) = doc.get_mut("general") {
        item.as_table_like_mut()
            .context("Invalid general table")?
            .remove("import");
    }
    Ok(())
}
fn mapped_imports(doc: &mut DocumentMut, names: &[String]) -> Result<()> {
    strip_imports(doc)?;
    if names.is_empty() {
        return Ok(());
    }
    if !doc.contains_key("general") {
        doc["general"] = toml_edit::table();
    }
    let mut arr = Array::new();
    for n in names {
        arr.push(n.as_str());
    }
    doc["general"]
        .as_table_like_mut()
        .context("Invalid general table")?
        .insert("import", Item::Value(arr.into()));
    Ok(())
}
fn safe_source(path: &Path) -> Result<PathBuf> {
    ensure!(path.is_absolute(), "Source must have an absolute path");
    ensure!(
        fs::symlink_metadata(path)?.is_file(),
        "Source must be an ordinary non-symlink file"
    );
    let canonical = fs::canonicalize(path)?;
    ensure!(
        !canonical.starts_with("/nix/store"),
        "Nix-managed source cannot be migrated without an independent copy"
    );
    Ok(canonical)
}
impl Migrator<'_> {
    fn collect(&mut self, source: &Path, depth: usize) -> Result<String> {
        cancelled(self.cancel)?;
        self.references += 1;
        ensure!(
            self.references <= REFERENCE_LIMIT && depth <= DEPTH_LIMIT,
            "Import graph exceeds migration limits"
        );
        let source = safe_source(source)?;
        ensure!(
            !self.stack.contains(&source),
            "Cyclic import graph cannot be safely migrated"
        );
        if let Some(index) = self.mapped.get(&source) {
            return Ok(self.files[*index].destination.clone());
        }
        let raw = read_bounded(&source).context("Cannot read bounded source")?;
        self.bytes += raw.len();
        ensure!(
            self.bytes <= TOTAL_LIMIT,
            "Migration graph exceeds size limit"
        );
        let value = source_value(&raw, extension(&source)?)?;
        let imports = import_values(&value)?;
        let _ = normalized_value(value.clone())?;
        let index = self.files.len();
        let destination = if index == 0 {
            "alacritty.toml".into()
        } else {
            format!("import-{index:03}.toml")
        };
        self.mapped.insert(source.clone(), index);
        self.stack.insert(source.clone());
        self.files.push(MigrationFile {
            source: source.clone(),
            destination: destination.clone(),
            before: raw,
            after: String::new(),
        });
        self.semantics.push(value);
        self.source_graph.push(vec![]);
        let mut names = Vec::new();
        for entry in imports {
            let child =
                resolve_import(&source, &entry).context("Cannot resolve original import")?;
            names.push(self.collect(&child, depth + 1)?);
        }
        self.source_graph[index] = names;
        self.stack.remove(&source);
        Ok(destination)
    }
    /// Re-expand every reference of the deduplicated manifest to enforce native depth/reference limits.
    fn verify_depth(&self, root: &str) -> Result<()> {
        fn walk(
            m: &Migrator<'_>,
            name: &str,
            depth: usize,
            count: &mut usize,
            stack: &mut BTreeSet<String>,
        ) -> Result<()> {
            *count += 1;
            ensure!(
                *count <= REFERENCE_LIMIT && depth <= DEPTH_LIMIT,
                "Import graph exceeds migration limits"
            );
            ensure!(
                stack.insert(name.to_owned()),
                "Cyclic import graph cannot be safely migrated"
            );
            let index = m
                .files
                .iter()
                .position(|f| f.destination == name)
                .context("Undeclared dependency")?;
            for child in &m.source_graph[index] {
                walk(m, child, depth + 1, count, stack)?;
            }
            stack.remove(name);
            Ok(())
        }
        walk(self, root, 0, &mut 0, &mut BTreeSet::new())
    }
    fn convert(&mut self, index: usize) -> Result<()> {
        cancelled(self.cancel)?;
        let file = &self.files[index];
        let raw = &file.before;
        let source = &file.source;
        let input_dir = self.stage.path().join(format!("{index:03}"));
        fs::create_dir(&input_dir)?;
        let ext = extension(source)?;
        let yaml = ext != "toml";
        let input = input_dir.join(if yaml { "source.yml" } else { "source.toml" });
        let output = input_dir.join("source.toml");
        // TOML's migration implementation ignores --skip-imports, so remove imports before calling it.
        // YAML supports --skip-imports. It parses and converts a staging copy but never resolves imports.
        let staged = if yaml {
            raw.clone()
        } else {
            let mut doc = raw.parse::<DocumentMut>()?;
            strip_imports(&mut doc)?;
            doc.to_string()
        };
        fs::write(&input, staged.as_bytes())?;
        let path = input
            .to_str()
            .context("Migration staging path cannot be represented")?;
        let dry = cli(
            self.exe,
            &["migrate", "--dry-run", "--skip-imports", "-c", path],
            &input_dir,
            self.cancel,
        )?;
        let before_stage = read_bounded(&input)?;
        ensure!(
            before_stage == staged,
            "Dry-run unexpectedly modified staging input"
        );
        cli(
            self.exe,
            &["migrate", "--skip-imports", "-c", path],
            &input_dir,
            self.cancel,
        )?;
        let converted = read_bounded(&output).context("Migration did not produce valid TOML")?;
        let v: Value = toml::from_str(&converted).context("Migrated TOML was not valid")?;
        let start = dry
            .find("v-----Start TOML for ")
            .and_then(|i| {
                dry[i..]
                    .find("-----v\n\n")
                    .map(|j| i + j + "-----v\n\n".len())
            })
            .context("Unrecognized CLI dry-run format")?;
        let end = dry
            .rfind("\n^-----End TOML for ")
            .context("Unrecognized CLI dry-run format")?;
        ensure!(start <= end, "Invalid CLI dry-run output");
        let preview: Value =
            toml::from_str(&dry[start..end]).context("Invalid CLI dry-run TOML")?;
        ensure!(preview == v, "CLI dry-run and migration result differ");
        let expected = without_imports(normalized_value(self.semantics[index].clone())?);
        ensure!(
            without_imports(v.clone()) == expected,
            "Converted configuration differs from expected semantic source"
        );
        let expected_imports = if yaml {
            import_values(&self.semantics[index])?
        } else {
            vec![]
        };
        ensure!(
            import_values(&v)? == expected_imports,
            "Unexpected CLI-produced imports"
        );
        let names = &self.source_graph[index];
        let mut doc = converted.parse::<DocumentMut>()?;
        mapped_imports(&mut doc, names)?;
        let after = doc.to_string();
        let v: Value = toml::from_str(&after)?;
        ensure!(
            import_values(&v)? == *names,
            "Migrated imports do not match manifest"
        );
        self.bytes += after.len();
        ensure!(
            self.bytes <= TOTAL_LIMIT,
            "Migration output exceeds size limit"
        );
        self.files[index].after = after;
        Ok(())
    }
}
pub fn prepare(source: &Path, executable: &Path, cancel: &AtomicBool) -> Result<MigrationPreview> {
    ensure!(
        matches!(extension(source)?, "yml" | "yaml"),
        "Choose a YAML configuration"
    );
    ensure!(
        executable.is_absolute() && executable.is_file(),
        "Select an installed Alacritty executable"
    );
    let exe = fs::canonicalize(executable)?;
    let stage = tempfile::tempdir()?;
    let version = cli(&exe, &["--version"], stage.path(), cancel)?;
    let mut words = version.split_whitespace();
    ensure!(
        words
            .next()
            .is_some_and(|v| v.eq_ignore_ascii_case("Alacritty")),
        "Unrecognized Alacritty CLI"
    );
    let version = words.next().context("Missing CLI version")?.to_owned();
    ensure!(
        matches!(version.as_str(), "0.15.1" | "0.16.1" | "0.17.0"),
        "Migration requires a verified Alacritty 0.15.1, 0.16.1 or 0.17.0 executable"
    );
    let mut migrator = Migrator {
        exe: &exe,
        cancel,
        stage,
        files: vec![],
        mapped: BTreeMap::new(),
        stack: BTreeSet::new(),
        bytes: 0,
        references: 0,
        semantics: vec![],
        source_graph: vec![],
    };
    let root = migrator.collect(source, 0)?;
    check_graph_conflicts(&migrator.semantics)?;
    migrator.verify_depth(&root)?;
    for i in 0..migrator.files.len() {
        migrator.convert(i)?;
    }
    let preview = MigrationPreview {
        files: migrator.files,
        version,
        root,
        warnings: vec!["yamlLoss", "reviewSecrets", "importRemap", "notSchemaLint"],
    };
    validate(&preview)?;
    Ok(preview)
}
fn validate(preview: &MigrationPreview) -> Result<()> {
    for file in &preview.files {
        ensure!(
            safe_source(&file.source)? == file.source && read_bounded(&file.source)? == file.before,
            "Source changed; prepare another migration"
        );
        let value: Value = toml::from_str(&file.after)?;
        for import in import_values(&value)? {
            ensure!(
                preview.files.iter().any(|f| f.destination == import),
                "Migration has undeclared dependency"
            );
        }
    }
    let temp = tempfile::tempdir()?;
    for file in &preview.files {
        fs::write(temp.path().join(&file.destination), &file.after)?;
    }
    let graph = crate::config_graph::ConfigGraph::load(temp.path().join(&preview.root))
        .context("Migrated graph cannot be read by configuration editor")?;
    ensure!(
        graph.is_complete(),
        "Migrated graph has skipped or unresolved imports"
    );
    Ok(())
}

/// Publish a private directory atomically, without ever replacing an existing destination.
/// An unsupported filesystem must fail closed rather than fall back to a racy existence check.
fn publish_directory(source: &Path, target: &Path) -> std::io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let from = CString::new(source.as_os_str().as_bytes())?;
        let to = CString::new(target.as_os_str().as_bytes())?;
        // SAFETY: both C paths are owned, NUL-terminated strings and live through each call.
        #[cfg(target_os = "linux")]
        let status = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                libc::AT_FDCWD,
                from.as_ptr(),
                libc::AT_FDCWD,
                to.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        };
        #[cfg(target_os = "macos")]
        let status = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
        if status == 0 {
            return Ok(());
        }
        Err(std::io::Error::last_os_error())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
        let from: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: owned NUL-terminated UTF-16 paths remain valid; REPLACE_EXISTING is deliberately omitted.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } != 0 {
            return Ok(());
        }
        Err(std::io::Error::last_os_error())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (source, target);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "atomic directory publish unsupported",
        ))
    }
}
/// Caller must own app writer coordination. Stage privately on the destination filesystem,
/// verify before a no-replace atomic directory rename; never remove somebody else's destination.
pub fn save(preview: &MigrationPreview, target: &Path) -> Result<PathBuf> {
    ensure!(
        target.is_absolute() && target.file_name().is_some(),
        "Choose a new output directory"
    );
    validate(preview)?;
    let parent = target.parent().context("Missing output parent")?;
    ensure!(parent.is_dir(), "Output parent must exist");
    let parent = fs::canonicalize(parent)?;
    ensure!(
        !parent.starts_with("/nix/store") && !parent.starts_with("/etc"),
        "Output directory is protected"
    );
    let target = parent.join(target.file_name().unwrap());
    ensure!(
        fs::symlink_metadata(&target).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
        "Output directory already exists or is inaccessible"
    );
    let staged = tempfile::Builder::new()
        .prefix(".alacritty-doctor-")
        .tempdir_in(&parent)?;
    for file in &preview.files {
        let path = staged.path().join(&file.destination);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut out = options.open(&path)?;
        out.write_all(file.after.as_bytes())?;
        out.sync_all()?;
    }
    validate(preview)?;
    let graph = crate::config_graph::ConfigGraph::load(staged.path().join(&preview.root))?;
    ensure!(
        graph.is_complete(),
        "Migrated graph has skipped or unresolved imports"
    );
    for file in &preview.files {
        ensure!(
            read_bounded(&staged.path().join(&file.destination))? == file.after,
            "Output readback mismatch"
        );
    }
    publish_directory(staged.path(), &target)
        .context("Cannot atomically publish new directory without overwriting existing files")?;
    // The directory itself now lives at target; disable drop cleanup of the old name.
    let _old_path = staged.keep();
    let root = target.join(&preview.root);
    // If an outside process changes the just-published path, do not delete/overwrite its changes.
    let graph = crate::config_graph::ConfigGraph::load(&root)?;
    ensure!(
        graph.is_complete(),
        "Published graph was externally modified; inspect the new directory"
    );
    for file in &preview.files {
        ensure!(
            read_bounded(&target.join(&file.destination))? == file.after,
            "Published copy was externally modified; inspect the new directory"
        );
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deduplicated_manifest_checks_every_reference_depth() {
        let dir = tempfile::tempdir().unwrap();
        let flag = AtomicBool::new(false);
        let source = dir.path().join("root.yml");
        // Shared file appears shallow first and then at depth five. Its own child is depth six.
        fs::write(&source, "import: [shared.toml, one.toml]\n").unwrap();
        fs::write(
            dir.path().join("shared.toml"),
            "[general]\nimport=['leaf.toml']\n",
        )
        .unwrap();
        fs::write(dir.path().join("leaf.toml"), "# leaf\n").unwrap();
        for (name, next) in [
            ("one", "two"),
            ("two", "three"),
            ("three", "four"),
            ("four", "shared"),
        ] {
            fs::write(
                dir.path().join(format!("{name}.toml")),
                format!("[general]\nimport=['{next}.toml']\n"),
            )
            .unwrap();
        }
        let mut m = Migrator {
            exe: Path::new(""),
            cancel: &flag,
            stage: tempfile::tempdir().unwrap(),
            files: vec![],
            mapped: BTreeMap::new(),
            stack: BTreeSet::new(),
            bytes: 0,
            references: 0,
            semantics: vec![],
            source_graph: vec![],
        };
        let root = m.collect(&source, 0).unwrap();
        assert!(m.verify_depth(&root).is_err());
    }
    #[test]
    fn preflight_pruning_and_ambiguity() {
        let source = source_value(
            "font:\n  size: 12\n  normal: null\nwindow:\n  title: Example\n",
            "yaml",
        )
        .unwrap();
        assert_eq!(source["font"]["size"].as_integer(), Some(12));
        assert!(source["font"].get("normal").is_none());
        assert!(
            normalized_value(
                source_value(
                    "live_config_reload: false\ngeneral:\n  live_config_reload: true\n",
                    "yaml"
                )
                .unwrap()
            )
            .is_err()
        );
        assert!(
            check_graph_conflicts(&[
                source_value("live_config_reload: false", "yaml").unwrap(),
                source_value("[general]\nlive_config_reload=true", "toml").unwrap()
            ])
            .is_err()
        );
    }
    #[test]
    fn output_collision_and_stale_source_preserve_original() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("original.yml");
        let original = "font:\n  size: 12\n";
        fs::write(&source, original).unwrap();
        let preview = MigrationPreview {
            version: "fixture".into(),
            root: "alacritty.toml".into(),
            warnings: vec![],
            files: vec![MigrationFile {
                source: safe_source(&source).unwrap(),
                destination: "alacritty.toml".into(),
                before: original.into(),
                after: "[font]\nsize=12\n".into(),
            }],
        };
        let target = dir.path().join("new");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("sentinel"), "keep").unwrap();
        assert!(save(&preview, &target).is_err());
        assert_eq!(fs::read_to_string(target.join("sentinel")).unwrap(), "keep");
        let target = dir.path().join("unique");
        let root = save(&preview, &target).unwrap();
        assert_eq!(fs::read_to_string(root).unwrap(), preview.files[0].after);
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
        fs::write(&source, "font:\n  size: 14\n").unwrap();
        let stale = dir.path().join("stale");
        assert!(save(&preview, &stale).is_err());
        assert!(!stale.exists());
    }
    #[test]
    #[ignore = "requires actual Alacritty binaries listed in ALACRITTY_MIGRATION_TEST_BINARIES"]
    fn actual_cli_migration() {
        let paths = std::env::var_os("ALACRITTY_MIGRATION_TEST_BINARIES")
            .expect("real executable list required");
        for exe in std::env::split_paths(&paths) {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join("source.yaml");
            let child = dir.path().join("b.toml");
            let nested = dir.path().join("c.yml");
            let command_marker = dir.path().join("unexpected-execution");
            let source_text = format!(
                "# comment\nimport:\n  - b.toml\n  - b.toml\nwindow:\n  title: 演示\nenv:\n  TEST_SECRET: local-value\nshell:\n  program: sh\n  args: ['-c', 'touch {}']\n",
                command_marker.display()
            );
            let child_text = "[general]\nimport=['c.yml']\n[font]\nsize=16\n";
            let nested_text = "scrolling:\n  history: 1234\n";
            fs::write(&source, &source_text).unwrap();
            fs::write(&child, child_text).unwrap();
            fs::write(&nested, nested_text).unwrap();
            let flag = AtomicBool::new(false);
            let preview = prepare(&source, &exe, &flag)
                .unwrap_or_else(|e| panic!("{}: {e:#}", exe.display()));
            assert_eq!(preview.files.len(), 3);
            assert!(!command_marker.exists());
            let dest = dir.path().join("new");
            let root = save(&preview, &dest).unwrap();
            let root_text = fs::read_to_string(&root).unwrap();
            assert_eq!(
                import_values(&toml::from_str::<Value>(&root_text).unwrap()).unwrap(),
                vec!["import-001.toml", "import-001.toml"]
            );
            assert!(root_text.contains("演示"));
            assert_eq!(fs::read_to_string(&source).unwrap(), source_text);
            assert_eq!(fs::read_to_string(&child).unwrap(), child_text);
            assert_eq!(fs::read_to_string(&nested).unwrap(), nested_text);
            assert!(!command_marker.exists());
            flag.store(true, Ordering::Relaxed);
            assert!(prepare(&source, &exe, &flag).is_err());
        }
    }
}
