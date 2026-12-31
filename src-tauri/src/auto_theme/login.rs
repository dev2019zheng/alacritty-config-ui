//! Login launch is explicitly authorized, per-user, and never uses an
//! unquoted executable string. The pinned plugin's auto-launch 0.5 Windows
//! and Linux backends concatenate unquoted paths; use platform-native,
//! exclusively owned entries on those systems instead. macOS uses the
//! official LaunchAgent plugin with a preflight for its raw XML text.
use anyhow::{Context, Result, ensure};
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;
#[cfg(target_os = "linux")]
use tauri::Manager;

pub const ENTRY_ID: &str = "io.github.dev2019zheng.alacritty-config-ui.auto-theme";
const ARG: &str = "--auto-theme-login";

fn executable(_app: &AppHandle) -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    let path = _app
        .env()
        .appimage
        .map(PathBuf::from)
        .unwrap_or(std::env::current_exe()?);
    #[cfg(not(target_os = "linux"))]
    let path = std::env::current_exe()?;
    ensure!(
        path.is_absolute() && path.is_file(),
        "login executable is unavailable"
    );
    Ok(path)
}

#[cfg(target_os = "linux")]
fn desktop_entry(path: &std::path::Path) -> Result<String> {
    let path = path
        .to_str()
        .context("login executable path is not valid UTF-8")?;
    // Desktop entry Exec has two quoting layers. Spaces and field-code
    // percent signs are supported; paths needing ambiguous shell-like
    // escaping fail closed rather than inserting an executable fragment.
    ensure!(
        path.starts_with('/')
            && !path
                .chars()
                .any(|c| c.is_control() || matches!(c, '"' | '\\' | '$' | '`')),
        "login executable contains unsupported desktop-entry quoting characters"
    );
    let path = path.replace('%', "%%");
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Alacritty Config UI\nExec=\"{path}\" {ARG}\nTerminal=false\nX-Alacritty-Config-UI-Owner={ENTRY_ID}\n"
    ))
}

#[cfg(target_os = "linux")]
fn desktop_path() -> Result<PathBuf> {
    use crate::config_graph::normalized;
    let config =
        normalized(&dirs::config_dir().context("desktop configuration directory unavailable")?)?;
    let path = config.join("autostart").join(format!("{ENTRY_ID}.desktop"));
    ensure!(normalized(&path)? == path, "unsafe login entry path");
    Ok(path)
}
#[cfg(target_os = "linux")]
fn verify_desktop(path: &std::path::Path, expected: &str) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            crate::config_graph::revision::writable_identity(path)?;
            ensure!(
                meta.len() <= 4096 && fs::read_to_string(path)? == expected,
                "existing login entry is not owned by this executable; review it in system settings"
            );
            Ok(true)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}
