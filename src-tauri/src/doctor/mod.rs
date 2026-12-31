//! Offline, read-only diagnostics. Non-editor roots can be inspected independently.
pub mod migration;
mod rules;

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use toml::Value;

pub const FILE_LIMIT: usize = 2 * 1024 * 1024;
pub const TOTAL_LIMIT: usize = 16 * 1024 * 1024;
pub const REFERENCE_LIMIT: usize = 512;
pub const DEPTH_LIMIT: usize = 5;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub scope: &'static str,
    pub file: PathBuf,
    pub span: Option<Span>,
    pub field_path: Option<String>,
    pub related_sources: Vec<PathBuf>,
    pub source_kind: &'static str,
    pub report_status: &'static str,
    pub explanation_key: &'static str,
    pub suggestion_key: &'static str,
    pub fixability: &'static str,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRecord {
    pub file: PathBuf,
    pub parent: Option<PathBuf>,
    pub depth: usize,
    pub status: &'static str,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldSource {
    pub field_path: String,
    pub files: Vec<PathBuf>,
    pub status: &'static str,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub root: Option<PathBuf>,
    pub source_kind: &'static str,
    pub status: &'static str,
    pub version: Option<String>,
    pub platform: String,
    pub diagnostics: Vec<Diagnostic>,
    pub sources: Vec<SourceRecord>,
    pub fields: Vec<FieldSource>,
    pub coverage: &'static str,
    pub stamps: Vec<SourceStamp>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStamp {
    pub path: PathBuf,
    pub canonical_path: PathBuf,
    pub hash: Option<String>,
    pub error_kind: Option<String>,
}
fn source_stamp(path: &Path, canonical: &Path, read: &std::io::Result<String>) -> SourceStamp {
    SourceStamp {
        path: path.to_owned(),
        canonical_path: canonical.to_owned(),
        hash: read
            .as_ref()
            .ok()
            .map(|s| crate::config_graph::content_hash(s)),
        error_kind: read.as_ref().err().map(|e| format!("{:?}", e.kind())),
    }
}
pub fn stamps_current(stamps: &[SourceStamp]) -> bool {
    if stamps.len() > REFERENCE_LIMIT {
        return false;
    }
    let mut remaining = TOTAL_LIMIT;
    for previous in stamps {
        let canonical = normal(&previous.path);
        let read = read_bounded(&canonical);
        if let Ok(s) = &read {
            if s.len() > remaining {
                return false;
            }
            remaining -= s.len();
        }
        if source_stamp(&previous.path, &canonical, &read) != *previous {
            return false;
        }
    }
    true
}
pub type Draft = BTreeMap<PathBuf, Option<String>>;

fn position(raw: &str, byte: usize) -> (usize, usize) {
    let mut end = byte.min(raw.len());
    while !raw.is_char_boundary(end) {
        end -= 1;
    }
    let start = raw[..end].rfind('\n').map_or(0, |n| n + 1);
    (
        raw[..start].bytes().filter(|c| *c == b'\n').count() + 1,
        raw[start..end].chars().count() + 1,
    )
}
fn span(raw: &str, range: std::ops::Range<usize>) -> Span {
    let (line, column) = position(raw, range.start);
    let (end_line, end_column) = position(raw, range.end);
    Span {
        line,
        column,
        end_line,
        end_column,
    }
}
type Spans = BTreeMap<Vec<String>, std::ops::Range<usize>>;
fn field_spans(raw: &str) -> Spans {
    fn visit(item: &toml_edit::Item, keys: &mut Vec<String>, out: &mut Spans) {
        if keys.len() > 64 || out.len() >= 4096 {
            return;
        }
        if !keys.is_empty()
            && let Some(span) = item.span()
        {
            out.insert(keys.clone(), span);
        }
        if let Some(table) = item.as_table_like() {
            for (key, item) in table.iter() {
                keys.push(key.into());
                visit(item, keys, out);
                keys.pop();
            }
        }
    }
    let mut out = Spans::new();
    if let Ok(doc) = toml_edit::Document::parse(raw) {
        visit(doc.as_item(), &mut Vec::new(), &mut out);
    }
    out
}
pub fn resolve_import(path: &Path, entry: &str) -> Option<PathBuf> {
    if let Some(s) = entry.strip_prefix("~/") {
        return Some(dirs::home_dir()?.join(s));
    }
    let p = PathBuf::from(entry);
    Some(if p.is_absolute() {
        p
    } else {
        path.parent()?.join(p)
    })
}
pub fn read_bounded(path: &Path) -> std::io::Result<String> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() || metadata.len() > FILE_LIMIT as u64 {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            "source is not a bounded regular file",
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take((FILE_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > FILE_LIMIT {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            "source exceeds limit",
        ));
    }
    String::from_utf8(bytes)
        .map_err(|_| std::io::Error::new(ErrorKind::InvalidData, "invalid UTF-8"))
}
fn normal(path: &Path) -> PathBuf {
    // Use the graph's canonical identity contract, including missing sources whose
    // existing parent directory may be an alias (/var on macOS, junctions on Windows).
    crate::config_graph::normalized(path).unwrap_or_else(|_| path.to_path_buf())
}
fn yaml(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|x| x.to_str()),
        Some("yaml" | "yml")
    )
}
fn read_only(path: &Path) -> bool {
    let rendered = path.to_string_lossy().replace('\\', "/");
    rendered.starts_with("/nix/store/")
        || rendered.starts_with("/etc/")
        || rendered.contains("/themes/themes/")
        || fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}
