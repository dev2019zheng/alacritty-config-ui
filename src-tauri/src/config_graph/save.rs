use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use super::{ConfigGraph, Documents, collect, disk_read, parse, path_value};

fn json_value(value: &Json) -> Result<Value> {
    match value {
        Json::Bool(v) => Ok(Value::from(*v)),
        Json::Number(v) => {
            if let Some(v) = v.as_i64() {
                Ok(Value::from(v))
            } else if let Some(v) = v.as_f64() {
                Ok(Value::from(v))
            } else {
                bail!("numeric value is outside TOML range")
            }
        }
        Json::String(v) => Ok(Value::from(v.as_str())),
        Json::Array(values) => {
            let mut array = Array::new();
            for v in values {
                array.push(json_value(v)?);
            }
            Ok(Value::Array(array))
        }
        Json::Object(values) => {
            let mut table = InlineTable::new();
            for (key, v) in values {
                if !v.is_null() {
                    table.insert(key, json_value(v)?);
                }
            }
            Ok(Value::InlineTable(table))
        }
        Json::Null => bail!("null has no TOML representation"),
    }
}
fn value_json(value: &Value) -> Option<Json> {
    let mut value = value.clone();
    *value.decor_mut() = toml_edit::Decor::default();
    let raw = format!("value = {value}");
    let decoded: toml::Value = toml::from_str(&raw).ok()?;
    serde_json::to_value(decoded.get("value")?).ok()
}

// Reuse exact old items for unchanged/moved bindings and imports. This retains
// raw spelling, comments, complex objects, and format for rows not edited.
fn update_array(old: &mut Array, values: &[Json]) -> Result<()> {
    let previous = old.iter().cloned().collect::<Vec<_>>();
    let semantic = previous.iter().map(value_json).collect::<Vec<_>>();
    let mut used = vec![false; previous.len()];
    let mut next = old.clone();
    next.clear();
    for value in values {
        let matched = semantic
            .iter()
            .enumerate()
            .position(|(i, v)| !used[i] && v.as_ref() == Some(value));
        if let Some(index) = matched {
            used[index] = true;
            next.push_formatted(previous[index].clone());
        } else {
            next.push(json_value(value)?);
        }
    }
    *old = next;
    Ok(())
}

fn update_array_tables(old: &mut ArrayOfTables, values: &[Json]) -> Result<()> {
    let previous = old.iter().cloned().collect::<Vec<_>>();
    let expected = previous
        .iter()
        .map(|table| {
            let mut doc = DocumentMut::new();
            *doc.as_table_mut() = table.clone();
            let value: toml::Value = toml::from_str(&doc.to_string()).ok()?;
            serde_json::to_value(value).ok()
        })
        .collect::<Vec<_>>();
    let mut used = vec![false; previous.len()];
    let mut next = ArrayOfTables::new();
    let mut positions = previous
        .iter()
        .filter_map(Table::position)
        .collect::<Vec<_>>();
    positions.sort_unstable();
    for value in values {
        if let Some(index) = expected
            .iter()
            .enumerate()
            .position(|(i, v)| !used[i] && v.as_ref() == Some(value))
        {
            used[index] = true;
            next.push(previous[index].clone());
        } else {
            let object = value.as_object().context("binding entry must be a table")?;
            let mut table = Table::new();
            for (key, value) in object {
                if !value.is_null() {
                    table.insert(key, Item::Value(json_value(value)?));
                }
            }
            next.push(table);
        }
    }
    fn reposition(table: &mut Table, position: Option<isize>) {
        table.set_position(position);
        for (_, item) in table.iter_mut() {
            if let Some(child) = item.as_table_mut() {
                reposition(child, position);
            }
            if let Some(children) = item.as_array_of_tables_mut() {
                for child in children.iter_mut() {
                    reposition(child, position);
                }
            }
        }
    }
    for (index, table) in next.iter_mut().enumerate() {
        reposition(
            table,
            positions.get(index).or_else(|| positions.last()).copied(),
        );
    }
    *old = next;
    Ok(())
}

