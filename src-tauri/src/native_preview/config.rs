//! Projection and serialization for a new isolated, visual-only config.
//! Only explicit approved leaves are accepted; no source TOML is copied.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{ffi::OsString, path::Path};
use toml10::{Value, map::Map};

use super::scalar::allowed_scalar;
use crate::config_types::{Dimensions, StartupMode, WindowConfig, WindowLevel};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scene {
    Colors,
    Font,
    Grid,
    Cursor,
    Search,
}

impl Scene {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Colors => "colors",
            Self::Font => "font",
            Self::Grid => "grid",
            Self::Cursor => "cursor",
            Self::Search => "search",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scenario {
    Ordinary,
    ConfiguredDimensions,
    ConfiguredMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Single,
    A,
    B,
}

impl Side {
    pub fn label(self) -> &'static str {
        match self {
            Self::Single => "Preview",
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    LinuxX11,
    LinuxWayland,
    MacOS,
    Windows,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Self::LinuxX11 => "Linux X11",
            Self::LinuxWayland => "Linux Wayland",
            Self::MacOS => "macOS",
            Self::Windows => "Windows",
        }
    }
    pub fn unix(self) -> bool {
        self != Self::Windows
    }
}

#[derive(Clone)]
pub struct Projection {
    pub visual: Value,
    pub forced: Vec<String>,
}

fn table() -> Value {
    Value::Table(Map::new())
}
fn s(v: impl Into<String>) -> Value {
    Value::String(v.into())
}
fn i(v: impl Into<i64>) -> Value {
    Value::Integer(v.into())
}
fn b(v: bool) -> Value {
    Value::Boolean(v)
}
fn tbl(v: &Value) -> Result<&Map<String, Value>> {
    v.as_table().context("Preview field is not a table.")
}
fn put(target: &mut Value, key: &str, value: Value) {
    target
        .as_table_mut()
        .expect("only built tables")
        .insert(key.into(), value);
}
fn put_section(target: &mut Value, key: &str, value: Value) {
    if value.as_table().is_some_and(|v| !v.is_empty()) {
        put(target, key, value);
    }
}