fn version_minor(version: Option<&str>) -> Option<u32> {
    let v = version?;
    let mut parts = v.split('.');
    if parts.next()? != "0" {
        return None;
    }
    let n = parts.next()?.parse().ok()?;
    if !matches!(n, 15..=17) || v.contains('-') {
        return None;
    }
    Some(n)
}
struct Scanner<'a> {
    report: Report,
    draft: Option<&'a Draft>,
    cancelled: &'a AtomicBool,
    stack: BTreeSet<PathBuf>,
    total: usize,
    complete: bool,
    effective: BTreeMap<Vec<String>, (Vec<PathBuf>, bool)>,
    legacy_reload: usize,
    general_reload: usize,
    spans: BTreeMap<PathBuf, Spans>,
    stamps: BTreeMap<PathBuf, SourceStamp>,
}
impl Scanner<'_> {
    #[allow(clippy::too_many_arguments)] // Diagnostics have explicit structured fields.
    fn diag(
        &mut self,
        code: &'static str,
        severity: Severity,
        file: &Path,
        keys: Option<&[String]>,
        raw: Option<&str>,
        loc: Option<Span>,
        related: Vec<PathBuf>,
        fixability: &'static str,
    ) {
        if self.report.diagnostics.len() >= 4096 {
            self.complete = false;
            return;
        }
        let location = loc.or_else(|| {
            let raw = raw?;
            let keys = keys?;
            let ranges = self
                .spans
                .entry(file.to_owned())
                .or_insert_with(|| field_spans(raw));
            Some(span(raw, ranges.get(keys)?.clone()))
        });
        self.report.diagnostics.push(Diagnostic {
            code,
            severity,
            scope: if keys.is_some() { "field" } else { "file" },
            file: file.to_path_buf(),
            span: location,
            field_path: keys.map(|v| v.join(".")),
            related_sources: related,
            source_kind: self.report.source_kind,
            report_status: "current",
            explanation_key: code,
            suggestion_key: code,
            fixability,
        });
    }
    fn record(&mut self, file: &Path, parent: Option<&Path>, depth: usize, status: &'static str) {
        if self.report.sources.len() >= REFERENCE_LIMIT {
            self.complete = false;
            return;
        }
        self.report.sources.push(SourceRecord {
            file: file.to_owned(),
            parent: parent.map(Path::to_owned),
            depth,
            status,
        });
    }
    fn fail(
        &mut self,
        file: &Path,
        parent: Option<&Path>,
        depth: usize,
        status: &'static str,
        code: &'static str,
    ) {
        self.complete = false;
        self.record(file, parent, depth, status);
        self.diag(
            code,
            Severity::Error,
            file,
            None,
            None,
            None,
            parent.into_iter().map(Path::to_owned).collect(),
            "none",
        );
    }
    fn visit(&mut self, source: &Path, parent: Option<&Path>, depth: usize) {
        if self.cancelled.load(Ordering::Relaxed) {
            self.complete = false;
            return;
        }
        let file = normal(source);
        if self.report.sources.len() >= REFERENCE_LIMIT {
            if self.complete {
                self.diag(
                    "quota",
                    Severity::Warning,
                    &file,
                    None,
                    None,
                    None,
                    vec![],
                    "none",
                );
            }
            self.complete = false;
            return;
        }
        if depth > DEPTH_LIMIT {
            self.fail(&file, parent, depth, "depthLimit", "depthLimit");
            return;
        }
        // Upstream repeatedly re-enters a cycle until its depth limit; protect editor and report partial provenance rather than claim exact effectiveness.
        if !self.stack.insert(file.clone()) {
            self.fail(&file, parent, depth, "cycle", "cycle");
            return;
        }
        self.visit_file(source, &file, parent, depth);
        self.stack.remove(&file);
        self.spans.remove(&file);
    }
    fn visit_file(&mut self, source: &Path, file: &Path, parent: Option<&Path>, depth: usize) {
        let raw = match self.draft.and_then(|d| d.get(file)) {
            Some(Some(raw)) => Ok(raw.clone()),
            Some(None) => Err(std::io::Error::from(ErrorKind::NotFound)),
            None => read_bounded(file),
        };
        if self.draft.is_none() {
            self.stamps
                .entry(source.to_owned())
                .or_insert_with(|| source_stamp(source, file, &raw));
        }
        let raw = match raw {
            Ok(raw) => raw,
            Err(e) => {
                let (status, code) = match e.kind() {
                    ErrorKind::NotFound => ("missing", "missing"),
                    ErrorKind::InvalidData => ("invalid", "invalidSource"),
                    _ => ("unreadable", "unreadable"),
                };
                self.fail(file, parent, depth, status, code);
                return;
            }
        };
        self.total = self.total.saturating_add(raw.len());
        if raw.len() > FILE_LIMIT || self.total > TOTAL_LIMIT {
            self.fail(file, parent, depth, "limit", "quota");
            return;
        }
        if read_only(file) {
            self.diag(
                "readOnly",
                Severity::Warning,
                file,
                None,
                None,
                None,
                vec![],
                "none",
            );
        }
        if source != file && fs::symlink_metadata(source).is_ok_and(|m| m.file_type().is_symlink())
        {
            self.diag(
                "symlink",
                Severity::Warning,
                file,
                None,
                None,
                None,
                vec![source.to_owned()],
                "none",
            );
        }
        let legacy_yaml = yaml(file);
        let value = if legacy_yaml {
            self.diag(
                "legacyYaml",
                Severity::Warning,
                file,
                None,
                None,
                None,
                vec![],
                "migration",
            );
            match migration::source_value(&raw, "yaml") {
                Ok(v) => v,
                Err(_) => {
                    self.complete = false;
                    self.record(file, parent, depth, "invalid");
                    let loc = serde_yaml::from_str::<serde_yaml::Value>(&raw)
                        .err()
                        .and_then(|e| e.location())
                        .map(|p| Span {
                            line: p.line(),
                            column: p.column(),
                            end_line: p.line(),
                            end_column: p.column(),
                        });
                    self.diag(
                        "syntax",
                        Severity::Error,
                        file,
                        None,
                        None,
                        loc,
                        vec![],
                        "none",
                    );
                    return;
                }
            }
        } else {
            match toml::from_str::<Value>(&raw) {
                Ok(v) => v,
                Err(e) => {
                    self.complete = false;
                    self.record(file, parent, depth, "invalid");
                    self.diag(
                        "syntax",
                        Severity::Error,
                        file,
                        None,
                        None,
                        e.span().map(|s| span(&raw, s)),
                        vec![],
                        "none",
                    );
                    return;
                }
            }
        };
        // 0.15 uses TOML 1.0. Some distribution 0.16 builds use newer 1.1-capable parsers,
        // so report the baseline compatibility difference as a warning, not a universal parse error.
        if !legacy_yaml
            && let Some(minor @ (15 | 16)) = version_minor(self.report.version.as_deref())
            && let Err(old) = toml10::from_str::<toml10::Value>(&raw)
        {
            self.diag(
                "toml11",
                if minor == 15 {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                file,
                None,
                None,
                old.span().map(|s| span(&raw, s)),
                vec![],
                "none",
            );
        }
        self.record(
            file,
            parent,
            depth,
            if legacy_yaml { "legacyYaml" } else { "loaded" },
        );
        let legacy_import = value.get("import");
        let modern_import = value.get("general").and_then(|v| v.get("import"));
        if legacy_import.is_some() {
            self.diag(
                "legacy",
                Severity::Warning,
                file,
                Some(&["import".into()]),
                Some(&raw),
                None,
                vec![],
                "none",
            );
        }
        let import_keys = if legacy_import.is_some() {
            vec!["import".to_owned()]
        } else {
            vec!["general".into(), "import".into()]
        };
        if let Some(imports) = legacy_import.or(modern_import) {
            if let Some(list) = imports.as_array() {
                for entry in list {
                    if self.cancelled.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Some(s) = entry.as_str() {
                        if let Some(child) = resolve_import(source, s) {
                            self.visit(&child, Some(file), depth + 1);
                        } else {
                            self.diag(
                                "invalidImport",
                                Severity::Error,
                                file,
                                Some(&import_keys),
                                Some(&raw),
                                None,
                                vec![],
                                "none",
                            );
                            self.complete = false;
                        }
                    } else {
                        self.diag(
                            "invalidImport",
                            Severity::Error,
                            file,
                            Some(&import_keys),
                            Some(&raw),
                            None,
                            vec![],
                            "none",
                        );
                        self.complete = false;
                    }
                }
            } else {
                self.diag(
                    "invalidImport",
                    Severity::Error,
                    file,
                    Some(&import_keys),
                    Some(&raw),
                    None,
                    vec![],
                    "none",
                );
                self.complete = false;
            }
        }
        if value.get("live_config_reload").is_some() {
            self.legacy_reload += 1;
            self.diag(
                "legacyReload",
                Severity::Warning,
                file,
                Some(&["live_config_reload".into()]),
                Some(&raw),
                None,
                vec![],
                "none",
            );
        }
        if value
            .get("general")
            .and_then(|g| g.get("live_config_reload"))
            .is_some()
        {
            self.general_reload += 1;
        }
        let findings = rules::check(
            &value,
            version_minor(self.report.version.as_deref()),
            &self.report.platform,
        );
        for (code, severity, keys) in findings {
            self.diag(
                code,
                severity,
                file,
                Some(&keys),
                Some(&raw),
                None,
                vec![],
                "none",
            );
        }
        self.walk_fields(&value, file, &raw, &mut Vec::new());
    }
    fn walk_fields(&mut self, value: &Value, file: &Path, raw: &str, keys: &mut Vec<String>) {
        if keys.len() > 64 || self.effective.len() >= 4096 {
            self.complete = false;
            return;
        }
        if keys.first().is_some_and(|k| k == "env")
            || keys == &["import"]
            || keys == &["general", "import"]
        {
            return;
        }
        if let Some(table) = value.as_table() {
            // A later table replaces an earlier scalar at this path; otherwise tables merge recursively.
            if !keys.is_empty() {
                self.effective.remove(keys);
            }
            for (k, v) in table {
                keys.push(k.clone());
                self.walk_fields(v, file, raw, keys);
                keys.pop();
            }
            return;
        }
        if keys.is_empty() {
            return;
        }
        self.effective
            .retain(|prior, _| prior == keys || !prior.starts_with(keys));
        let is_array = value.is_array();
        let old = self.effective.get(keys).cloned();
        if let Some((previous, prior_array)) = old.as_ref()
            && (!is_array || !*prior_array)
        {
            self.diag(
                "override",
                Severity::Info,
                file,
                Some(keys),
                Some(raw),
                None,
                previous.clone(),
                "none",
            );
        }
        let entry = self.effective.entry(keys.clone()).or_default();
        if is_array && !entry.1 {
            entry.0.clear();
        } // prior scalar values are not concatenated.
        entry.0.push(file.to_owned());
        entry.1 = is_array;
    }
}
/// Static rule coverage only; no terminal launch, shell evaluation or IPC mutation.
pub fn scan(
    root: Option<&Path>,
    draft: Option<&Draft>,
    version: Option<String>,
    platform: String,
    cancelled: &AtomicBool,
) -> Report {
    let source_kind = if draft.is_some() { "draft" } else { "disk" };
    let mut scanner = Scanner {
        report: Report {
            root: root.map(normal),
            source_kind,
            status: "complete",
            version,
            platform,
            diagnostics: vec![],
            sources: vec![],
            fields: vec![],
            coverage: "staticRulesOnly",
            stamps: vec![],
        },
        draft,
        cancelled,
        stack: BTreeSet::new(),
        total: 0,
        complete: true,
        effective: BTreeMap::new(),
        legacy_reload: 0,
        general_reload: 0,
        spans: BTreeMap::new(),
        stamps: BTreeMap::new(),
    };
    if let Some(root) = root {
        scanner.visit(root, None, 0);
    } else {
        scanner.report.status = "noRoot";
        return scanner.report;
    }
    if version_minor(scanner.report.version.as_deref()).is_none() {
        scanner.diag(
            "unknownVersion",
            Severity::Info,
            root.unwrap(),
            None,
            None,
            None,
            vec![],
            "none",
        );
    }
    if scanner.complete
        && scanner.legacy_reload == 1
        && scanner.general_reload == 0
        && source_kind == "draft"
        && !scanner
            .report
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    {
        for d in &mut scanner.report.diagnostics {
            if d.code == "legacyReload"
                && Some(&d.file) == scanner.report.root.as_ref()
                && !read_only(&d.file)
                && !yaml(&d.file)
            {
                d.fixability = "preview";
            }
        }
    }
    scanner.report.status = if cancelled.load(Ordering::Relaxed) {
        "cancelled"
    } else if scanner.complete {
        "complete"
    } else {
        "partial"
    };
    if let Some(legacy) = scanner.effective.remove(&vec!["live_config_reload".into()]) {
        scanner
            .effective
            .insert(vec!["general".into(), "live_config_reload".into()], legacy);
    }
    scanner.report.fields = scanner
        .effective
        .into_iter()
        .map(|(keys, (files, arr))| FieldSource {
            field_path: keys.join("."),
            files,
            status: if !scanner.complete {
                "partial"
            } else if arr {
                "concatenated"
            } else {
                "lastWins"
            },
        })
        .collect();
    scanner.report.stamps = scanner.stamps.into_values().collect();
    scanner.report
}

