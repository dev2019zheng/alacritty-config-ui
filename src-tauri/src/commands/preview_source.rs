//! Shared native source adapter. Do not hold the writer/graph/Auto locks while
//! calling this function. It performs no mutations and creates no files.

use anyhow::{Context, Result, ensure};
use tauri::AppHandle;

use crate::{
    auto_theme::AutoThemeState,
    preview_source::{
        ExtraSource, FrozenSource, PreviewSource, SourceRequest, capture_builtin, capture_graph,
    },
    state::AppState,
    theme_catalog::ThemeCatalog,
};

pub fn capture_source(
    _app: &AppHandle,
    state: &AppState,
    automatic: &AutoThemeState,
    request: &SourceRequest,
) -> Result<FrozenSource> {
    capture_selected_source(state, automatic, request)
}

fn capture_selected_source(
    state: &AppState,
    automatic: &AutoThemeState,
    request: &SourceRequest,
) -> Result<FrozenSource> {
    let _writer = state.write_guard().map_err(anyhow::Error::msg)?;
    let graph_guard = state
        .graph
        .lock()
        .map_err(|_| anyhow::anyhow!("configuration unavailable"))?;
    let binding = state.selected_binding().map_err(anyhow::Error::msg)?;
    let profile = binding.as_ref().map(|p| p.profile_id.as_str());
    ensure!(
        request.profile_id.as_deref() == profile,
        "preview profile changed; prepare a new plan"
    );
    if matches!(&request.source, PreviewSource::Builtin) {
        ensure!(
            graph_guard.is_none(),
            "built-in preview requires virtual Default"
        );
        crate::profiles::verify_builtin_preview(
            binding.as_ref().context("Default is not selected")?,
        )?;
        return capture_builtin(request);
    }
    let graph = graph_guard
        .as_ref()
        .context("configuration has not been loaded")?;
    crate::commands::config::verify_active_binding(state, graph)?;
    // Fail before reading an unrelated resource on a stale request.
    graph.verify_revision(
        request
            .revision
            .as_ref()
            .context("missing preview configuration revision")?,
    )?;
    let extra = match &request.source {
        PreviewSource::ThemeTrial { path } => ExtraSource::Theme(ThemeCatalog::preview_candidate(
            &graph.config_dir(),
            state.runtime_paths.resource_dir.as_deref(),
            path,
        )?),
        PreviewSource::AutoSlot { slot, draft_colors } => {
            ExtraSource::Auto(automatic.preview_slot(
                graph,
                profile.context("automatic slots require a registered profile")?,
                *slot,
                draft_colors.is_some(),
            )?)
        }
        _ => ExtraSource::None,
    };
    capture_graph(graph, request, profile, extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_graph::ConfigGraph;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn adapter_captures_actual_selected_transient_graph_and_checks_revision() {
        let temp = TempDir::new().unwrap();
        let dir = fs::canonicalize(temp.path()).unwrap();
        let root = dir.join("root.toml");
        fs::write(&root, "[font]\nsize=13\n").unwrap();
        let graph = ConfigGraph::load(&root).unwrap();
        let state = AppState::default();
        let automatic = AutoThemeState::new(dir.join("no-auto-state"));
        let mut request = SourceRequest {
            source: PreviewSource::Draft,
            revision: Some(graph.revision()),
            profile_id: None,
            editor_generation: 2,
        };
        *state.graph.lock().unwrap() = Some(graph);
        let frozen = capture_selected_source(&state, &automatic, &request).unwrap();
        assert_eq!(frozen.visual.font.size, 13.);
        assert!(!dir.join("no-auto-state").exists());
        request.profile_id = Some("unselected".into());
        assert!(capture_selected_source(&state, &automatic, &request).is_err());
        request.profile_id = None;
        fs::write(&root, "[font]\nsize=17\n").unwrap();
        assert!(capture_selected_source(&state, &automatic, &request).is_err());
        assert_eq!(fs::read_to_string(root).unwrap(), "[font]\nsize=17\n");
    }
}
