//! Read-only Alacritty executable/version and IPC capabilities.
//!
//! IPC explicitly selects a socket to avoid upstream automatic stale-socket deletion.
//! No configuration writes or runtime mutating messages are sent from this module.

use serde::Serialize;
use serde_json::Value;
use std::{
    env,
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[cfg(unix)]
use std::{
    ffi::OsStr,
    time::{SystemTime, UNIX_EPOCH},
};

const PROCESS_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub(crate) version: Option<String>,
    pub(crate) executable: Option<String>,
    platform: String,
    ipc_supported: bool,
    wheel_bindings: bool,
    vi_actions: bool,
    resize_increments: bool,
    pub(crate) error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeConfig {
    runtime: RuntimeInfo,
    socket: String,
    /// Requested ID; upstream silently falls back to global config for unknown IDs.
    window_id: String,
    window_id_verified: bool,
    config: Value,
    /// Milliseconds since Unix epoch, encoded as a string.
    captured_at: String,
    incomplete_sections: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    text: String,
    parts: (u32, u32, u32),
    prerelease: bool,
}

impl Version {
    fn parse(output: &str) -> Option<Self> {
        let mut tokens = output.split_whitespace();
        if !tokens.next()?.eq_ignore_ascii_case("alacritty") {
            return None;
        }
        let number = tokens.next()?;
        let core = number.split_once('+').map_or(number, |(c, _)| c);
        let (numeric, prerelease) = core
            .split_once('-')
            .map_or((core, false), |(n, _)| (n, true));
        let mut parts = numeric.split('.');
        let a = parts.next()?.parse().ok()?;
        let b = parts.next()?.parse().ok()?;
        let c = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            text: number.to_owned(),
            parts: (a, b, c),
            prerelease,
        })
    }

    fn at_least(&self, major: u32, minor: u32, patch: u32) -> bool {
        let floor = (major, minor, patch);
        self.parts > floor || (self.parts == floor && !self.prerelease)
    }
}

fn platform_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "linux") {
        if env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty())
            || env::var_os("WAYLAND_SOCKET").is_some_and(|value| !value.is_empty())
        {
            "Linux Wayland"
        } else if env::var_os("DISPLAY").is_some_and(|value| !value.is_empty()) {
            "Linux X11"
        } else {
            "Linux (unknown)"
        }
    } else {
        env::consts::OS
    }
}

fn capabilities(version: Option<&Version>, platform: &str, unix: bool) -> (bool, bool, bool, bool) {
    let supported = |minor| version.is_some_and(|v| v.at_least(0, minor, 0));
    let ipc = unix && supported(16);
    let wheel = supported(17);
    let vi = supported(16);
    // Version must be known even on desktop environments already supporting the option.
    let resize = version.is_some()
        && (matches!(platform, "macOS" | "Linux X11")
            || (platform == "Linux Wayland" && supported(17)));
    (ipc, wheel, vi, resize)
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn executable_candidates() -> Vec<PathBuf> {
    let name = if cfg!(windows) {
        "alacritty.exe"
    } else {
        "alacritty"
    };
    let mut candidates = Vec::new();
    if let Some(paths) = env::var_os("PATH") {
        // Only search absolute PATH entries. Empty/relative entries would run programs
        // from the application's current working directory.
        candidates.extend(
            env::split_paths(&paths)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(name)),
        );
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/Applications/Alacritty.app/Contents/MacOS/alacritty",
        ));
        if let Some(home) = dirs::home_dir() {
            candidates.push(home.join("Applications/Alacritty.app/Contents/MacOS/alacritty"));
        }
        candidates.push(PathBuf::from("/opt/homebrew/bin/alacritty"));
        candidates.push(PathBuf::from("/usr/local/bin/alacritty"));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(home) = dirs::home_dir() {
            candidates.push(home.join(".local/bin/alacritty"));
            candidates.push(home.join(".cargo/bin/alacritty"));
        }
        candidates.push(PathBuf::from("/usr/local/bin/alacritty"));
        candidates.push(PathBuf::from("/usr/bin/alacritty"));
    }
    #[cfg(windows)]
    {
        for variable in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(base) = env::var_os(variable).map(PathBuf::from) {
                if base.is_absolute() {
                    candidates.push(base.join("Alacritty/alacritty.exe"));
                    candidates.push(base.join("Programs/Alacritty/alacritty.exe"));
                }
            }
        }
    }
    candidates
}