/// Exact single-key move with key decorations preserved; no effect until stage transaction.
pub fn move_reload(raw: &str) -> anyhow::Result<(String, bool)> {
    use anyhow::{Context, ensure};
    let mut doc = raw.parse::<toml_edit::DocumentMut>()?;
    let (leaf, dotted) = {
        let key = doc
            .as_table()
            .key("live_config_reload")
            .context("deprecated key not found")?;
        (key.leaf_decor().clone(), key.dotted_decor().clone())
    };
    let item = doc
        .as_table_mut()
        .remove("live_config_reload")
        .context("deprecated key not found")?;
    let value = item.as_bool().context("deprecated key is not boolean")?;
    if !doc.contains_key("general") {
        doc["general"] = toml_edit::table();
    }
    let table = doc["general"]
        .as_table_like_mut()
        .context("general is not a table")?;
    ensure!(
        !table.contains_key("live_config_reload"),
        "ambiguous duplicate setting"
    );
    table.insert("live_config_reload", item);
    let mut key = table
        .key_mut("live_config_reload")
        .context("moved setting not found")?;
    *key.leaf_decor_mut() = leaf;
    *key.dotted_decor_mut() = dotted;
    let after = doc.to_string();
    let _: Value = toml::from_str(&after)?;
    Ok((after, value))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provenance_unicode_and_invalid_import() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("r.toml");
        let base = dir.path().join("b.toml");
        fs::write(&base, "[font]\nsize=12\n[env]\nSECRET='abc'\n").unwrap();
        fs::write(&root,"[general]\nimport=['b.toml','b.toml','missing.toml',12]\n[font]\nsize=18\n[window]\ntitle='你好'\nopacity=2\n").unwrap();
        let r = scan(
            Some(&root),
            None,
            Some("0.17.0".into()),
            "Linux X11".into(),
            &AtomicBool::new(false),
        );
        assert_eq!(r.status, "partial");
        let canonical_base = fs::canonicalize(&base).unwrap();
        assert_eq!(
            r.sources
                .iter()
                .filter(|s| s.file == canonical_base)
                .count(),
            2
        );
        let opacity = r
            .diagnostics
            .iter()
            .find(|d| d.field_path.as_deref() == Some("window.opacity"))
            .unwrap();
        assert_eq!(opacity.span.as_ref().unwrap().line, 7);
        assert!(r.diagnostics.iter().any(|d| d.code == "invalidImport"));
        assert!(!serde_json::to_string(&r).unwrap().contains("SECRET"));
    }
    #[test]
    fn provenance_collapses_lexical_aliases_and_canonicalizes_missing_sources() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();
        let root = dir.path().join("root.toml");
        let base = dir.path().join("base.toml");
        let missing = dir.path().join("missing.toml");
        fs::write(&base, "[font]\nsize=12\n").unwrap();
        fs::write(
            &root,
            "[general]\nimport=['base.toml','nested/../base.toml','nested/../missing.toml']\n",
        )
        .unwrap();
        let report = scan(
            Some(&root),
            None,
            None,
            "Unknown".into(),
            &AtomicBool::new(false),
        );
        let canonical_base = fs::canonicalize(&base).unwrap();
        let canonical_missing = fs::canonicalize(dir.path()).unwrap().join("missing.toml");
        assert_eq!(
            report
                .sources
                .iter()
                .filter(|source| source.file == canonical_base)
                .count(),
            2
        );
        assert!(
            report
                .sources
                .iter()
                .any(|source| source.file == canonical_missing && source.status == "missing")
        );
        assert!(stamps_current(&report.stamps));
        fs::write(&missing, "# appeared\n").unwrap();
        assert!(!stamps_current(&report.stamps));
    }

    #[cfg(unix)]
    #[test]
    fn provenance_uses_canonical_sources_from_aliased_directory() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        fs::create_dir(&real).unwrap();
        let alias = dir.path().join("alias");
        symlink(&real, &alias).unwrap();
        let root = alias.join("root.toml");
        let base = real.join("base.toml");
        fs::write(&base, "[font]\nsize=12\n").unwrap();
        fs::write(
            &root,
            "[general]\nimport=['base.toml','base.toml','missing.toml']\n",
        )
        .unwrap();
        let canonical_base = fs::canonicalize(&base).unwrap();
        let canonical_root = fs::canonicalize(&root).unwrap();
        let canonical_missing = fs::canonicalize(&real).unwrap().join("missing.toml");
        assert_ne!(root, canonical_root);
        let report = scan(
            Some(&root),
            None,
            None,
            "Unknown".into(),
            &AtomicBool::new(false),
        );
        assert_eq!(report.root.as_ref(), Some(&canonical_root));
        assert_eq!(
            report
                .sources
                .iter()
                .filter(|source| source.file == canonical_base)
                .count(),
            2
        );
        assert!(
            report
                .sources
                .iter()
                .any(|source| source.file == canonical_missing && source.status == "missing")
        );
        assert!(
            report
                .stamps
                .iter()
                .any(|stamp| stamp.path == alias.join("missing.toml")
                    && stamp.canonical_path == canonical_missing)
        );
        assert!(stamps_current(&report.stamps));
        // Repointing the alias must invalidate the old diagnostic, even when source text is identical.
        let other = dir.path().join("other");
        fs::create_dir(&other).unwrap();
        fs::copy(real.join("root.toml"), other.join("root.toml")).unwrap();
        fs::copy(&base, other.join("base.toml")).unwrap();
        fs::remove_file(&alias).unwrap();
        symlink(&other, &alias).unwrap();
        assert!(!stamps_current(&report.stamps));
    }

    #[test]
    fn syntax_and_depth() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..7 {
            fs::write(
                dir.path().join(format!("{i}.toml")),
                format!("[general]\nimport=['{}.toml']\n", i + 1),
            )
            .unwrap();
        }
        let r = scan(
            Some(&dir.path().join("0.toml")),
            None,
            None,
            "Linux".into(),
            &AtomicBool::new(false),
        );
        assert!(r.diagnostics.iter().any(|d| d.code == "depthLimit"));
        assert!(!r.sources.iter().any(|s| s.depth > 6));
        let file = dir.path().join("bad.toml");
        fs::write(&file, "# 注释\nx=1\nx=2").unwrap();
        let r = scan(
            Some(&file),
            None,
            None,
            "Linux".into(),
            &AtomicBool::new(false),
        );
        assert!(
            r.diagnostics
                .iter()
                .any(|d| d.code == "syntax" && d.span.is_some())
        );
    }
    #[test]
    fn move_is_nonwriting() {
        let raw =
            "# keep\nlive_config_reload = false # note\n[general]\nimport=[]\n[env]\nX='keep'\n";
        let (after, value) = move_reload(raw).unwrap();
        assert!(!value);
        assert!(after.contains("# keep") && after.contains("# note") && after.contains("X='keep'"));
        assert!(
            move_reload("live_config_reload=true\n[general]\nlive_config_reload=false").is_err()
        );
    }
}

