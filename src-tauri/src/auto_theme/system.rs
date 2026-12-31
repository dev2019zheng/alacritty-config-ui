//! OS appearance is intentionally independent from the editor's UI appearance.
//! Linux must use the desktop portal; an absent portal or absent preference is
//! not inferred from GTK, CSS, environment variables, or the editor's theme.
use super::model::Mode;
use tauri::AppHandle;

#[cfg(target_os = "linux")]
pub fn mode(_app: &AppHandle) -> Option<Mode> {
    use gio::glib::variant::ToVariant;
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()?;
    let value = bus
        .call_sync(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "Read",
            Some(&("org.freedesktop.appearance", "color-scheme").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            1000,
            None::<&gio::Cancellable>,
        )
        .ok()?;
    let mut value = value.try_child_value(0)?;
    // Settings.Read returns a v; portal backends may wrap another v.
    for _ in 0..3 {
        if let Some(number) = value.get::<u32>() {
            return portal_value(number);
        }
        value = value.as_variant()?;
    }
    None
}

#[cfg(any(target_os = "linux", test))]
fn portal_value(number: u32) -> Option<Mode> {
    match number {
        1 => Some(Mode::Dark),
        2 => Some(Mode::Light),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
pub fn mode(_app: &AppHandle) -> Option<Mode> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .ok()?;
    match key.get_value::<u32, _>("AppsUseLightTheme").ok()? {
        0 => Some(Mode::Dark),
        1 => Some(Mode::Light),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
pub fn mode(app: &AppHandle) -> Option<Mode> {
    use tauri::{Manager, Theme};
    // Tauri/Tao exposes the AppKit window's effectiveAppearance here. The
    // application never calls set_theme: changing CSS tokens does not change
    // the native appearance.
    match app.get_webview_window("main")?.theme().ok()? {
        Theme::Light => Some(Mode::Light),
        Theme::Dark => Some(Mode::Dark),
        _ => None,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn mode(_app: &AppHandle) -> Option<Mode> {
    None
}

/// Receive real portal setting changes on a private GLib main context. The
/// watcher is created only while an enabled policy exists and unsubscribed as
/// soon as all policies are disabled. Polling remains a bounded recovery path
/// for a portal restart or a signal lost while the app was not running.
#[cfg(target_os = "linux")]
pub struct PortalWatch {
    context: gio::glib::MainContext,
    connection: gio::DBusConnection,
    subscription: Option<gio::SignalSubscriptionId>,
    changed: std::rc::Rc<std::cell::Cell<bool>>,
}

#[cfg(target_os = "linux")]
impl PortalWatch {
    pub fn new() -> Option<Self> {
        let context = gio::glib::MainContext::new();
        let changed = std::rc::Rc::new(std::cell::Cell::new(false));
        let (connection, subscription) = context
            .with_thread_default(|| {
                let connection =
                    gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()?;
                let change = changed.clone();
                let subscription = connection.signal_subscribe(
                    Some("org.freedesktop.portal.Desktop"),
                    Some("org.freedesktop.portal.Settings"),
                    Some("SettingChanged"),
                    Some("/org/freedesktop/portal/desktop"),
                    Some("org.freedesktop.appearance"),
                    gio::DBusSignalFlags::NONE,
                    move |_, _, _, _, _, parameters| {
                        if parameters
                            .try_child_value(1)
                            .and_then(|v| v.get::<String>())
                            .as_deref()
                            == Some("color-scheme")
                        {
                            change.set(true);
                        }
                    },
                );
                Some((connection, subscription))
            })
            .ok()??;
        Some(Self {
            context,
            connection,
            subscription: Some(subscription),
            changed,
        })
    }

    pub fn take_change(&self) -> bool {
        // Never block the native writer on D-Bus event delivery.
        while self.context.pending() {
            self.context.iteration(false);
        }
        self.changed.replace(false)
    }
}

#[cfg(target_os = "linux")]
impl Drop for PortalWatch {
    fn drop(&mut self) {
        if let Some(subscription) = self.subscription.take() {
            self.connection.signal_unsubscribe(subscription);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portal_preference_has_an_explicit_unknown() {
        assert_eq!(portal_value(1), Some(Mode::Dark));
        assert_eq!(portal_value(2), Some(Mode::Light));
        assert_eq!(portal_value(0), None);
        assert_eq!(portal_value(3), None);
    }
}