pub(crate) fn resolve_executable(explicit: Option<&str>) -> Result<PathBuf, String> {
    let path = if let Some(path) = explicit.filter(|s| !s.is_empty()) {
        let path = PathBuf::from(path);
        #[cfg(target_os = "macos")]
        let path = if path.extension() == Some(OsStr::new("app")) {
            path.join("Contents/MacOS/alacritty")
        } else {
            path
        };
        if !path.is_absolute() || !is_executable(&path) {
            return Err(
                "The selected Alacritty executable must be an absolute path to an executable file."
                    .into(),
            );
        }
        path
    } else {
        executable_candidates()
            .into_iter()
            .find(|p| is_executable(p))
            .ok_or_else(|| {
                "Alacritty was not found. Install it or choose its executable path.".to_owned()
            })?
    };
    fs::canonicalize(&path).map_err(|e| format!("Cannot resolve executable path: {e}"))
}

struct CapturedOutput {
    stdout: String,
    stderr: String,
    success: bool,
}

fn collect_pipe<R: Read>(pipe: R) -> Result<String, String> {
    let mut output = Vec::new();
    pipe.take((MAX_OUTPUT_BYTES + 1) as u64)
        .read_to_end(&mut output)
        .map_err(|e| format!("Failed to read Alacritty output: {e}"))?;
    if output.len() > MAX_OUTPUT_BYTES {
        return Err("Alacritty returned more than 1 MiB of output.".into());
    }
    String::from_utf8(output).map_err(|_| "Alacritty returned non-UTF-8 output.".into())
}

fn capture_command(
    executable: &Path,
    args: &[OsString],
    timeout: Duration,
) -> Result<CapturedOutput, String> {
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Avoid transient console windows while probing a GUI application.
        command.creation_flags(0x08000000);
    }
    let deadline = Instant::now() + timeout;
    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start Alacritty: {e}"))?;
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    let (tx1, rx1) = mpsc::channel();
    let (tx2, rx2) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx1.send(collect_pipe(stdout));
    });
    thread::spawn(move || {
        let _ = tx2.send(collect_pipe(stderr));
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(15)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "Alacritty request timed out after {} seconds. Verify that the process/socket is responding.",
                    timeout.as_secs_f64()
                ));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Failed waiting for Alacritty: {e}"));
            }
        }
    };
    // Do not block indefinitely if a spawned process inherited the pipes.
    let receive = |rx: mpsc::Receiver<Result<String, String>>| {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| "Timed out waiting for Alacritty output.".to_owned())?
    };
    Ok(CapturedOutput {
        stdout: receive(rx1)?,
        stderr: receive(rx2)?,
        success: status.success(),
    })
}

fn command_failure(output: &CapturedOutput) -> String {
    // Avoid leaking unbounded output, and keep UI errors a manageable size.
    let message: String = output.stderr.trim().chars().take(300).collect();
    if message.is_empty() {
        "Alacritty returned a nonzero exit status.".into()
    } else {
        message
    }
}

