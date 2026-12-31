use super::Severity;
use serde_json::Value as Json;
use toml::Value;

/// Explicit, conservative subset of documented stable Alacritty 0.15–0.17 fields.
/// No assertions about unknown nested keys, executable commands, env names or compositor support.
pub fn check(
    value: &Value,
    version: Option<u32>,
    platform: &str,
) -> Vec<(&'static str, Severity, Vec<String>)> {
    let schema = serde_json::to_value(crate::config_types::EditorConfig::default()).unwrap();
    let mut out = Vec::new();
    let Some(table) = value.as_table() else {
        return out;
    };
    const KNOWN: &[&str] = &[
        "env",
        "terminal",
        "hints",
        "bell",
        "debug",
        "live_config_reload",
        "import",
        "shell",
        "working_directory",
        "ipc_socket",
        "key_bindings",
        "mouse_bindings",
        "draw_bold_text_with_bright_colors",
    ];
    for (key, v) in table {
        if let Some(s) = schema.get(key) {
            walk(v, s, &mut vec![key.clone()], &mut out);
        } else if KNOWN.contains(&key.as_str()) {
            if !matches!(key.as_str(), "import" | "live_config_reload" | "env") {
                out.push((
                    if matches!(
                        key.as_str(),
                        "shell"
                            | "working_directory"
                            | "ipc_socket"
                            | "key_bindings"
                            | "mouse_bindings"
                            | "draw_bold_text_with_bright_colors"
                    ) {
                        "legacy"
                    } else {
                        "notEditable"
                    },
                    Severity::Info,
                    vec![key.clone()],
                ));
            }
            if key == "env"
                && !v
                    .as_table()
                    .is_some_and(|table| table.values().all(Value::is_str))
                || key == "live_config_reload" && !v.is_bool()
            {
                out.push(("type", Severity::Error, vec![key.clone()]));
            }
        } else {
            out.push(("unknownField", Severity::Info, vec![key.clone()]));
        }
    }
    let platform_known = matches!(
        platform,
        "macOS" | "Windows" | "Linux X11" | "Linux Wayland" | "Linux (unknown)"
    );
    if let Some(window) = value.get("window") {
        for (field, allowed) in [
            ("option_as_alt", platform == "macOS"),
            (
                "blur",
                matches!(platform, "macOS" | "Linux Wayland" | "Linux (unknown)"),
            ),
            (
                "resize_increments",
                platform == "macOS"
                    || platform == "Linux X11"
                    || platform == "Linux (unknown)"
                    || platform == "Linux Wayland" && version == Some(17),
            ),
        ] {
            if platform_known
                && window
                    .get(field)
                    .is_some_and(|v| v.as_bool() != Some(false) && v.as_str() != Some("None"))
                && !allowed
                && (!field.eq("resize_increments") || version.is_some())
            {
                out.push((
                    "platform",
                    Severity::Warning,
                    vec!["window".into(), field.into()],
                ));
            }
        }
        if platform_known
            && platform != "macOS"
            && window.get("startup_mode").and_then(Value::as_str) == Some("SimpleFullscreen")
        {
            out.push((
                "platform",
                Severity::Warning,
                vec!["window".into(), "startup_mode".into()],
            ));
        }
        if window.get("blur").and_then(Value::as_bool) == Some(true) && platform == "Linux Wayland"
        {
            out.push((
                "compositor",
                Severity::Info,
                vec!["window".into(), "blur".into()],
            ));
        }
        if platform_known
            && platform != "macOS"
            && matches!(
                window.get("decorations").and_then(Value::as_str),
                Some("Transparent" | "Buttonless")
            )
        {
            out.push((
                "platform",
                Severity::Warning,
                vec!["window".into(), "decorations".into()],
            ));
        }
        if window.get("startup_mode").is_some() {
            out.push((
                "newWindow",
                Severity::Info,
                vec!["window".into(), "startup_mode".into()],
            ));
        }
        if window.get("dimensions").is_some() {
            out.push((
                "newWindow",
                Severity::Info,
                vec!["window".into(), "dimensions".into()],
            ));
        }
    }
    if version.is_some_and(|v| v < 17)
        && value
            .get("mouse")
            .and_then(|v| v.get("bindings"))
            .and_then(Value::as_array)
            .is_some_and(|a| {
                a.iter().any(|b| {
                    matches!(
                        b.get("mouse").and_then(Value::as_str),
                        Some("WheelUp" | "WheelDown")
                    )
                })
            })
    {
        out.push((
            "version",
            Severity::Error,
            vec!["mouse".into(), "bindings".into()],
        ));
    }
    out
}
fn walk(
    v: &Value,
    s: &Json,
    keys: &mut Vec<String>,
    out: &mut Vec<(&'static str, Severity, Vec<String>)>,
) {
    if keys.len() > 64 || out.len() >= 4096 {
        return;
    }
    let p = keys.join(".");
    let special = matches!(p.as_str(), "cursor.style" | "cursor.vi_mode_style");
    if special && v.is_str() {
        if !matches!(v.as_str(), Some("Block" | "Underline" | "Beam"))
            && !(p == "cursor.vi_mode_style" && v.as_str() == Some("None"))
        {
            out.push(("enum", Severity::Error, keys.clone()));
        }
        return;
    }
    let optional_schema = match p.as_str() {
        "cursor.vi_mode_style" => {
            Some(serde_json::to_value(crate::config_types::CursorStyleConfig::default()).unwrap())
        }
        "colors.dim" => {
            Some(serde_json::to_value(crate::config_types::NamedColors::default_dim()).unwrap())
        }
        _ => None,
    };
    let s = optional_schema.as_ref().unwrap_or(s);
    if let Some(table) = s.as_object()
        && let Some(vs) = v.as_table()
    {
        for (k, v) in vs {
            keys.push(k.clone());
            if let Some(s) = table.get(k) {
                walk(v, s, keys, out);
            } else if !(p.starts_with("colors")
                && matches!(k.as_str(), "foreground" | "background" | "text" | "cursor"))
            {
                out.push(("notEditable", Severity::Info, keys.clone()));
            }
            keys.pop();
        }
        return;
    }
    if s.is_null() {
        if matches!(
            p.as_str(),
            "colors.primary.dim_foreground" | "colors.primary.bright_foreground"
        ) && v
            .as_str()
            .is_some_and(|c| c != "None" && c.parse::<crate::config_types::Rgb>().is_err())
        {
            out.push(("color", Severity::Error, keys.clone()));
        }
        return;
    } // Optional polymorphic native tables are intentionally not inferred from defaults.
    if !(s.is_boolean() && v.is_bool()
        || s.is_string() && v.is_str()
        || s.is_number() && (v.is_integer() || v.is_float())
        || s.is_array() && v.is_array())
    {
        out.push(("type", Severity::Error, keys.clone()));
        return;
    }
    if p.starts_with("colors.")
        && s.is_string()
        && v.as_str().is_some_and(|c| {
            c.parse::<crate::config_types::Rgb>().is_err()
                && !matches!(c, "CellForeground" | "CellBackground")
        })
    {
        out.push(("color", Severity::Error, keys.clone()));
    }
    if matches!(p.as_str(), "keyboard.bindings" | "mouse.bindings")
        && let Some(items) = v.as_array()
    {
        if items.iter().any(|row| !row.is_table()) {
            out.push(("type", Severity::Error, keys.clone()));
        }
        if items.iter().any(|row| row.get("command").is_some()) {
            out.push(("notEditable", Severity::Info, keys.clone()));
        }
    }
    let num = v.as_float().or_else(|| v.as_integer().map(|v| v as f64));
    if let Some(num) = num {
        let valid = match p.as_str() {
            "window.opacity" | "cursor.thickness" => (0.0..=1.).contains(&num),
            "font.size" => num.is_finite() && num > 0.,
            "scrolling.history" => (0.0..=100_000.).contains(&num) && v.is_integer(),
            "window.dimensions.columns"
            | "window.dimensions.lines"
            | "window.padding.x"
            | "window.padding.y"
            | "cursor.blink_interval"
            | "cursor.blink_timeout"
            | "scrolling.multiplier" => num >= 0. && v.is_integer(),
            _ => true,
        };
        if !valid {
            out.push(("range", Severity::Error, keys.clone()));
        }
    }
    let allowed = match p.as_str() {
        "window.decorations" => &["Full", "None", "Transparent", "Buttonless"][..],
        "window.startup_mode" => &["Windowed", "Maximized", "Fullscreen", "SimpleFullscreen"][..],
        "window.level" => &["Normal", "AlwaysOnTop"][..],
        "window.option_as_alt" => &["OnlyLeft", "OnlyRight", "Both", "None"][..],
        "cursor.style.shape" | "cursor.vi_mode_style.shape" => &["Block", "Underline", "Beam"][..],
        "cursor.style.blinking" | "cursor.vi_mode_style.blinking" => {
            &["Never", "Off", "On", "Always"][..]
        }
        _ => &[][..],
    };
    if !allowed.is_empty() && !v.as_str().is_some_and(|s| allowed.contains(&s)) {
        out.push(("enum", Severity::Error, keys.clone()));
    }
}
