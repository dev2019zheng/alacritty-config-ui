// Runs an explicitly selected real Alacritty CLI against an isolated file produced
// by the native editor. This is a dry-run parser check, not a GUI/IPC test.
use alacritty_native_core_tests::config_graph::ConfigGraph;
use anyhow::{Context, Result, ensure};
use std::{fs, process::Command};
use tempfile::TempDir;

fn main() -> Result<()> {
    let executable = std::env::args_os()
        .nth(1)
        .context("pass the Alacritty executable path")?;
    let version_output = Command::new(&executable).arg("--version").output()?;
    ensure!(version_output.status.success(), "version query failed");
    let version_text = String::from_utf8(version_output.stdout)?;
    let version = version_text
        .split_whitespace()
        .nth(1)
        .context("unknown version")?;
    let minor = version
        .split('.')
        .nth(1)
        .context("missing minor")?
        .parse::<u32>()?;
    println!("Actual CLI: {}", version_text.trim());

    let fixture = TempDir::new()?;
    let path = fixture.path().join("alacritty.toml");
    let mut graph = ConfigGraph::create(&path)?;
    let mut draft = graph.merged.clone();
    draft.window.opacity = 0.83;
    draft.window.padding.x = 9;
    draft.window.padding.y = 10;
    draft.font.size = 14.0;
    draft.font.offset.x = 1;
    draft.font.glyph_offset.y = 2;
    draft.mouse.hide_when_typing = true;
    draft.cursor.blink_interval = 600;
    draft.scrolling.history = 2000;
    draft.general.live_config_reload = true;
    if minor >= 17 {
        draft.mouse.bindings.push(toml::from_str(
            r#"mouse = "WheelUp"
action = "IncreaseFontSize""#,
        )?);
        draft.window.resize_increments = true;
    }
    graph.update(draft)?;
    graph.save()?;
    let before = fs::read(&path)?;
    let result = Command::new(&executable)
        .args(["migrate", "--dry-run", "-c"])
        .arg(&path)
        .output()?;
    ensure!(
        result.status.success(),
        "migration dry-run failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    ensure!(
        fs::read(&path)? == before,
        "dry-run unexpectedly modified the fixture"
    );
    println!(
        "PASS: native editor-generated TOML accepted by Alacritty migrate --dry-run; original fixture unchanged."
    );
    println!("Not tested: actual terminal rendering, effective values after startup, IPC, or GUI.");
    Ok(())
}