fn flag(value: &Value) -> Result<Value> {
    ensure!(value.is_bool(), "Preview option must be a boolean.");
    Ok(value.clone())
}
fn integer(value: &Value, min: i64, max: i64) -> Result<Value> {
    ensure!(
        value.as_integer().is_some_and(|x| (min..=max).contains(&x)),
        "Preview integer exceeds its safe bounds."
    );
    Ok(value.clone())
}
fn number(value: &Value, min: f64, max: f64) -> Result<Value> {
    let x = value
        .as_float()
        .or_else(|| value.as_integer().map(|v| v as f64))
        .context("Preview number is unsupported.")?;
    ensure!(
        x.is_finite() && (min..=max).contains(&x),
        "Preview value exceeds its safe bounds."
    );
    Ok(Value::Float(x))
}
fn enumeration(value: &Value, allowed: &[&str]) -> Result<Value> {
    let v = value.as_str().context("Preview enum is unsupported.")?;
    let native = allowed
        .iter()
        .find(|x| x.eq_ignore_ascii_case(v))
        .context("Preview enum is unsupported.")?;
    Ok(s(*native))
}
fn font_name(value: &Value) -> Result<Value> {
    let name = value
        .as_str()
        .context("Preview font family/style is unsupported.")?;
    ensure!(
        !name.trim().is_empty()
            && name.len() <= 512
            && name.chars().count() <= 128
            && name.chars().all(|x| allowed_scalar(u32::from(x)).is_some()),
        "Preview font name is invalid or too long."
    );
    Ok(s(name))
}
fn color(value: &Value, relative: bool) -> Result<Value> {
    let v = value.as_str().context("Preview color is not a string.")?;
    if relative && matches!(v, "CellForeground" | "CellBackground") {
        return Ok(s(v));
    }
    let hex = v
        .strip_prefix('#')
        .or_else(|| v.strip_prefix("0x"))
        .context("Preview color needs # or 0x RGB.")?;
    ensure!(
        hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit()),
        "Preview color needs exactly six RGB digits."
    );
    Ok(s(format!("#{}", hex.to_ascii_uppercase())))
}
fn colors(src: &Value) -> Result<Value> {
    let mut dst = table();
    for (key, value) in tbl(src)? {
        let out = match key.as_str() {
            "transparent_background_colors" | "draw_bold_text_with_bright_colors" => flag(value)?,
            "normal" | "bright" | "dim" | "primary" | "cursor" | "vi_mode_cursor" | "selection" => {
                let mut group = table();
                let (keys, relative): (&[&str], bool) = match key.as_str() {
                    "normal" | "bright" | "dim" => (
                        &[
                            "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
                        ],
                        false,
                    ),
                    "primary" => (
                        &[
                            "background",
                            "foreground",
                            "dim_foreground",
                            "bright_foreground",
                        ],
                        false,
                    ),
                    "selection" => (&["text", "background"], true),
                    _ => (&["text", "cursor"], true),
                };
                for (name, v) in tbl(value)? {
                    ensure!(
                        keys.contains(&name.as_str()),
                        "Unsupported palette field in preview."
                    );
                    put(&mut group, name, color(v, relative)?);
                }
                group
            }
            "search" => {
                let mut search = table();
                for (kind, entry) in tbl(value)? {
                    ensure!(
                        matches!(kind.as_str(), "matches" | "focused_match"),
                        "Unsupported search color."
                    );
                    let mut group = table();
                    for (name, v) in tbl(entry)? {
                        ensure!(
                            matches!(name.as_str(), "foreground" | "background"),
                            "Unsupported search color."
                        );
                        put(&mut group, name, color(v, true)?);
                    }
                    put_section(&mut search, kind, group);
                }
                search
            }
            _ => bail!("Unsupported colors field in preview."),
        };
        put(&mut dst, key, out);
    }
    Ok(dst)
}
fn delta(src: &Value, min: i64, max: i64) -> Result<Value> {
    let mut out = table();
    for (key, value) in tbl(src)? {
        ensure!(
            matches!(key.as_str(), "x" | "y"),
            "Unsupported preview geometry."
        );
        put(&mut out, key, integer(value, min, max)?);
    }
    Ok(out)
}
fn font(src: &Value) -> Result<Value> {
    let mut dst = table();
    for (key, value) in tbl(src)? {
        let out = match key.as_str() {
            "normal" | "bold" | "italic" | "bold_italic" => {
                let mut group = table();
                for (k, v) in tbl(value)? {
                    ensure!(
                        matches!(k.as_str(), "family" | "style"),
                        "Unknown font face field."
                    );
                    put(&mut group, k, font_name(v)?);
                }
                group
            }
            "size" => number(value, 4.0, 64.0)?,
            "offset" | "glyph_offset" => delta(value, -16, 32)?,
            "builtin_box_drawing" => flag(value)?,
            _ => bail!("Unsupported font field in preview."),
        };
        put(&mut dst, key, out);
    }
    Ok(dst)
}
fn cursor_style(value: &Value, vi: bool) -> Result<Value> {
    if value.is_str() {
        let allowed: &[&str] = if vi {
            &["None", "Block", "Underline", "Beam"]
        } else {
            &["Block", "Underline", "Beam"]
        };
        return enumeration(value, allowed);
    }
    let mut out = table();
    for (key, value) in tbl(value)? {
        let v = match key.as_str() {
            "shape" => enumeration(value, &["Block", "Underline", "Beam"])?,
            "blinking" => enumeration(value, &["Never", "Off", "On", "Always"])?,
            _ => bail!("Unsupported cursor style."),
        };
        put(&mut out, key, v);
    }
    Ok(out)
}
fn cursor(src: &Value) -> Result<Value> {
    let mut dst = table();
    for (key, value) in tbl(src)? {
        let out = match key.as_str() {
            "style" => cursor_style(value, false)?,
            "vi_mode_style" => cursor_style(value, true)?,
            "blink_interval" => integer(value, 100, 10_000)?,
            "blink_timeout" => integer(value, 0, 255)?,
            "thickness" => number(value, 0.0, 1.0)?,
            "unfocused_hollow" => flag(value)?,
            _ => bail!("Unsupported cursor field in preview."),
        };
        put(&mut dst, key, out);
    }
    Ok(dst)
}
fn window(src: &Value, platform: Platform, forced: &mut Vec<String>) -> Result<Value> {
    let mut dst = table();
    for (key, value) in tbl(src)? {
        let out = match key.as_str() {
            "padding" => delta(value, 0, 64)?,
            "dynamic_padding" => flag(value)?,
            "opacity" => number(value, 0.0, 1.0)?,
            "decorations" => {
                let deco = enumeration(value, &["Full", "None", "Transparent", "Buttonless"])?;
                if platform != Platform::MacOS
                    && matches!(deco.as_str(), Some("Transparent" | "Buttonless"))
                {
                    forced.push(
                        "Transparent/Buttonless decorations are macOS-only; using Full.".into(),
                    );
                    s("Full")
                } else {
                    deco
                }
            }
            "blur" => {
                let blur = flag(value)?;
                if blur.as_bool() == Some(true) {
                    if matches!(platform, Platform::LinuxX11 | Platform::Windows) {
                        forced.push(
                            "Configured blur is not supported by this platform; using false."
                                .into(),
                        );
                        b(false)
                    } else {
                        forced.push(
                            "Blur requested; compositor/window-system effect is not verified."
                                .into(),
                        );
                        blur
                    }
                } else {
                    blur
                }
            }
            _ => bail!("Unsupported window field in preview."),
        };
        put(&mut dst, key, out);
    }
    Ok(dst)
}
fn dimensions(
    config: Dimensions,
    size: f64,
    scenario: Scenario,
    offset_x: f64,
    offset_y: f64,
) -> Result<Dimensions> {
    // This is a conservative bound on requested geometry, not a DPI or
    // compositor pixel prediction. Reject giant configured scenarios.
    let max_cols = (1400.0 / (size * 1.5 + offset_x.max(0.0)))
        .floor()
        .clamp(20.0, 100.0) as u32;
    let max_lines = (900.0 / (size * 2.0 + offset_y.max(0.0)))
        .floor()
        .clamp(8.0, 34.0) as u32;
    if scenario == Scenario::ConfiguredDimensions {
        ensure!(
            (10..=max_cols).contains(&config.columns) && (6..=max_lines).contains(&config.lines),
            "Configured dimensions are absent or exceed safe preview bounds."
        );
        return Ok(config);
    }
    // Common font sizes still get a readable native window. Keep the hard
    // maximum conservative for the large end of the editor's font range.
    Ok(Dimensions {
        columns: max_cols.min(80),
        lines: max_lines.min(26),
    })
}