fn update_item(table: &mut dyn TableLike, key: &str, value: &Json) -> Result<()> {
    if value.is_null() {
        if let Some(existing) = table.get(key).and_then(Item::as_table_like) {
            ensure!(
                existing.iter().all(|(key, _)| [
                    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"
                ]
                .contains(&key)),
                "cannot safely clear a table with unknown fields"
            );
        }
        table.remove(key);
        return Ok(());
    }
    if let Some(values) = value.as_array()
        && let Some(existing) = table.get_mut(key)
    {
        if let Some(array) = existing.as_array_mut() {
            return update_array(array, values);
        }
        if let Some(array) = existing.as_array_of_tables_mut() {
            return update_array_tables(array, values);
        }
    }
    if let Some(fields) = value.as_object()
        && let Some(existing) = table.get_mut(key).and_then(Item::as_table_like_mut)
    {
        for (name, value) in fields {
            update_item(existing, name, value)?;
        }
        return Ok(());
    }
    if let Some(existing) = table.get(key).and_then(Item::as_table_like) {
        ensure!(
            existing
                .iter()
                .all(|(key, _)| ["shape", "blinking"].contains(&key)),
            "cannot safely replace a table with unknown fields"
        );
    }
    let mut replacement = json_value(value)?;
    if let Some(existing) = table.get(key).and_then(Item::as_value) {
        *replacement.decor_mut() = existing.decor().clone();
    }
    if let Some(existing) = table.get_mut(key) {
        *existing = Item::Value(replacement);
    } else {
        table.insert(key, Item::Value(replacement));
    }
    Ok(())
}

fn patch_table(table: &mut dyn TableLike, keys: &[String], value: &Json) -> Result<()> {
    let key = keys.first().context("empty field path")?;
    if keys.len() == 1 {
        return update_item(table, key, value);
    }
    if !table.contains_key(key) {
        if value.is_null() {
            return Ok(());
        }
        // Inline tables can only contain values; a normal table can also hold
        // a nested inline table. This avoids dropping existing inline formatting.
        table.insert(key, Item::Value(Value::InlineTable(InlineTable::new())));
    }
    let nested = table
        .get_mut(key)
        .and_then(Item::as_table_like_mut)
        .with_context(|| {
            format!(
                "{} is not a table; cannot safely edit {}",
                key,
                keys.join(".")
            )
        })?;
    patch_table(nested, &keys[1..], value)
}
pub(crate) fn set_value(doc: &mut DocumentMut, keys: &[String], value: &Json) -> Result<()> {
    patch_table(doc.as_table_mut(), keys, value)
}

fn changes(old: &Json, new: &Json, path: Vec<String>, out: &mut Vec<(Vec<String>, Json)>) {
    if old == new {
        return;
    }
    if let (Some(old), Some(new)) = (old.as_object(), new.as_object()) {
        for (key, value) in new {
            let mut path = path.clone();
            path.push(key.clone());
            changes(old.get(key).unwrap_or(&Json::Null), value, path, out);
        }
    } else {
        out.push((path, new.clone()));
    }
}

fn get_json<'a>(value: &'a Json, keys: &[String]) -> &'a Json {
    let mut value = value;
    for key in keys {
        value = value.get(key).unwrap_or(&Json::Null);
    }
    value
}

