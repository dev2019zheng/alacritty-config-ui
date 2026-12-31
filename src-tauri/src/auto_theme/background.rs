//! User-authorized background lifecycle, via Tauri's published tray/autostart
//! APIs. A Linux desktop without a registered tray host cannot hide the window.
use super::login;
use super::{AutoStatus, AutoThemeState, Inner, actual_root, public_error, status, system};
use crate::state::AppState;
use anyhow::{Context, Result, ensure};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};

const TRAY_ID: &str = "automatic-theme-tray";

#[cfg(target_os = "linux")]
fn visible_tray_host() -> bool {
    use gio::glib::variant::ToVariant;
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return false;
    };
    let result = bus.call_sync(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        "org.freedesktop.DBus.Properties",
        "Get",
        Some(
            &(
                "org.kde.StatusNotifierWatcher",
                "IsStatusNotifierHostRegistered",
            )
                .to_variant(),
        ),
        None,
        gio::DBusCallFlags::NONE,
        1000,
        None::<&gio::Cancellable>,
    );
    result
        .ok()
        .and_then(|v| v.try_child_value(0))
        .and_then(|v| v.as_variant())
        .and_then(|v| v.get::<bool>())
        .unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
fn visible_tray_host() -> bool {
    cfg!(any(target_os = "macos", target_os = "windows"))
}

fn reveal(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn set_tray(app: &AppHandle, enabled: bool) -> Result<()> {
    if enabled {
        ensure!(
            visible_tray_host(),
            "no visible native tray host is available on this desktop"
        );
        if app.tray_by_id(TRAY_ID).is_some() {
            return Ok(());
        }
        use tauri::{
            menu::{Menu, MenuItem},
            tray::TrayIconBuilder,
        };
        let open = MenuItem::with_id(app, "auto-open", "Open / 打开", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "auto-quit", "Quit / 退出", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quit])?;
        let icon = app
            .default_window_icon()
            .cloned()
            .context("application tray icon is unavailable")?;
        TrayIconBuilder::with_id(TRAY_ID)
            .icon(icon)
            .menu(&menu)
            .tooltip("Alacritty Config UI")
            .on_menu_event(|app, event| match event.id.as_ref() {
                "auto-open" => reveal(app),
                "auto-quit" => {
                    if app
                        .get_webview_window("main")
                        .is_some_and(|w| w.is_visible().unwrap_or(true))
                        || app.state::<AppState>().editor_busy()
                    {
                        reveal(app);
                        let _ = app.emit("auto-quit-requested", ());
                    } else {
                        app.exit(0)
                    }
                }
                _ => {}
            })
            .build(app)?;
    } else {
        let _ = app.remove_tray_by_id(TRAY_ID);
    }
    Ok(())
}

pub(super) fn desired(inner: &Inner) -> (bool, bool) {
    (
        inner.registry.policies.values().any(|p| p.allow_tray),
        inner
            .registry
            .policies
            .values()
            .any(|p| p.allow_login_start),
    )
}

pub(super) fn reconcile(app: &AppHandle, previous: (bool, bool), inner: &Inner) -> Result<()> {
    let (tray, login) = desired(inner);
    if previous.0 != tray {
        set_tray(app, tray)?;
    }
    if previous.1 != login {
        login::set(app, login)?;
    }
    Ok(())
}

/// Called at application setup once after the native plugin is initialized.
pub fn restore_background(app: &AppHandle) {
    let automatic = app.state::<AutoThemeState>();
    let Ok(mut inner) = automatic.lock() else {
        return;
    };
    if inner.error.is_some() {
        return;
    }
    let (tray, login) = desired(&inner);
    inner.login_registration_valid = login && login::enabled(app).ok() == Some(true);
    // Never silently re-enable an OS-revoked startup preference. If an old
    // authorization was revoked outside this app, reflect the revocation.
    if login
        && login::enabled(app).ok() != Some(true)
        && automatic.writable_lock(&mut inner).is_ok()
        && login::set(app, false).is_ok()
    {
        for policy in inner.registry.policies.values_mut() {
            policy.allow_login_start = false;
        }
        let _ = automatic.persist(&mut inner);
    }
    if tray && set_tray(app, true).is_err() && automatic.writable_lock(&mut inner).is_ok() {
        for policy in inner.registry.policies.values_mut() {
            policy.allow_tray = false;
        }
        let _ = automatic.persist(&mut inner);
    }
}

pub fn allow_close_to_tray(app: &AppHandle) -> bool {
    let automatic = app.state::<AutoThemeState>();
    let enabled = automatic
        .lock()
        .ok()
        .is_some_and(|inner| inner.error.is_none() && desired(&inner).0);
    enabled && app.tray_by_id(TRAY_ID).is_some() && visible_tray_host()
}

#[tauri::command]
pub fn auto_set_background(
    root_path: PathBuf,
    allow_tray: bool,
    allow_login_start: bool,
    app: AppHandle,
    state: State<'_, AppState>,
    automatic: State<'_, AutoThemeState>,
) -> std::result::Result<AutoStatus, String> {
    public_error((|| {
        let mode = system::mode(&app);
        let _writer = state.write_guard().map_err(anyhow::Error::msg)?;
        ensure!(
            !state.editor_busy(),
            "save or discard changes before changing background preferences"
        );
        let graph = state
            .graph
            .lock()
            .map_err(|_| anyhow::anyhow!("configuration unavailable"))?;
        let root = actual_root(graph.as_ref(), &root_path)?;
        let mut inner = automatic.lock()?;
        automatic.writable_lock(&mut inner)?;
        let before_background = desired(&inner);
        let policy = inner
            .registry
            .policies
            .get_mut(&root)
            .context("automatic theme is not enabled")?;
        let previous = (policy.allow_tray, policy.allow_login_start);
        policy.allow_tray = allow_tray;
        policy.allow_login_start = allow_login_start;
        // Reconcile both resources before claiming either preference saved.
        // If persistence fails, roll back to the previous authorized settings.
        let attempted = desired(&inner);
        let result =
            reconcile(&app, before_background, &inner).and_then(|()| automatic.persist(&mut inner));
        if let Err(err) = result {
            if let Some(policy) = inner.registry.policies.get_mut(&root) {
                policy.allow_tray = previous.0;
                policy.allow_login_start = previous.1;
            }
            let _ = reconcile(&app, attempted, &inner);
            return Err(err);
        }
        inner.login_registration_valid =
            desired(&inner).1 && login::enabled(&app).ok() == Some(true);
        Ok(status(&root, graph.as_ref(), &inner, mode, false))
    })())
}