pub fn project(
    raw: &toml::Value,
    model_window: &WindowConfig,
    platform: Platform,
    scenario: Scenario,
    title: &str,
) -> Result<Projection> {
    // Convert only the already bounded source DTO to compatible TOML 1.0,
    // then independently whitelist and validate its leaves. No raw full
    // input file or unknown table crosses this boundary.
    let text = toml10::to_string(raw).context("Unsupported preview values.")?;
    ensure!(
        text.len() <= 32 * 1024,
        "Preview visual fields exceed their size limit."
    );
    let src: Value = toml10::from_str(&text).context("Unsupported TOML 1.0 preview values.")?;
    let mut dst = table();
    let mut forced = vec![
        "Title is generated; dynamic title is disabled.".into(),
        "Root/imports, user shell/env and arbitrary commands are not used.".into(),
        "Native default command/Hints and clipboard shortcuts are suppressed; selected text may still update the platform PRIMARY selection.".into(),
        "IPC/OSC 52 and live reload are disabled; no write to source config.".into(),
        "Preview is not an OS sandbox; a user-observed result is not an automatic pixel measurement.".into(),
    ];
    let mut win = table();
    for (key, value) in tbl(&src)? {
        let out = match key.as_str() {
            "colors" => colors(value)?,
            "font" => font(value)?,
            "cursor" => cursor(value)?,
            "window" => {
                win = window(value, platform, &mut forced)?;
                continue;
            }
            _ => bail!("Unexpected non-visual preview field."),
        };
        put_section(&mut dst, key, out);
    }
    let size = dst
        .get("font")
        .and_then(|v| v.get("size"))
        .and_then(Value::as_float)
        .unwrap_or(11.25);
    let offset = dst.get("font").and_then(|v| v.get("offset"));
    let offset_x = offset
        .and_then(|v| v.get("x"))
        .and_then(Value::as_integer)
        .unwrap_or(0) as f64;
    let offset_y = offset
        .and_then(|v| v.get("y"))
        .and_then(Value::as_integer)
        .unwrap_or(0) as f64;
    let dims = dimensions(model_window.dimensions, size, scenario, offset_x, offset_y)?;
    let mut dimension_table = table();
    put(&mut dimension_table, "columns", i(dims.columns));
    put(&mut dimension_table, "lines", i(dims.lines));
    put(&mut win, "dimensions", dimension_table);
    let mut mode = StartupMode::Windowed;
    let mut level = WindowLevel::Normal;
    if scenario == Scenario::ConfiguredMode {
        mode = model_window.startup_mode;
        level = model_window.level;
        ensure!(
            mode != StartupMode::SimpleFullscreen || platform == Platform::MacOS,
            "SimpleFullscreen is macOS-only."
        );
        ensure!(
            level != WindowLevel::AlwaysOnTop || platform != Platform::LinuxWayland,
            "AlwaysOnTop cannot be reliably confirmed on Wayland."
        );
        forced.push("Explicit configured-mode trial: may cover the desktop; Close in the editor ends only this preview.".into());
    } else {
        forced.push(
            "Window starts Windowed at Normal level; configured fullscreen/always-on-top not used."
                .into(),
        );
    }
    if scenario != Scenario::ConfiguredDimensions {
        forced.push(format!(
            "Bounded sample geometry: {} columns × {} lines.",
            dims.columns, dims.lines
        ));
    } else {
        forced.push("Explicit configured-dimensions trial within safe limits.".into());
    }
    put(
        &mut win,
        "startup_mode",
        s(match mode {
            StartupMode::Windowed => "Windowed",
            StartupMode::Maximized => "Maximized",
            StartupMode::Fullscreen => "Fullscreen",
            StartupMode::SimpleFullscreen => "SimpleFullscreen",
        }),
    );
    put(
        &mut win,
        "level",
        s(if level == WindowLevel::AlwaysOnTop {
            "AlwaysOnTop"
        } else {
            "Normal"
        }),
    );
    put(&mut win, "title", s(title));
    put(&mut win, "dynamic_title", b(false));
    put(&mut dst, "window", win);
    Ok(Projection {
        visual: dst,
        forced,
    })
}