fn actual_path(value: &toml::Value, keys: &[String]) -> Vec<String> {
    if keys.len() == 2
        && keys[0] == "general"
        && matches!(keys[1].as_str(), "import" | "live_config_reload")
        && value.get(&keys[1]).is_some()
    {
        return vec![keys[1].clone()];
    }
    if keys.len() == 3 && keys[0] == "colors" {
        let candidate = match (keys[1].as_str(), keys[2].as_str()) {
            ("cursor" | "vi_mode_cursor" | "selection", "text") => Some("foreground"),
            ("cursor" | "vi_mode_cursor", "cursor") => Some("background"),
            _ => None,
        };
        if let Some(canonical) = candidate {
            let mut alias = keys.to_vec();
            alias[2] = canonical.to_owned();
            if path_value(value, &alias).is_some() {
                return alias;
            }
        }
    }
    keys.to_vec()
}
fn choose_owner(
    graph: &ConfigGraph,
    keys: &[String],
    values: &BTreeMap<PathBuf, toml::Value>,
) -> PathBuf {
    if keys[0] == "general" && keys.get(1).is_some_and(|key| key == "import") {
        return graph.root_path.clone();
    }
    if keys[0] == "general"
        && keys.get(1).is_some_and(|key| key == "live_config_reload")
        && let Some(legacy) = graph.order.iter().rev().find(|path| {
            values
                .get(*path)
                .is_some_and(|v| v.get("live_config_reload").is_some())
        })
    {
        return if graph.path_read_only(legacy) {
            graph.root_path.clone()
        } else {
            legacy.clone()
        };
    }
    for path in graph.order.iter().rev() {
        if values
            .get(path)
            .and_then(|value| path_value(value, &actual_path(value, keys)))
            .is_some()
        {
            return if graph.path_read_only(path) {
                graph.root_path.clone()
            } else {
                path.clone()
            };
        }
    }
    // An existing scalar cursor style is itself the owner of its subfields.
    // Expand that representation rather than creating a lower-precedence
    // table in another file that cannot override it.
    if keys[0] == "cursor"
        && keys.len() > 2
        && keys
            .get(1)
            .is_some_and(|v| v == "style" || v == "vi_mode_style")
    {
        for path in graph.order.iter().rev() {
            if values
                .get(path)
                .and_then(|value| path_value(value, &keys[..2]))
                .is_some()
            {
                return if graph.path_read_only(path) {
                    graph.root_path.clone()
                } else {
                    path.clone()
                };
            }
        }
    }
    if keys[0] == "general" {
        return graph.root_path.clone();
    }
    let base_owned = matches!(
        keys[0].as_str(),
        "scrolling" | "cursor" | "selection" | "mouse" | "keyboard"
    ) || (keys[0] == "font"
        && keys.get(1).is_some_and(|v| v == "builtin_box_drawing"));
    let candidate = if base_owned {
        &graph.base_path
    } else {
        &graph.active_theme_path
    };
    candidate
        .as_ref()
        .filter(|path| !graph.path_read_only(path))
        .cloned()
        .unwrap_or_else(|| graph.root_path.clone())
}