pub(crate) fn inspect_runtime(explicit: Option<&str>) -> RuntimeInfo {
    let platform = platform_name().to_string();
    let mut info = RuntimeInfo {
        version: None,
        executable: None,
        platform,
        ipc_supported: false,
        wheel_bindings: false,
        vi_actions: false,
        resize_increments: false,
        error: None,
    };
    let path = match resolve_executable(explicit) {
        Ok(path) => path,
        Err(error) => {
            info.error = Some(error);
            return info;
        }
    };
    info.executable = Some(path.to_string_lossy().into_owned());
    let output = match capture_command(&path, &[OsString::from("--version")], PROCESS_TIMEOUT) {
        Ok(output) if output.success => output,
        Ok(output) => {
            info.error = Some(command_failure(&output));
            return info;
        }
        Err(error) => {
            info.error = Some(error);
            return info;
        }
    };
    let Some(version) = Version::parse(&output.stdout) else {
        info.error =
            Some("Unrecognized Alacritty version output. Compatibility is unknown.".into());
        return info;
    };
    info.version = Some(version.text.clone());
    (
        info.ipc_supported,
        info.wheel_bindings,
        info.vi_actions,
        info.resize_increments,
    ) = capabilities(Some(&version), &info.platform, cfg!(unix));
    info
}

#[tauri::command]
pub async fn detect_runtime(executable: Option<String>) -> Result<RuntimeInfo, String> {
    tauri::async_runtime::spawn_blocking(move || inspect_runtime(executable.as_deref()))
        .await
        .map_err(|e| format!("Runtime detection failed: {e}"))
}

#[cfg(unix)]
fn is_socket(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    path.is_absolute() && fs::metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

#[cfg(unix)]
fn socket_candidates() -> Vec<PathBuf> {
    let mut sockets = Vec::new();
    if let Some(socket) = env::var_os("ALACRITTY_SOCKET")
        .map(PathBuf::from)
        .filter(|p| is_socket(p))
    {
        sockets.push(socket);
    }
    let dirs = std::iter::once(env::temp_dir());
    #[cfg(not(target_os = "macos"))]
    let dirs = dirs.chain(
        env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| p.join("alacritty")),
    );
    // Match upstream naming, limiting the search to the runtime directory and tmp.
    // No test connections and no deletion of stale sockets.
    for dir in dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            sockets.extend(
                entries
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|path| {
                        path.file_name()
                            .and_then(OsStr::to_str)
                            .is_some_and(|name| {
                                name.starts_with("Alacritty-") && name.ends_with(".sock")
                            })
                            && is_socket(path)
                    }),
            );
        }
    }
    sockets.sort();
    sockets.dedup();
    sockets
}

#[tauri::command]
pub fn list_runtime_sockets() -> Vec<String> {
    #[cfg(unix)]
    {
        socket_candidates()
            .into_iter()
            .filter_map(|p| p.into_os_string().into_string().ok())
            .collect()
    }
    #[cfg(not(unix))]
    {
        Vec::new()
    }
}

#[cfg(unix)]
fn resolve_socket(explicit: Option<&str>) -> Result<PathBuf, String> {
    if let Some(path) = explicit.filter(|p| !p.is_empty()).map(PathBuf::from) {
        if is_socket(&path) {
            return Ok(path);
        }
        return Err("The selected IPC path is not an existing Unix socket.".into());
    }
    if let Some(path) = env::var_os("ALACRITTY_SOCKET")
        .map(PathBuf::from)
        .filter(|p| is_socket(p))
    {
        return Ok(path);
    }
    let sockets = socket_candidates();
    match sockets.as_slice() {
        [socket] => Ok(socket.clone()),
        [] => Err("No Alacritty socket found. Start Alacritty with IPC enabled, then choose its socket.".into()),
        _ => Err("Multiple Alacritty sockets found. Choose the target socket before reading runtime configuration.".into()),
    }
}

#[cfg(unix)]
fn resolve_window_id(explicit: Option<&str>, socket: &Path) -> Result<String, String> {
    let inherited = env::var_os("ALACRITTY_SOCKET")
        .filter(|path| Path::new(path) == socket)
        .and_then(|_| env::var("ALACRITTY_WINDOW_ID").ok());
    let value = explicit
        .filter(|id| !id.trim().is_empty())
        .map(str::to_owned)
        .or(inherited)
        .unwrap_or_else(|| "-1".to_owned());
    if value == "-1" {
        return Ok(value);
    }
    // Alacritty only converts window IDs that fit u64. Never pass arbitrary CLI strings.
    value
        .parse::<u64>()
        .map(|id| id.to_string())
        .map_err(|_| "Window ID must be an unsigned integer or -1 (global config).".to_owned())
}