fn binding(key: &str, mods: &str, mode: Option<&str>) -> String {
    let mode = mode
        .map(|x| format!(", mode = \"{x}\""))
        .unwrap_or_default();
    format!("{{key = \"{key}\", mods = \"{mods}\", action = \"None\"{mode}}}")
}
fn keyboard(platform: Platform) -> String {
    // Exact triggers audited against release tags 0.15.1, 0.16.1, 0.17.0.
    // Empty required mode removes all overlapping stock rows at load time;
    // Vi Enter only suppresses the opener, preserving search confirmation.
    let mut all = vec![
        binding("Copy", "None", None),
        binding("Paste", "None", None),
        binding("y", "None", Some("Vi|~Search")),
        binding("y", "Shift", Some("Vi|~Search")),
        binding("Enter", "None", Some("Vi|~Search")),
        binding("o", "Control|Shift", None),
        binding("c", "Control|Shift", None),
        binding("v", "Control|Shift", None),
        binding("Insert", "Shift", None),
    ];
    if platform == Platform::MacOS {
        all.extend([
            binding("t", "Super", None),
            binding("n", "Super", None),
            binding("h", "Super|Alt", None),
            binding("f", "Control|Super", None),
            binding("c", "Super", None),
            binding("v", "Super", None),
        ]);
    }
    if platform == Platform::Windows {
        all.push(binding("Enter", "Alt", None));
    }
    format!("keyboard.bindings = [{}]", all.join(", "))
}
pub fn safety_options(platform: Platform) -> Vec<String> {
    let mut out = vec![
        "general.live_config_reload = false".to_owned(),
        "terminal.osc52 = \"Disabled\"".to_owned(),
        "selection.save_to_clipboard = false".to_owned(),
        "hints.enabled = []".to_owned(),
        "window.dynamic_title = false".to_owned(),
        keyboard(platform),
        "mouse.bindings = [{mouse = \"Middle\", action = \"None\"}]".to_owned(),
    ];
    if platform.unix() {
        out.push("general.ipc_socket = false".to_owned());
    }
    out
}
fn merge_table(base: &mut Value, added: Value) {
    for (k, v) in added.as_table().expect("static policy table") {
        let target = base.as_table_mut().expect("built table");
        if let Some(old) = target.get_mut(k)
            && old.is_table()
            && v.is_table()
        {
            merge_table(old, v.clone());
            continue;
        }
        target.insert(k.clone(), v.clone());
    }
}