// Alacritty concatenates binding arrays in import evaluation order. An
// editor-side array is thus a flattened view over potentially several files.
// Preserve matched/edited rows in their source files, and refuse a reorder
// across a file boundary rather than silently migrate user-owned shortcuts.
fn binding_partitions(
    graph: &ConfigGraph,
    keys: &[String],
    values: &BTreeMap<PathBuf, toml::Value>,
    intended: &Json,
) -> Result<Vec<(PathBuf, Json)>> {
    let new = intended.as_array().context("bindings must be an array")?;
    ensure!(
        new.len() <= 4096,
        "too many bindings to edit safely in one draft"
    );
    let mouse = keys[0] == "mouse";
    let trigger = if mouse { "mouse" } else { "key" };
    let default_owner = choose_owner(graph, keys, values);
    let mut groups = Vec::<(PathBuf, Vec<Json>, bool)>::new();
    let mut old = Vec::<(usize, Json)>::new();
    for path in &graph.order {
        let raw = values.get(path).and_then(|value| path_value(value, keys));
        let rows = match raw {
            Some(value) => serde_json::to_value(value)?
                .as_array()
                .cloned()
                .context("binding file has a non-array value")?,
            None => Vec::new(),
        };
        let occurrences = graph
            .order
            .iter()
            .filter(|candidate| *candidate == path)
            .count();
        ensure!(
            occurrences == 1 || rows.is_empty(),
            "bindings in a repeated import cannot be edited safely; resolve repeated import first: {}",
            path.display()
        );
        if occurrences != 1 {
            continue;
        }
        if raw.is_none()
            && path != &default_owner
            && path != &graph.root_path
            && graph.base_path.as_ref() != Some(path)
        {
            continue;
        }
        let index = groups.len();
        old.extend(rows.iter().cloned().map(|row| (index, row)));
        groups.push((path.clone(), rows, !graph.path_read_only(path)));
    }
    if groups.is_empty() {
        groups.push((
            graph.root_path.clone(),
            Vec::new(),
            !graph.path_read_only(&graph.root_path),
        ));
    }
    let baseline = if mouse {
        serde_json::to_value(&graph.baseline.mouse.bindings)?
    } else {
        serde_json::to_value(&graph.baseline.keyboard.bindings)?
    };
    ensure!(
        baseline
            .as_array()
            .is_some_and(|rows| rows.len() == old.len()
                && rows
                    .iter()
                    .zip(old.iter())
                    .all(|(row, (_, prior))| row == prior)),
        "binding ownership could not be resolved safely"
    );
    // Identical duplicate declarations spanning distinct files cannot be
    // individually identified from the flattened DTO if their count changes.
    for (owner, row) in &old {
        let duplicate = old
            .iter()
            .any(|(other, value)| other != owner && value == row);
        if duplicate {
            let old_count = old.iter().filter(|(_, value)| value == row).count();
            let new_count = new.iter().filter(|value| *value == row).count();
            ensure!(
                old_count == new_count,
                "identical bindings in multiple imports cannot be individually removed or edited; choose their owning file"
            );
        }
    }
    let mut used = vec![false; old.len()];
    let mut owner = vec![None::<usize>; new.len()];
    for (index, row) in new.iter().enumerate() {
        if let Some(position) = old
            .iter()
            .enumerate()
            .position(|(i, (_, value))| !used[i] && value == row)
        {
            used[position] = true;
            owner[index] = Some(old[position].0);
        }
    }
    // An edited action or chars event usually retains the key/mouse; match a
    // unique remaining trigger and optional modifiers/mode before guessing
    // from the neighbouring source group.
    for (index, row) in new.iter().enumerate() {
        if owner[index].is_some() {
            continue;
        }
        let candidates = old
            .iter()
            .enumerate()
            .filter(|(i, (_, value))| !used[*i] && row.get(trigger) == value.get(trigger))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let exact_mods = candidates
            .iter()
            .copied()
            .filter(|i| {
                row.get("mods") == old[*i].1.get("mods") && row.get("mode") == old[*i].1.get("mode")
            })
            .collect::<Vec<_>>();
        let matched = if exact_mods.len() == 1 {
            Some(exact_mods[0])
        } else if candidates.len() == 1 {
            Some(candidates[0])
        } else {
            None
        };
        if let Some(i) = matched {
            used[i] = true;
            owner[index] = Some(old[i].0);
        }
    }
    let known = owner.iter().copied().flatten().collect::<Vec<_>>();
    ensure!(
        known.windows(2).all(|pair| pair[0] <= pair[1]),
        "cannot reorder existing binding rows across import file boundaries; reorder within their owning file"
    );
    for index in 0..new.len() {
        if owner[index].is_some() {
            continue;
        }
        let left = owner[..index].iter().rev().copied().flatten().next();
        let right = owner[index + 1..].iter().copied().flatten().next();
        let from = left.unwrap_or(0);
        let to = right.unwrap_or(groups.len() - 1);
        ensure!(from <= to, "ambiguous binding order across imported files");
        let available = old
            .iter()
            .enumerate()
            .filter(|(i, (source, _))| !used[*i] && *source >= from && *source <= to)
            .map(|(i, (source, _))| (i, *source))
            .collect::<Vec<_>>();
        if let Some(&(candidate, source)) = available.first() {
            ensure!(
                available.iter().all(|(_, other)| *other == source),
                "ambiguous edited binding owner across multiple imports; edit rows from one source at a time"
            );
            used[candidate] = true;
            owner[index] = Some(source);
        } else {
            // New row: prefer adjacent file, then explicitly assigned base or
            // root. Do not write to a protected import to insert a new binding.
            let default = groups
                .iter()
                .position(|(path, _, writable)| path == &default_owner && *writable);
            let preferred = right
                .into_iter()
                .chain(left)
                .chain(default)
                .chain((from..=to).rev())
                .find(|candidate| groups[*candidate].2 && *candidate >= from && *candidate <= to)
                .context("no writable binding file in the requested order")?;
            owner[index] = Some(preferred);
        }
    }
    let mut next = vec![Vec::<Json>::new(); groups.len()];
    for (index, row) in new.iter().enumerate() {
        next[owner[index].context("could not determine binding owner")?].push(row.clone());
    }
    let mut writes = Vec::new();
    for (index, (path, previous, writable)) in groups.into_iter().enumerate() {
        let desired = std::mem::take(&mut next[index]);
        if desired != previous {
            ensure!(
                writable,
                "cannot edit bindings in read-only import {}",
                path.display()
            );
            writes.push((path, Json::Array(desired)));
        }
    }
    Ok(writes)
}