#[cfg(target_os = "linux")]
pub fn enabled(app: &AppHandle) -> Result<bool> {
    verify_desktop(&desktop_path()?, &desktop_entry(&executable(app)?)?)
}
#[cfg(target_os = "linux")]
pub fn set(app: &AppHandle, enable: bool) -> Result<()> {
    use std::io::Write;
    let path = desktop_path()?;
    let expected = desktop_entry(&executable(app)?)?;
    let exists = verify_desktop(&path, &expected)?;
    if enable && !exists {
        let parent = path.parent().context("login entry directory missing")?;
        fs::create_dir_all(parent)?;
        ensure!(
            crate::config_graph::normalized(&path)? == path,
            "login entry directory changed identity"
        );
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(expected.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist_noclobber(&path).map_err(|err| err.error)?;
    } else if !enable && exists {
        ensure!(
            verify_desktop(&path, &expected)?,
            "login entry changed during removal"
        );
        fs::remove_file(&path)?;
    }
    ensure!(
        enabled(app)? == enable,
        "system did not confirm login startup change"
    );
    Ok(())
}

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const APPROVED_KEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(target_os = "windows")]
fn command_line(app: &AppHandle) -> Result<String> {
    let path = executable(app)?;
    let path = path
        .to_str()
        .context("login executable path is not valid Unicode")?;
    ensure!(
        !path.chars().any(|c| c == '"' || c.is_control()),
        "unsafe login executable path"
    );
    Ok(format!("\"{path}\" {ARG}"))
}
#[cfg(target_os = "windows")]
fn installed(app: &AppHandle) -> Result<bool> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = match hkcu.open_subkey(RUN_KEY) {
        Ok(key) => key,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err.into()),
    };
    match key.get_value::<String, _>(ENTRY_ID) {
        Ok(current) => {
            ensure!(
                current == command_line(app)?,
                "existing login entry is not owned by this executable; review it in system settings"
            );
            Ok(true)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}
#[cfg(target_os = "windows")]
pub fn enabled(app: &AppHandle) -> Result<bool> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    if !installed(app)? {
        return Ok(false);
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let approval = hkcu
        .open_subkey(APPROVED_KEY)
        .and_then(|key| key.get_raw_value(ENTRY_ID));
    match approval {
        Ok(value) => Ok(value.bytes.len() == 12
            && value.bytes.first() == Some(&2)
            && value.bytes.iter().skip(1).all(|byte| *byte == 0)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(err) => Err(err.into()),
    }
}
#[cfg(target_os = "windows")]
pub fn set(app: &AppHandle, enable: bool) -> Result<()> {
    use winreg::{
        RegKey, RegValue,
        enums::{HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY},
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let exists = installed(app)?;
    if enable {
        let (run, _) = hkcu.create_subkey(RUN_KEY)?;
        run.set_value(ENTRY_ID, &command_line(app)?)?;
        // Explicit authorization only: the Windows startup override may have
        // been disabled by the user. Respect it until they opt in again.
        match hkcu.open_subkey_with_flags(APPROVED_KEY, KEY_SET_VALUE) {
            Ok(key) => key.set_raw_value(
                ENTRY_ID,
                &RegValue {
                    vtype: REG_BINARY,
                    bytes: vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                },
            )?,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    } else if exists {
        ensure!(installed(app)?, "login entry changed during removal");
        hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)?
            .delete_value(ENTRY_ID)?;
        if let Ok(key) = hkcu.open_subkey_with_flags(APPROVED_KEY, KEY_SET_VALUE) {
            let _ = key.delete_value(ENTRY_ID);
        }
    }
    ensure!(
        enabled(app)? == enable,
        "system did not confirm login startup change"
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn launch_agent(app: &AppHandle) -> Result<(PathBuf, String)> {
    let exe = executable(app)?.canonicalize()?;
    let exe = exe
        .to_str()
        .context("login executable path is not valid Unicode")?;
    ensure!(
        !exe.chars()
            .any(|c| c.is_control() || matches!(c, '&' | '<' | '>')),
        "the current official login plugin cannot safely encode this executable path"
    );
    let root =
        crate::config_graph::normalized(&dirs::home_dir().context("home directory unavailable")?)?;
    let path = root
        .join("Library/LaunchAgents")
        .join(format!("{ENTRY_ID}.plist"));
    ensure!(
        crate::config_graph::normalized(&path)? == path,
        "unsafe LaunchAgent path"
    );
    Ok((path, exe.to_owned()))
}
#[cfg(target_os = "macos")]
fn owned_agent(app: &AppHandle) -> Result<bool> {
    let (path, exe) = launch_agent(app)?;
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            crate::config_graph::revision::writable_identity(&path)?;
            ensure!(meta.len() <= 4096, "login entry too large");
            let data = fs::read_to_string(&path)?;
            // This exact ProgramArguments sequence is written by the pinned
            // LaunchAgent plugin. Never delete or overwrite another program.
            ensure!(
                data.contains(&format!("<string>{ENTRY_ID}</string>"))
                    && data.contains(&format!(
                        "<array><string>{exe}</string><string>{ARG}</string></array>"
                    )),
                "LaunchAgent is not owned by this executable; review it in system settings"
            );
            Ok(true)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}
#[cfg(target_os = "macos")]
pub fn enabled(app: &AppHandle) -> Result<bool> {
    use tauri_plugin_autostart::ManagerExt;
    Ok(owned_agent(app)? && app.autolaunch().is_enabled()?)
}
#[cfg(target_os = "macos")]
pub fn set(app: &AppHandle, enable: bool) -> Result<()> {
    use tauri_plugin_autostart::ManagerExt;
    let exists = owned_agent(app)?;
    if enable && !exists {
        app.autolaunch().enable()?;
    } else if !enable && exists {
        app.autolaunch().disable()?;
    }
    ensure!(
        enabled(app)? == enable,
        "system did not confirm login startup change"
    );
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn enabled(_app: &AppHandle) -> Result<bool> {
    Ok(false)
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn set(_app: &AppHandle, enable: bool) -> Result<()> {
    ensure!(!enable, "login startup is unsupported");
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn desktop_entry_quotes_space_and_literal_percent_and_rejects_unsafe_paths() {
        let valid = desktop_entry(std::path::Path::new("/home/test/My App 100%.AppImage")).unwrap();
        assert!(valid.contains("Exec=\"/home/test/My App 100%%.AppImage\" --auto-theme-login"));
        assert!(desktop_entry(std::path::Path::new("/tmp/\"unexpected\"")).is_err());
        assert!(desktop_entry(std::path::Path::new("/tmp/$HOME")).is_err());
        assert!(desktop_entry(std::path::Path::new("/tmp/file\nInjected=true")).is_err());
    }
}