#[cfg(any(unix, test))]
fn runtime_config_from_stdout(stdout: &str) -> Result<(Value, Vec<String>), String> {
    let mut config: Value = serde_json::from_str(stdout)
        .map_err(|_| "Alacritty did not return a valid JSON configuration. Verify the socket and Alacritty version.".to_owned())?;
    let object = config
        .as_object_mut()
        .ok_or_else(|| "Alacritty returned an unexpected config structure.".to_owned())?;
    // Convert upstream serialization aliases/nested fields to the editor's configuration
    // vocabulary without filling unreported fields with guessed defaults.
    if let Some(window) = object.get_mut("window").and_then(Value::as_object_mut)
        && !window.contains_key("title")
        && let Some(title) = window
            .get("identity")
            .and_then(|identity| identity.get("title"))
            .cloned()
    {
        window.insert("title".to_owned(), title);
    }
    if let Some(cursor) = object.get_mut("cursor").and_then(Value::as_object_mut) {
        if let Some(Value::String(shape)) = cursor.get("style") {
            cursor.insert(
                "style".to_owned(),
                serde_json::json!({"shape":shape,"blinking":"Off"}),
            );
        }
        if let Some(style) = cursor.get_mut("vi_mode_style") {
            if style.is_null() {
                *style = Value::String("None".to_owned());
            } else if let Some(shape) = style.as_str().filter(|shape| *shape != "None") {
                *style = serde_json::json!({"shape":shape,"blinking":"Off"});
            }
        }
    }
    if let Some(colors) = object.get_mut("colors").and_then(Value::as_object_mut) {
        for (section, background_alias) in [
            ("cursor", "cursor"),
            ("vi_mode_cursor", "cursor"),
            ("selection", "background"),
        ] {
            if let Some(cell) = colors.get_mut(section).and_then(Value::as_object_mut) {
                if let Some(foreground) = cell.remove("foreground") {
                    cell.entry("text".to_owned()).or_insert(foreground);
                }
                if section != "selection"
                    && let Some(background) = cell.remove("background")
                {
                    cell.entry(background_alias.to_owned())
                        .or_insert(background);
                }
            }
        }
    }
    if let Some(font) = object.get_mut("font").and_then(Value::as_object_mut) {
        let family = font
            .get("normal")
            .and_then(|normal| normal.get("family"))
            .cloned();
        // Alacritty's secondary font families explicitly inherit normal when null.
        if let Some(family) = family {
            for face in ["bold", "italic", "bold_italic"] {
                if let Some(value) = font.get_mut(face).and_then(Value::as_object_mut)
                    && value.get("family").is_some_and(Value::is_null)
                {
                    value.insert("family".to_owned(), family.clone());
                }
            }
        }
    }
    // Keep only supported config fields. Runtime output can include unrelated private
    // shell arguments, environment variables, hints, and custom commands.
    let supported: &[(&str, &[&str])] = &[
        ("general", &["import", "live_config_reload"]),
        ("scrolling", &["history", "multiplier"]),
        (
            "cursor",
            &[
                "style",
                "vi_mode_style",
                "unfocused_hollow",
                "thickness",
                "blink_interval",
                "blink_timeout",
            ],
        ),
        ("selection", &["semantic_escape_chars", "save_to_clipboard"]),
        (
            "font",
            &[
                "normal",
                "bold",
                "italic",
                "bold_italic",
                "size",
                "builtin_box_drawing",
                "offset",
                "glyph_offset",
            ],
        ),
        (
            "window",
            &[
                "padding",
                "dynamic_padding",
                "decorations",
                "opacity",
                "blur",
                "option_as_alt",
                "dynamic_title",
                "dimensions",
                "startup_mode",
                "level",
                "resize_increments",
                "title",
            ],
        ),
        (
            "colors",
            &[
                "draw_bold_text_with_bright_colors",
                "primary",
                "cursor",
                "selection",
                "normal",
                "bright",
                "dim",
                "transparent_background_colors",
                "vi_mode_cursor",
                "search",
            ],
        ),
        ("keyboard", &["bindings"]),
        ("mouse", &["hide_when_typing", "bindings"]),
    ];
    if !supported
        .iter()
        .any(|(key, _)| object.get(*key).is_some_and(Value::is_object))
    {
        return Err("Alacritty did not report any recognized configuration sections.".into());
    }
    object.retain(|key, _| supported.iter().any(|(section, _)| key == section));
    let mut incomplete = Vec::new();
    for (section, fields) in supported {
        let Some(section_value) = object.get_mut(*section) else {
            incomplete.push((*section).to_owned());
            continue;
        };
        let Some(values) = section_value.as_object_mut() else {
            incomplete.push((*section).to_owned());
            continue;
        };
        values.retain(|key, _| fields.iter().any(|name| key == name));
        incomplete.extend(
            fields
                .iter()
                .filter(|name| !values.contains_key(**name))
                .map(|name| format!("{section}.{name}")),
        );
    }
    // Bindings are absent in 0.16/0.17. Preserve absence, don't fill defaults or
    // assert equality. If a newer runtime reports command bindings, omit those
    // fields from comparison to avoid exposing executing command arguments.
    for section in ["keyboard", "mouse"] {
        if let Some(section_value) = config.get_mut(section).and_then(Value::as_object_mut)
            && let Some(bindings) = section_value.get("bindings")
        {
            // Only compare binding arrays in the known configuration shape; an arbitrary
            // serialized internal action structure is not necessarily the stored TOML form.
            let known = bindings.as_array().is_some_and(|bindings| {
                bindings.iter().all(|binding| {
                    binding.as_object().is_some_and(|object| {
                        object.keys().all(|key| {
                            matches!(
                                key.as_str(),
                                "key" | "mouse" | "mods" | "mode" | "action" | "chars"
                            )
                        }) && object
                            .values()
                            .all(|value| value.is_string() || value.is_number())
                    })
                })
            });
            if !known {
                section_value.remove("bindings");
                incomplete.push(format!("{section}.bindings"));
            }
        }
    }
    incomplete.sort();
    incomplete.dedup();
    Ok((config, incomplete))
}

