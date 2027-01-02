use std::{fs, path::Path, sync::MutexGuard};

use tauri::{AppHandle, State};

use crate::{
    config_graph::ConfigGraph,
    config_types::EditorConfig,
    dto::{ConfigStateDto, ThemeEntryDto},
    state::AppState,
    theme_catalog::ThemeCatalog,
};

fn graph_guard<'a>(
    state: &'a State<'_, AppState>,
) -> Result<MutexGuard<'a, Option<ConfigGraph>>, String> {
    state
        .graph
        .lock()
        .map_err(|_| "failed to lock application state".to_owned())
}

pub(crate) fn verify_active_binding(state: &AppState, graph: &ConfigGraph) -> anyhow::Result<()> {
    if let Some(binding) = state.selected_binding().map_err(anyhow::Error::msg)? {
        crate::profiles::verify_binding(&binding, graph)?;
    }
    Ok(())
}

fn ensure_unregistered_target(app: &AppHandle, path: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        crate::profiles::binding_for_path(app, path)?.is_none(),
        "this path belongs to a registered profile or Default; open or create it through Profiles"
    );
    Ok(())
}

fn with_graph(
    state: &State<'_, AppState>,
    action: impl FnOnce(&mut ConfigGraph) -> anyhow::Result<()>,
) -> Result<ConfigStateDto, String> {
    let _writer = state.write_guard()?;
    let mut guard = graph_guard(state)?;
    let graph = guard
        .as_mut()
        .ok_or("configuration has not been loaded yet")?;
    verify_active_binding(state, graph).map_err(|err| format!("{err:#}"))?;
    action(graph).map_err(|err| format!("{err:#}"))?;
    Ok(ConfigStateDto::from_graph(graph))
}

pub(crate) fn protect_catalog(
    graph: &mut ConfigGraph,
    state: &State<'_, AppState>,
) -> anyhow::Result<()> {
    let catalog = ThemeCatalog::load(
        &graph.config_dir(),
        state.runtime_paths.resource_dir.as_deref(),
    )?;
    graph.protect_presets(
        catalog
            .entries
            .into_iter()
            .filter(|entry| entry.source.is_preset())
            .map(|entry| entry.path),
    )?;
    Ok(())
}