#[cfg(test)]
mod followup_tests {
    use super::*;
    #[test]
    fn disk_report_revision_and_toml11_capability() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root.toml");
        let text = "[window]\npadding={\n x=1,\n y=2,\n}\n";
        fs::write(&root, text).unwrap();
        for (version, expected) in [
            ("0.15.1", Some(Severity::Error)),
            ("0.16.1", Some(Severity::Warning)),
            ("0.17.0", None),
        ] {
            let report = scan(
                Some(&root),
                None,
                Some(version.into()),
                "Linux X11".into(),
                &AtomicBool::new(false),
            );
            assert_eq!(
                report
                    .diagnostics
                    .iter()
                    .find(|d| d.code == "toml11")
                    .map(|d| d.severity),
                expected
            );
            assert!(stamps_current(&report.stamps));
        }
        let report = scan(
            Some(&root),
            None,
            None,
            "Unknown".into(),
            &AtomicBool::new(false),
        );
        fs::write(&root, "[font]\nsize=12\n").unwrap();
        assert!(!stamps_current(&report.stamps));
        let missing = dir.path().join("missing.toml");
        let report = scan(
            Some(&missing),
            None,
            None,
            "Unknown".into(),
            &AtomicBool::new(false),
        );
        assert!(stamps_current(&report.stamps));
        fs::write(&missing, "# appeared").unwrap();
        assert!(!stamps_current(&report.stamps));
    }
    #[test]
    fn actual_graph_fix_staged_and_stale() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root.toml");
        let base = dir.path().join("base.toml");
        let root_text = "# keep\nlive_config_reload = false # note\n[general]\nimport=['base.toml']\n[font]\nsize=12\n";
        let base_text = "[scrolling]\nhistory=1000\n";
        fs::write(&root, root_text).unwrap();
        fs::write(&base, base_text).unwrap();
        let mut graph = crate::config_graph::ConfigGraph::load(&root).unwrap();
        let mut merged = graph.merged.clone();
        merged.font.size = 14.;
        graph.update(merged).unwrap();
        let snapshot = graph.snapshot().unwrap();
        let raw = snapshot
            .documents
            .iter()
            .find(|d| d.path == graph.root_path)
            .unwrap()
            .raw
            .as_deref()
            .unwrap();
        let (after, _) = move_reload(raw).unwrap();
        let root_path = graph.root_path.clone();
        graph
            .stage_raw_file(&snapshot.revision, &root_path, &after)
            .unwrap();
        assert!(graph.dirty);
        assert!(!graph.merged.general.live_config_reload);
        assert_eq!(graph.merged.font.size, 14.);
        assert_eq!(fs::read_to_string(&root).unwrap(), root_text);
        assert_eq!(fs::read_to_string(&base).unwrap(), base_text);
        graph.save().unwrap();
        let text = fs::read_to_string(&root).unwrap();
        assert!(text.contains("# keep") && text.contains("# note"));
        let value: Value = toml::from_str(&text).unwrap();
        assert!(value.get("live_config_reload").is_none());
        assert_eq!(
            value["general"]["live_config_reload"].as_bool(),
            Some(false)
        );
        assert_eq!(fs::read_to_string(&base).unwrap(), base_text);
        let old = graph.revision();
        fs::write(&base, "[scrolling]\nhistory=3000\n").unwrap();
        assert!(graph.stage_raw_file(&old, &root_path, &after).is_err());
        assert_eq!(fs::read_to_string(&root).unwrap(), text);
    }
    #[test]
    fn missing_import_after_verified_fix_save_and_reload() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work profile");
        fs::create_dir(&work).unwrap();
        let root = work.join("work.toml");
        let inherited = work.join("shared-base.toml");
        fs::write(
            &inherited,
            "# independent test source\n[env]\nCI_PROFILE_SENTINEL=\"work\"\n",
        )
        .unwrap();
        fs::write(&root,"# isolated work root\nlive_config_reload = false\n[general]\nimport = [\"shared-base.toml\"]\nipc_socket = true\n[font]\nsize = 18.0\n[window]\ntitle = \"Profile Work smoke\"\n").unwrap();
        let mut graph = crate::config_graph::ConfigGraph::load(&root).unwrap();
        let mut merged = graph.merged.clone();
        merged.font.size = 20.;
        graph.update(merged).unwrap();
        graph.save().unwrap();
        let s = graph.snapshot().unwrap();
        let r = s
            .documents
            .iter()
            .find(|d| d.path == graph.root_path)
            .unwrap()
            .raw
            .as_deref()
            .unwrap();
        let (after, _) = move_reload(r).unwrap();
        let canonical = graph.root_path.clone();
        graph
            .stage_raw_file(&s.revision, &canonical, &after)
            .unwrap();
        graph.save().unwrap();
        let prior = fs::read_to_string(&root).unwrap();
        let prior_value: Value = toml::from_str(&prior).unwrap();
        assert!(prior_value.get("live_config_reload").is_none());
        assert_eq!(
            prior_value["general"]["live_config_reload"].as_bool(),
            Some(false)
        );
        let changed = prior.replacen(
            "\"shared-base.toml\"",
            "\"shared-base.toml\", \"intentionally-missing.toml\"",
            1,
        );
        assert_ne!(prior, changed);
        fs::write(&root, &changed).unwrap();
        graph.reload().unwrap();
        assert!(!graph.is_complete());
        assert_eq!(graph.merged.general.import.len(), 2);
        let snap = graph.snapshot().unwrap();
        let draft: Draft = snap
            .documents
            .into_iter()
            .map(|d| (d.path, d.raw))
            .collect();
        let report = scan(
            Some(&canonical),
            Some(&draft),
            Some("0.17.0".into()),
            "Linux X11".into(),
            &AtomicBool::new(false),
        );
        let missing = fs::canonicalize(&work)
            .unwrap()
            .join("intentionally-missing.toml");
        assert_eq!(report.status, "partial");
        assert!(report.diagnostics.iter().any(|d| d.code == "missing"
            && d.file == missing
            && d.related_sources == vec![canonical.clone()]));
        assert!(report.sources.iter().any(|r| r.file == missing
            && r.status == "missing"
            && r.parent.as_ref() == Some(&canonical)));
        assert!(!report.diagnostics.iter().any(|d| d.fixability == "preview"));
        assert!(!missing.exists());
        assert_eq!(fs::read_to_string(&root).unwrap(), changed);
        assert_eq!(
            fs::read_to_string(&inherited).unwrap(),
            "# independent test source\n[env]\nCI_PROFILE_SENTINEL=\"work\"\n"
        );
        assert!(graph.verify_revision(&snap.revision).is_ok());
    }

    #[test]
    fn known_polymorphic_fields_and_yaml_graph() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root.yaml");
        let child = dir.path().join("child.toml");
        fs::write(&root, "import: [child.toml]\nenv:\n  PRIVATE_NAME: value\n").unwrap();
        fs::write(&child,"[cursor]\nvi_mode_style={shape='Beam',blinking='Always'}\n[colors.dim]\nred='#ff0000'\n[window]\nlevel='AlwaysOnTop'\n").unwrap();
        let report = scan(
            Some(&root),
            None,
            Some("0.17.0".into()),
            "Unknown".into(),
            &AtomicBool::new(false),
        );
        assert_eq!(report.sources.len(), 2);
        assert!(
            !report
                .diagnostics
                .iter()
                .any(|d| d.severity == Severity::Error)
        );
        assert!(
            !serde_json::to_string(&report)
                .unwrap()
                .contains("PRIVATE_NAME")
        );
    }
}