pub(super) fn patch_draft(graph: &ConfigGraph) -> Result<Documents> {
    let mut staged = graph.staged.clone();
    let old = serde_json::to_value(&graph.baseline)?;
    let new = serde_json::to_value(&graph.merged)?;
    let mut paths = Vec::new();
    changes(&old, &new, Vec::new(), &mut paths);
    let mut docs = BTreeMap::<PathBuf, DocumentMut>::new();
    let mut vals = BTreeMap::new();
    for path in &graph.order {
        if let Some(raw) = graph.working(path)? {
            vals.insert(path.clone(), parse(&raw, path)?);
        }
    }
    for (mut path, mut value) in paths {
        if path.len() == 2
            && matches!(path[0].as_str(), "keyboard" | "mouse")
            && path[1] == "bindings"
        {
            for (owner, bindings) in binding_partitions(graph, &path, &vals, &value)? {
                if !docs.contains_key(&owner) {
                    let raw = graph.working(&owner)?.unwrap_or_default();
                    docs.insert(
                        owner.clone(),
                        raw.parse()
                            .with_context(|| format!("cannot edit {}", owner.display()))?,
                    );
                }
                set_value(
                    docs.get_mut(&owner).expect("just inserted"),
                    &path,
                    &bindings,
                )?;
            }
            continue;
        }
        let owner = choose_owner(graph, &path, &vals);
        ensure!(
            !graph.path_read_only(&owner),
            "read-only configuration: {}",
            owner.display()
        );
        if matches!(path.first().map(String::as_str), Some("cursor"))
            && path
                .get(1)
                .is_some_and(|key| key == "style" || key == "vi_mode_style")
        {
            // Native cursor style may be a scalar or inline/standard table.
            // If scalar expansion is needed, write the whole supported style.
            if path.len() > 2
                && graph
                    .order
                    .iter()
                    .rev()
                    .find_map(|owner| vals.get(owner).and_then(|v| path_value(v, &path[..2])))
                    .is_some_and(|v| !v.is_table())
            {
                path.truncate(2);
                value = get_json(&new, &path).clone();
            }
        }
        if !docs.contains_key(&owner) {
            let raw = graph.working(&owner)?.unwrap_or_default();
            docs.insert(
                owner.clone(),
                raw.parse()
                    .with_context(|| format!("cannot edit {}", owner.display()))?,
            );
        }
        let doc = docs.get_mut(&owner).expect("just inserted");
        if path.len() == 2
            && path[0] == "general"
            && path[1] == "live_config_reload"
            && vals.values().any(|v| v.get("live_config_reload").is_some())
        {
            path = vec!["live_config_reload".to_owned()];
        } else if let Some(raw) = vals.get(&owner) {
            path = actual_path(raw, &path);
        }
        set_value(doc, &path, &value)?;
    }
    for (path, doc) in docs {
        staged.insert(path, Some(doc.to_string()));
    }
    Ok(staged)
}

#[derive(Serialize, Deserialize)]
struct Backup {
    root: PathBuf,
    files: Vec<BackupFile>,
}
#[derive(Serialize, Deserialize)]
struct BackupFile {
    path: PathBuf,
    previous: Option<String>,
}
fn backup_dir(graph: &ConfigGraph) -> PathBuf {
    graph.root_dir().join(".alacritty-config-ui-backups")
}

pub fn backups(graph: &ConfigGraph) -> Vec<String> {
    let mut files = Vec::new();
    let Ok(entries) = fs::read_dir(backup_dir(graph)) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|v| v == "json")
            && let Ok(raw) = fs::read_to_string(&path)
            && serde_json::from_str::<Backup>(&raw).is_ok_and(|b| {
                b.root == graph.root_path
                    && !b.files.iter().any(|entry| {
                        entry.previous.is_some()
                            && entry
                                .path
                                .components()
                                .any(|part| part.as_os_str() == ".alacritty-config-ui-auto")
                            && entry
                                .path
                                .file_name()
                                .is_some_and(|name| name == "light.toml" || name == "dark.toml")
                    })
            })
        {
            files.push(path.to_string_lossy().into_owned());
        }
    }
    files.sort_unstable_by(|a, b| b.cmp(a));
    files
}

fn make_file(path: &Path, contents: &str, permissions: Option<fs::Permissions>) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .with_context(|| format!("failed to stage {}", path.display()))?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    Ok(())
}

fn unique_path(parent: &Path, label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    parent.join(format!(".{label}-{}-{stamp}", std::process::id()))
}