pub fn helper_args(nonce: &str, scene: Scene, scalar: Option<u32>) -> [String; 4] {
    [
        "--preview-v1".into(),
        nonce.into(),
        scene.as_str().into(),
        scalar
            .map(|x| format!("{x:X}"))
            .unwrap_or_else(|| "-".into()),
    ]
}

pub fn command_program(path: &Path, platform: Platform) -> Result<String> {
    ensure!(path.is_absolute(), "Bundled helper path is not absolute.");
    let value = path.to_str().context("Bundled helper path is not UTF-8.")?;
    ensure!(
        !value.contains('"') && !value.chars().any(char::is_control),
        "Bundled helper path is not safely representable."
    );
    if platform == Platform::Windows {
        // Alacritty's ConPTY inner cmdline appends shell.program verbatim. Pass
        // a literal quoted token for its own CreateProcessW tokenizer. Outer
        // Command argv is still structured, never a shell command string.
        let value = value.strip_prefix(r"\\?\").unwrap_or(value);
        ensure!(
            value.encode_utf16().count() < 240 && value.as_bytes().get(1) == Some(&b':'),
            "Windows helper path is not a bounded local drive path."
        );
        Ok(format!("\"{value}\""))
    } else {
        Ok(value.into())
    }
}

pub fn config_text(
    projection: &Projection,
    platform: Platform,
    program: &str,
    args: &[String; 4],
) -> Result<String> {
    let mut cfg = projection.visual.clone();
    for option in safety_options(platform) {
        let parsed: Value =
            toml10::from_str(&option).context("Internal preview policy is invalid.")?;
        merge_table(&mut cfg, parsed);
    }
    let mut shell = table();
    put(&mut shell, "program", s(program));
    put(
        &mut shell,
        "args",
        Value::Array(args.iter().map(s).collect()),
    );
    put(
        cfg.get_mut("terminal").expect("policy terminal table"),
        "shell",
        shell,
    );
    let text = toml10::to_string(&cfg)?;
    ensure!(
        text.len() <= 64 * 1024 && toml10::from_str::<Value>(&text)? == cfg,
        "Preview TOML did not round trip."
    );
    Ok(text)
}
pub fn cli_args(
    config: &Path,
    dir: &Path,
    title: &str,
    platform: Platform,
    program: &str,
    args: &[String; 4],
) -> Vec<OsString> {
    let mut out = vec![
        "--config-file".into(),
        config.as_os_str().to_owned(),
        "--title".into(),
        title.into(),
        "--working-directory".into(),
        dir.as_os_str().to_owned(),
        "--option".into(),
    ];
    // Policy is repeated as independent CLI override, including when the
    // explicit scratch file is rejected and Alacritty falls back to defaults.
    out.extend(safety_options(platform).into_iter().map(OsString::from));
    out.push("--command".into());
    out.push(program.into());
    out.extend(args.iter().map(OsString::from));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_projection_omits_absent_fonts_and_rejects_nonvisual() {
        let raw:toml::Value = toml::from_str("[font.normal]\nfamily='monospace'\n[font]\nsize=15\n[colors.primary]\nbackground='0x123456'").unwrap();
        let p = project(
            &raw,
            &WindowConfig::default(),
            Platform::LinuxX11,
            Scenario::Ordinary,
            "fixed",
        )
        .unwrap();
        assert_eq!(
            p.visual["font"]["normal"]["family"].as_str(),
            Some("monospace")
        );
        assert!(p.visual["font"]["normal"].get("style").is_none());
        assert_eq!(
            p.visual["colors"]["primary"]["background"].as_str(),
            Some("#123456")
        );
        for bad in [
            "[general]\nimport=['evil']",
            "[font.normal]\nfamily='ok'\nprogram='bad'",
            "[window]\nopacity=inf",
            "[font]\nsize=9999",
            "[colors.indexed_colors]\nindex=17",
        ] {
            let raw: toml::Value = toml::from_str(bad).unwrap();
            assert!(
                project(
                    &raw,
                    &WindowConfig::default(),
                    Platform::LinuxX11,
                    Scenario::Ordinary,
                    "fixed"
                )
                .is_err(),
                "{bad}"
            );
        }
    }
    #[test]
    fn policy_roundtrip_and_cli_redundancy() {
        let p = project(
            &toml::from_str("").unwrap(),
            &WindowConfig::default(),
            Platform::LinuxX11,
            Scenario::Ordinary,
            "fixed",
        )
        .unwrap();
        for platform in [
            Platform::LinuxX11,
            Platform::LinuxWayland,
            Platform::MacOS,
            Platform::Windows,
        ] {
            let args = helper_args(
                "00000000000000000000000000000000",
                Scene::Font,
                Some(0x1F600),
            );
            let text = config_text(&p, platform, "/tmp/known-helper", &args).unwrap();
            let value: Value = toml10::from_str(&text).unwrap();
            assert_eq!(value["hints"]["enabled"].as_array().unwrap().len(), 0);
            assert_eq!(value["terminal"]["osc52"].as_str(), Some("Disabled"));
            assert_eq!(
                value["selection"]["save_to_clipboard"].as_bool(),
                Some(false)
            );
            assert_eq!(
                value["general"]["live_config_reload"].as_bool(),
                Some(false)
            );
            assert_eq!(
                value["general"].get("ipc_socket").and_then(|v| v.as_bool()),
                platform.unix().then_some(false)
            );
            assert!(value.get("env").is_none() && value["general"].get("import").is_none());
            let binds = value["keyboard"]["bindings"].as_array().unwrap();
            assert!(binds.iter().all(|v| v["action"].as_str() == Some("None")));
            let cli = cli_args(
                Path::new("/tmp/c"),
                Path::new("/tmp"),
                "fixed",
                platform,
                "/tmp/known-helper",
                &args,
            );
            let command = cli.iter().position(|x| x == "--command").unwrap();
            assert_eq!(cli.len() - command, 6);
            assert!(cli[..command].iter().any(|x| x == "hints.enabled = []"));
        }
    }
}
