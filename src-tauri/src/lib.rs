pub mod auto_theme;
pub mod commands;
pub mod config_graph;
pub mod config_types;
pub mod doctor;
pub mod dto;
pub mod font_doctor;
pub mod native_preview;
pub mod preview_source;
pub mod profiles;
pub mod state;
pub mod theme_catalog;

use tauri::Manager;

#[tauri::command]
fn set_editor_activity(
    busy: bool,
    state: tauri::State<'_, state::AppState>,
) -> Result<Option<dto::ConfigStateDto>, String> {
    state.set_editor_busy(busy)?;
    if !busy {
        return Ok(None);
    }
    // A watcher may have committed immediately before the edit gate was
    // acquired. Return the actual native snapshot before the first local edit.
    let graph = state
        .graph
        .lock()
        .map_err(|_| "configuration state unavailable".to_owned())?;
    Ok(graph.as_ref().map(dto::ConfigStateDto::from_graph))
}

/// Called only after the UI has resolved its dirty/close confirmation.
#[tauri::command]
fn hide_to_tray(
    app: tauri::AppHandle,
    state: tauri::State<'_, state::AppState>,
) -> Result<bool, String> {
    if !auto_theme::allow_close_to_tray(&app) {
        return Ok(false);
    }
    {
        let _writer = state.write_guard()?;
        let graph = state
            .graph
            .lock()
            .map_err(|_| "configuration state unavailable".to_owned())?;
        if state.editor_busy() || graph.as_ref().is_some_and(|g| g.dirty) {
            return Ok(false);
        }
    }
    if let Some(previews) = app.try_state::<native_preview::PreviewManager>() {
        previews.close_all_owned()?;
    }
    if let Some(window) = app.get_webview_window("main") {
        window.hide().map_err(|e| e.to_string())?;
        return Ok(true);
    }
    Ok(false)
}
#[tauri::command]
fn quit_application(app: tauri::AppHandle) {
    if let Some(previews) = app.try_state::<native_preview::PreviewManager>() {
        let _ = previews.close_all_owned();
    }
    app.exit(0);
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("io.github.dev2019zheng.alacritty-config-ui.auto-theme")
                .arg("--auto-theme-login")
                .build(),
        )
        .setup(|app| {
            let resource_dir = app.path().resource_dir().ok();
            let app_data_dir = app.path().app_local_data_dir()?;
            let state = state::AppState::new_with_lock(
                state::RuntimePaths { resource_dir },
                app_data_dir.clone(),
            )
            .map_err(std::io::Error::other)?;
            let _ = app.manage(state);
            let _ = app.manage(native_preview::PreviewManager::new());
            let _ = app.manage(font_doctor::FontDoctorState::default());
            let _ = app.manage(auto_theme::AutoThemeState::new(app.path().app_data_dir()?));
            auto_theme::restore_background(app.handle());
            auto_theme::spawn_monitor(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_editor_activity,
            hide_to_tray,
            quit_application,
            profiles::list_profiles,
            profiles::resolve_profile_for_path,
            profiles::recover_profile_registry,
            profiles::select_profile,
            profiles::create_default_profile,
            profiles::register_profile,
            profiles::rename_profile,
            profiles::remove_profile,
            profiles::relocate_profile,
            profiles::create_profile,
            profiles::duplicate_profile,
            profiles::export_profile,
            profiles::import_profile,
            profiles::profile_shells,
            profiles::update_profile_launch_settings,
            profiles::prepare_profile_launch,
            profiles::launch_profile,
            commands::doctor::doctor_scan,
            commands::doctor::doctor_validate_report,
            commands::doctor::doctor_cancel,
            commands::doctor::doctor_prepare_fix,
            commands::doctor::doctor_apply_fix,
            commands::doctor::doctor_discard_fix,
            commands::doctor::doctor_prepare_migration,
            commands::doctor::doctor_save_migration,
            commands::doctor::doctor_discard_migration,
            auto_theme::auto_status,
            auto_theme::auto_plan,
            auto_theme::auto_cancel,
            auto_theme::auto_confirm,
            auto_theme::auto_pause,
            auto_theme::auto_resume,
            auto_theme::background::auto_set_background,
            commands::catalog::list_themes,
            commands::config::apply_theme_entry,
            commands::config::load_config,
            commands::config::load_default_config,
            commands::config::reload_config,
            commands::config::save_config,
            commands::config::set_base_import,
            commands::config::set_theme_import,
            commands::config::update_config,
            commands::config::create_config,
            commands::config::copy_to_user,
            commands::config::restore_backup,
            commands::config::list_theme_diagnostics,
            commands::fonts::list_system_fonts,
            commands::fonts::list_system_font_faces,
            commands::runtime::detect_runtime,
            commands::runtime::list_runtime_sockets,
            commands::runtime::get_runtime_config,
            native_preview::native_preview_prepare,
            native_preview::native_preview_start,
            native_preview::native_preview_cancel,
            native_preview::native_preview_status,
            native_preview::native_preview_close,
            native_preview::native_preview_close_all,
            native_preview::native_preview_observe,
            font_doctor::font_doctor_check,
            font_doctor::font_doctor_cancel,
            font_doctor::font_doctor_validate,
            font_doctor::font_doctor_adopt,
            font_doctor::font_doctor_undo,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Tauri application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit)
                && let Some(previews) = app.try_state::<native_preview::PreviewManager>()
            {
                let _ = previews.close_all_owned();
            }
        });
}