struct TempPaths(Vec<PathBuf>);
impl Drop for TempPaths {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

fn ensure_unchanged(originals: &Documents) -> Result<()> {
    for (path, raw) in originals {
        let current = disk_read(path)?;
        ensure!(
            &current == raw,
            "configuration changed on disk: {}. Reload or compare before saving.",
            path.display()
        );
    }
    Ok(())
}

pub(super) fn transaction(
    graph: &ConfigGraph,
    originals: &Documents,
    outputs: &Documents,
) -> Result<()> {
    graph.verify_aliases()?;
    ensure_unchanged(originals)?;
    for path in originals.keys() {
        if let Some(expected) = graph.identities.get(path) {
            ensure!(
                &super::root_identity(path)? == expected,
                "configuration file identity changed; reload before continuing"
            );
        }
    }
    let mut changes = outputs
        .iter()
        .filter(|(path, next)| originals.get(*path) != Some(*next))
        .collect::<Vec<_>>();
    if changes.is_empty() {
        return Ok(());
    }
    // Imports are installed before the root switches the active import list.
    changes.sort_by_key(|(path, _)| graph.order.iter().position(|p| p == *path).unwrap_or(0));
    let mut temp = TempPaths(Vec::new());
    let mut prepared = Vec::new();
    for (path, value) in changes {
        ensure!(
            !graph.path_read_only(path),
            "read-only configuration: {}",
            path.display()
        );
        let parent = path
            .parent()
            .context("configuration has no parent directory")?;
        fs::create_dir_all(parent)?;
        super::revision::writable_identity(path)?;
        let meta = fs::metadata(path).ok().map(|m| m.permissions());
        let raw = value
            .as_ref()
            .context("configuration deletion is not supported")?;
        let staging = unique_path(parent, "alacritty-config-ui-stage");
        temp.0.push(staging.clone());
        make_file(&staging, raw, meta.clone())?;
        let rollback = if let Some(Some(previous)) = originals.get(path) {
            let rollback = unique_path(parent, "alacritty-config-ui-rollback");
            temp.0.push(rollback.clone());
            make_file(&rollback, previous, meta)?;
            Some(rollback)
        } else {
            None
        };
        prepared.push((path.clone(), staging, rollback));
    }
    // Write recovery manifest privately before changing a single configuration.
    let dir = backup_dir(graph);
    fs::create_dir_all(&dir)?;
    ensure!(
        super::normalized(&dir)? == dir,
        "backup directory cannot be a symbolic link"
    );
    let manifest = Backup {
        root: graph.root_path.clone(),
        files: prepared
            .iter()
            .map(|(path, _, _)| BackupFile {
                path: path.clone(),
                previous: originals.get(path).cloned().flatten(),
            })
            .collect(),
    };
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let backup = dir.join(format!("{stamp}.json"));
    make_file(&backup, &serde_json::to_string(&manifest)?, None)?;
    if let Err(err) = ensure_unchanged(originals) {
        let _ = fs::remove_file(&backup);
        return Err(err);
    }
    let mut completed = 0;
    while completed < prepared.len() {
        let (path, staging, _) = &prepared[completed];
        // detect changes during commit for the target not yet replaced
        let result = (|| -> Result<()> {
            graph.verify_aliases()?;
            ensure!(
                disk_read(path)? == originals.get(path).cloned().flatten(),
                "configuration changed on disk: {}",
                path.display()
            );
            super::revision::writable_identity(path)?;
            if let Some(expected) = graph.identities.get(path) {
                ensure!(
                    &super::root_identity(path)? == expected,
                    "configuration target identity changed"
                );
            }
            if originals.get(path).is_some_and(Option::is_none) {
                // Atomic no-clobber creation: a concurrent file must never be overwritten.
                fs::hard_link(staging, path).with_context(|| {
                    format!("failed to install new configuration {}", path.display())
                })?;
                let _ = fs::remove_file(staging);
                Ok(())
            } else {
                fs::rename(staging, path)
                    .with_context(|| format!("failed to replace {}", path.display()))
            }
        })();
        if let Err(error) = result {
            let mut failures = Vec::new();
            for (path, _, rollback) in prepared[..completed].iter().rev() {
                if disk_read(path).ok().as_ref() != outputs.get(path)
                    || super::revision::writable_identity(path).is_err()
                {
                    failures.push(format!(
                        "{} changed during rollback; preserve external edit",
                        path.display()
                    ));
                    continue;
                }
                if let Err(err) = match rollback {
                    Some(rollback) => fs::rename(rollback, path),
                    None => fs::remove_file(path),
                } {
                    failures.push(format!("{}: {err}", path.display()));
                }
            }
            if failures.is_empty() {
                let _ = fs::remove_file(&backup);
            } else {
                bail!(
                    "{error}; rollback incomplete: {}. Recover from {}",
                    failures.join("; "),
                    backup.display()
                );
            }
            return Err(error);
        }
        completed += 1;
    }
    Ok(())
}

pub fn restore(graph: &mut ConfigGraph, path: &Path) -> Result<()> {
    ensure!(!graph.read_only, "configuration is read-only");
    ensure!(
        graph.backups().iter().any(|known| Path::new(known) == path),
        "unknown backup"
    );
    let manifest: Backup = serde_json::from_str(&fs::read_to_string(path)?)?;
    ensure!(
        manifest.root == graph.root_path,
        "backup belongs to another configuration"
    );
    let mut next = graph.clone();
    next.staged.clear();
    for entry in manifest.files {
        // If the file was created in the previous save, restoring the previous
        // root/import leaves it disconnected; don't silently delete user files.
        if let Some(raw) = entry.previous {
            ensure!(
                !graph.path_read_only(&entry.path),
                "cannot restore read-only file: {}",
                entry.path.display()
            );
            next.staged.insert(entry.path.clone(), Some(raw));
            if !next.originals.contains_key(&entry.path) {
                next.originals
                    .insert(entry.path.clone(), disk_read(&entry.path)?);
            }
        }
    }
    ensure!(
        !next.staged.is_empty(),
        "no previous configuration to restore"
    );
    next.refresh()?;
    ensure!(
        next.staged
            .keys()
            .all(|path| graph.order.contains(path) || next.order.contains(path)),
        "backup references a file outside the current or restored configuration graph"
    );
    next.merged = next.baseline.clone();
    next.dirty = true;
    next.draft_counter = graph.draft_counter.wrapping_add(1);
    *graph = next;
    Ok(())
}

pub fn save(graph: &mut ConfigGraph) -> Result<()> {
    ensure!(
        !graph.read_only,
        "configuration is read-only; create a user copy first"
    );
    graph.verify_revision(&graph.revision())?;
    ensure!(
        graph.references.iter().all(|r| matches!(
            r.status,
            super::ImportStatus::Loaded | super::ImportStatus::Missing
        )),
        "configuration contains incomplete imports; resolve in Doctor before saving"
    );
    graph.validate(&graph.merged)?;
    let outputs = patch_draft(graph)?;
    if outputs.is_empty() {
        graph.dirty = false;
        return Ok(());
    }
    // Dry-run parsing against exact candidate bytes BEFORE writing anything.
    let mut originals = graph.originals.clone();
    for path in outputs.keys() {
        if !originals.contains_key(path) {
            originals.insert(path.clone(), disk_read(path)?);
        }
    }
    let expected = collect(&graph.root_path, &outputs, originals.clone())?;
    ensure!(
        graph
            .shared_sources
            .iter()
            .all(|p| expected.order.contains(p)),
        "shared baseline cannot be removed or rebound"
    );
    let intended = serde_json::to_value(&graph.merged)?;
    let effective = serde_json::to_value(&expected.merged)?;
    let mut differences = Vec::new();
    changes(&intended, &effective, Vec::new(), &mut differences);
    // Clearing an optional value can naturally reveal an inherited value.
    // Any other discrepancy would mean the apparent successful edit was lost.
    ensure!(
        differences
            .iter()
            .all(|(path, _)| get_json(&intended, path).is_null()),
        "saving would not produce the requested configuration: {}",
        differences
            .iter()
            .map(|(p, _)| p.join("."))
            .collect::<Vec<_>>()
            .join(", ")
    );
    transaction(graph, &originals, &outputs)?;
    let mut loaded = ConfigGraph::load(&graph.requested_root)?;
    loaded.protected = graph.protected.clone();
    loaded.protect_shared_files(graph.shared_sources.iter().cloned())?;
    ensure!(
        loaded.merged == expected.merged,
        "configuration changed during save; reload before continuing"
    );
    *graph = loaded;
    Ok(())
}