#[cfg(unix)]
fn ipc_arguments(socket: &Path, window_id: &str) -> Vec<OsString> {
    vec![
        "msg".into(),
        "--socket".into(),
        socket.as_os_str().to_owned(),
        "get-config".into(),
        "--window-id".into(),
        window_id.into(),
    ]
}

#[cfg(unix)]
fn read_runtime(
    executable: Option<&str>,
    socket: Option<&str>,
    window_id: Option<&str>,
) -> Result<RuntimeConfig, String> {
    let runtime = inspect_runtime(executable);
    if !runtime.ipc_supported {
        return Err(runtime.error.clone().unwrap_or_else(|| {
            "Runtime configuration reading requires Alacritty 0.16 or newer on Unix.".into()
        }));
    }
    let executable = PathBuf::from(
        runtime
            .executable
            .as_ref()
            .ok_or("Alacritty executable unavailable.")?,
    );
    let socket = resolve_socket(socket)?;
    let window_id = resolve_window_id(window_id, &socket)?;
    let args = ipc_arguments(&socket, &window_id);
    let output = capture_command(&executable, &args, PROCESS_TIMEOUT)?;
    if !output.success {
        return Err(command_failure(&output));
    }
    let (config, incomplete_sections) = runtime_config_from_stdout(&output.stdout)?;
    Ok(RuntimeConfig {
        runtime,
        socket: socket.to_string_lossy().into_owned(),
        window_id_verified: window_id == "-1",
        window_id,
        config,
        captured_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .to_string(),
        incomplete_sections,
    })
}