#[tauri::command]
pub fn load_default_config(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    let _writer = state.write_guard()?;
    let mut graph = ConfigGraph::load_default().map_err(|err| format!("{err:#}"))?;
    protect_catalog(&mut graph, &state).map_err(|err| format!("{err:#}"))?;
    let binding = crate::profiles::binding_for_path(&app, &graph.root_path)
        .map_err(|e| e.to_string())?
        .ok_or("native Default discovery changed; select Default again")?;
    if binding.profile_id != "system-default" {
        return Err("native Default discovery changed; select Default again".into());
    }
    crate::profiles::verify_binding(&binding, &graph).map_err(|e| e.to_string())?;
    let dto = ConfigStateDto::from_graph(&graph);
    let mut guard = graph_guard(&state)?;
    state.set_selected_binding(Some(binding))?;
    *guard = Some(graph);
    Ok(dto)
}
#[tauri::command]
pub fn load_config(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    let _writer = state.write_guard()?;
    ensure_unregistered_target(&app, Path::new(&path)).map_err(|e| e.to_string())?;
    let mut graph = ConfigGraph::load(path).map_err(|err| format!("{err:#}"))?;
    protect_catalog(&mut graph, &state).map_err(|err| format!("{err:#}"))?;
    let dto = ConfigStateDto::from_graph(&graph);
    let mut guard = graph_guard(&state)?;
    state.set_selected_binding(None)?;
    *guard = Some(graph);
    Ok(dto)
}
#[tauri::command]
pub fn create_config(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    let _writer = state.write_guard()?;
    ensure_unregistered_target(&app, Path::new(&path)).map_err(|e| e.to_string())?;
    let graph = ConfigGraph::create(path).map_err(|err| format!("{err:#}"))?;
    let dto = ConfigStateDto::from_graph(&graph);
    let mut guard = graph_guard(&state)?;
    state.set_selected_binding(None)?;
    *guard = Some(graph);
    Ok(dto)
}
#[tauri::command]
pub fn copy_to_user(
    app: AppHandle,
    path: String,
    merged: Option<EditorConfig>,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    let _writer = state.write_guard()?;
    ensure_unregistered_target(&app, Path::new(&path)).map_err(|e| e.to_string())?;
    let mut guard = graph_guard(&state)?;
    let graph = guard
        .as_ref()
        .ok_or("configuration has not been loaded yet")?;
    // Copy is an explicit rescue operation even if the old registered binding
    // is stale. Draft bytes stay in memory; the new destination is independent.
    let mut next = graph.clone();
    if let Some(merged) = merged
        && merged != next.merged
    {
        next.update(merged).map_err(|e| e.to_string())?;
    }
    next.copy_to_user(path).map_err(|e| e.to_string())?;
    let dto = ConfigStateDto::from_graph(&next);
    state.set_selected_binding(None)?;
    *guard = Some(next);
    Ok(dto)
}
#[tauri::command]
pub fn restore_backup(
    app: AppHandle,
    backup_path: String,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    with_graph(&state, |graph| {
        crate::auto_theme::guard_manual_theme(&app, graph)?;
        graph.restore_backup(backup_path)
    })
}
#[tauri::command]
pub fn reload_config(state: State<'_, AppState>) -> Result<ConfigStateDto, String> {
    with_graph(&state, |graph| {
        graph.reload()?;
        protect_catalog(graph, &state)
    })
}
#[tauri::command]
pub fn save_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    with_graph(&state, |graph| {
        let catalog = ThemeCatalog::load(
            &graph.config_dir(),
            state.runtime_paths.resource_dir.as_deref(),
        )?;
        graph.protect_presets(
            catalog
                .entries
                .into_iter()
                .filter(|entry| entry.source.is_preset())
                .map(|entry| entry.path),
        )?;
        graph.save()?;
        crate::auto_theme::accept_editor_save(&app, graph);
        Ok(())
    })
}
#[tauri::command]
pub fn update_config(
    app: AppHandle,
    merged: EditorConfig,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    with_graph(&state, |graph| {
        crate::auto_theme::guard_editor_update(&app, graph, &merged)?;
        graph.update(merged)
    })
}
#[tauri::command]
pub fn set_base_import(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    with_graph(&state, |graph| {
        crate::auto_theme::guard_manual_theme(&app, graph)?;
        graph.set_base(path)
    })
}
#[tauri::command]
pub fn set_theme_import(
    app: AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    with_graph(&state, |graph| {
        crate::auto_theme::guard_manual_theme(&app, graph)?;
        let catalog = ThemeCatalog::load(
            &graph.config_dir(),
            state.runtime_paths.resource_dir.as_deref(),
        )?;
        let normalized = fs::canonicalize(&path).ok();
        if let Some(preset) = catalog
            .entries
            .iter()
            .find(|entry| entry.source.is_preset() && normalized.as_ref() == Some(&entry.path))
        {
            let raw = fs::read_to_string(&preset.path)?;
            let target = catalog.suggested_custom_path(&graph.config_dir(), &preset.name);
            return graph.stage_theme(target, &raw, true);
        }
        graph.set_theme(path)
    })
}
#[tauri::command]
pub fn apply_theme_entry(
    app: AppHandle,
    entry: ThemeEntryDto,
    custom_name: Option<String>,
    state: State<'_, AppState>,
) -> Result<ConfigStateDto, String> {
    with_graph(&state, |graph| {
        crate::auto_theme::guard_manual_theme(&app, graph)?;
        // Resolve against the current native catalog; never trust a frontend
        // path/fragment/source to authorize overwriting arbitrary files.
        let catalog = ThemeCatalog::load(
            &graph.config_dir(),
            state.runtime_paths.resource_dir.as_deref(),
        )?;
        let source = catalog
            .entries
            .iter()
            .find(|candidate| {
                candidate.path == std::path::Path::new(&entry.path)
                    && crate::dto::ThemeSourceDto::from(&candidate.source) == entry.source
            })
            .ok_or_else(|| anyhow::anyhow!("theme no longer exists in the current catalog"))?;
        let raw = fs::read_to_string(&source.path)?;
        let target = if source.source.is_preset() {
            let name = custom_name.as_deref().unwrap_or(&source.name).trim();
            anyhow::ensure!(!name.is_empty(), "enter a custom theme name");
            catalog.suggested_custom_path(&graph.config_dir(), name)
        } else {
            source.path.clone()
        };
        graph.stage_theme(target, &raw, source.source.is_preset())
    })
}

#[tauri::command]
pub fn list_theme_diagnostics(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let guard = graph_guard(&state)?;
    let graph = guard
        .as_ref()
        .ok_or("configuration has not been loaded yet")?;
    let catalog = ThemeCatalog::load(
        &graph.config_dir(),
        state.runtime_paths.resource_dir.as_deref(),
    )
    .map_err(|err| format!("{err:#}"))?;
    Ok(catalog.warnings)
}