#[tauri::command]
pub async fn get_runtime_config(
    executable: Option<String>,
    socket: Option<String>,
    window_id: Option<String>,
) -> Result<RuntimeConfig, String> {
    #[cfg(unix)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            read_runtime(
                executable.as_deref(),
                socket.as_deref(),
                window_id.as_deref(),
            )
        })
        .await
        .map_err(|e| format!("Runtime configuration query failed: {e}"))?
    }
    #[cfg(not(unix))]
    {
        let _ = (executable, socket, window_id);
        Err("Runtime configuration IPC is not supported on this platform.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parser_and_capabilities() {
        let old = Version::parse("alacritty 0.15.1 (abc)\n").unwrap();
        let current = Version::parse("alacritty 0.17.0 (def)").unwrap();
        let prior = Version::parse("alacritty 0.16.1").unwrap();
        assert_eq!(current.text, "0.17.0");
        assert_eq!(
            capabilities(Some(&old), "Linux Wayland", true),
            (false, false, false, false)
        );
        assert_eq!(
            capabilities(Some(&prior), "Linux Wayland", true),
            (true, false, true, false)
        );
        assert_eq!(
            capabilities(Some(&current), "Linux Wayland", true),
            (true, true, true, true)
        );
        assert_eq!(
            capabilities(Some(&old), "Linux X11", true),
            (false, false, false, true)
        );
        assert_eq!(
            capabilities(Some(&old), "macOS", true),
            (false, false, false, true)
        );
        assert_eq!(
            capabilities(Some(&current), "Windows", false),
            (false, true, true, false)
        );
        assert_eq!(
            capabilities(None, "macOS", true),
            (false, false, false, false)
        );
        assert!(Version::parse("not-alacritty 0.17.0").is_none());
        assert!(Version::parse("alacritty version unavailable").is_none());
        assert!(
            !Version::parse("alacritty 0.17.0-dev")
                .unwrap()
                .at_least(0, 17, 0)
        );
    }

    #[test]
    #[ignore = "Requires an explicitly selected actual Alacritty binary"]
    fn real_installed_alacritty_version_and_capabilities() {
        let executable = std::env::var("ALACRITTY_TEST_EXE").expect("set absolute binary path");
        let expected = std::env::var("ALACRITTY_TEST_VERSION").expect("set expected version");
        let info = inspect_runtime(Some(&executable));
        assert_eq!(info.version.as_deref(), Some(expected.as_str()));
        assert!(info.error.is_none());
        assert!(info.executable.as_deref().is_some());
        let version = Version::parse(&format!("alacritty {expected}")).expect("version");
        assert_eq!(info.wheel_bindings, version.at_least(0, 17, 0));
        assert_eq!(info.vi_actions, version.at_least(0, 16, 0));
    }

    #[test]
    fn reported_config_does_not_invent_missing_data() {
        let (config, incomplete) = runtime_config_from_stdout(r#"{"font":{"size":13.5},"keyboard":{},"mouse":{"hide_when_typing":false},"env":{"SECRET":"sensitive"},"general":{"working_directory":"private","live_config_reload":true}}"#).unwrap();
        assert_eq!(config["font"]["size"], 13.5);
        assert!(!config.as_object().unwrap().contains_key("env"));
        assert!(config["general"].get("working_directory").is_none());
        assert!(config["keyboard"].get("bindings").is_none());
        assert!(incomplete.contains(&"keyboard.bindings".to_owned()));
        assert!(incomplete.contains(&"mouse.bindings".to_owned()));
        assert!(runtime_config_from_stdout(" ").is_err());
        assert!(runtime_config_from_stdout("[]").is_err());
        assert!(runtime_config_from_stdout("{}").is_err());
        let (normalized, _) = runtime_config_from_stdout(r##"{"window":{"identity":{"title":"Actual"}},"cursor":{"style":"Block","vi_mode_style":null},"colors":{"cursor":{"foreground":"CellBackground","background":"CellForeground"},"selection":{"foreground":"#ffffff","background":"#111111"}},"font":{"normal":{"family":"Menlo"},"bold":{"family":null,"style":null}}}"##).unwrap();
        assert_eq!(normalized["window"]["title"], "Actual");
        assert_eq!(normalized["cursor"]["style"]["shape"], "Block");
        assert_eq!(normalized["cursor"]["style"]["blinking"], "Off");
        assert_eq!(normalized["cursor"]["vi_mode_style"], "None");
        assert_eq!(normalized["colors"]["cursor"]["text"], "CellBackground");
        assert_eq!(normalized["colors"]["cursor"]["cursor"], "CellForeground");
        assert_eq!(normalized["colors"]["selection"]["text"], "#ffffff");
        assert_eq!(normalized["font"]["bold"]["family"], "Menlo");
    }

    #[cfg(unix)]
    fn fixture_exe(dir: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("alacritty");
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn real_process_detection_and_read_only_invocation() {
        let temp = tempfile::TempDir::new().unwrap();
        let exe = fixture_exe(
            temp.path(),
            r#"
            if [ "$1" = "--version" ]; then printf 'alacritty 0.17.0 (fixture)\n'; exit 0; fi
            if [ "$1" = "msg" ] && [ "$2" = "--socket" ] && [ "$4" = "get-config" ] && [ "$5" = "--window-id" ] && [ "$6" = "-1" ]; then
               printf '{"font":{"size":14.0},"mouse":{},"keyboard":{}}\n'; exit 0
            fi
            exit 7
        "#,
        );
        let socket = temp.path().join("test.sock");
        let runtime = inspect_runtime(exe.to_str());
        assert_eq!(runtime.version.as_deref(), Some("0.17.0"));
        assert!(runtime.ipc_supported);
        let args = ipc_arguments(&socket, "-1");
        let output = capture_command(&exe, &args, PROCESS_TIMEOUT).unwrap();
        assert!(output.success);
        let (config, incomplete) = runtime_config_from_stdout(&output.stdout).unwrap();
        assert_eq!(config["font"]["size"], 14.0);
        assert!(incomplete.contains(&"keyboard.bindings".to_owned()));
        assert!(resolve_socket(temp.path().to_str()).is_err());
        assert!(resolve_window_id(Some("--reset"), &socket).is_err());
        assert!(inspect_runtime(Some("relative-path")).error.is_some());
    }

    #[cfg(unix)]
    #[test]
    fn explicit_socket_read() {
        use std::os::unix::net::UnixListener;
        let temp = tempfile::TempDir::new().unwrap();
        let exe = fixture_exe(
            temp.path(),
            r#"
            if [ "$1" = "--version" ]; then printf 'alacritty 0.17.0 (fixture)\n'; exit 0; fi
            if [ "$1" = "msg" ] && [ "$2" = "--socket" ] && [ "$4" = "get-config" ] && [ "$5" = "--window-id" ] && [ "$6" = "-1" ]; then
               printf '{"font":{"size":14.0},"mouse":{},"keyboard":{}}\n'; exit 0
            fi
            exit 7
        "#,
        );
        let socket = temp.path().join("test.sock");
        let _listener = UnixListener::bind(&socket).unwrap();
        let result = read_runtime(exe.to_str(), socket.to_str(), Some("-1")).unwrap();
        assert_eq!(result.config["font"]["size"], 14.0);
        assert_eq!(result.window_id, "-1");
        assert!(result.window_id_verified);
        assert!(
            result
                .incomplete_sections
                .contains(&"keyboard.bindings".to_owned())
        );
    }

    #[cfg(unix)]
    #[test]
    fn timeout_terminates_unresponsive_child() {
        let temp = tempfile::TempDir::new().unwrap();
        let exe = fixture_exe(temp.path(), "exec sleep 10");
        let start = Instant::now();
        let result = capture_command(&exe, &[], Duration::from_millis(50));
        assert!(result.is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
