#!/usr/bin/env python3
"""Strict active-only native auto-theme regression (temporary Linux fixtures).

The optional root timestamp compatibility mode stays OFF. We prove the real
pre-enable terminal and its initial reviewed import change, then fully restart
that fixture's Alacritty process exactly once as documented for upstream
0.15–0.17. Ten real portal transitions must affect the same restarted terminal
and exact window via read-only IPC, without touching root bytes or metadata.
No writes to the invoking desktop settings, no IPC config writes, no mocks.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
import traceback
from pathlib import Path

from linux_smoke import (
    WebDriver, check, digest, free_port, prepare_fixture, stop_process,
    theme_smoke, wait_for,
)
from v13_smoke import (
    PrivatePortal, RuntimeProbe, assert_hashes, click, file_state, find_active,
    native_select, nav, primary_bg, testid, visible, wait_clean,
)


def launch_terminal(executable, root, socket_path, env, directory, terminal_log):
    """Use the same fixture marker and read-only IPC target as the main smoke."""
    return subprocess.Popen(
        [str(executable), "--config-file", str(root), "--socket", str(socket_path),
         "-o", "font.size=15.5", "--hold", "-e", "/bin/sleep", "120"],
        env=env, cwd=directory, stdout=terminal_log, stderr=subprocess.STDOUT,
        start_new_session=True,
    )


def assert_same_window(probe, terminal, pid, window_id):
    check(terminal.poll() is None and terminal.pid == pid,
          "Alacritty restarted unexpectedly after the one documented restart")
    check(probe.window_id == window_id and probe._actual_window_id() == window_id,
          "Exact running Alacritty fixture window changed or disappeared")


def strict_workflow(wd, root, saved_hashes, app, portal,
                    executable, env, directory, artifacts, original_terminal,
                    terminal_log, set_terminal):
    """The sole restart is owned by the fixture launcher, not app behavior."""
    old_socket = directory / "alacritty-pre-enable.sock"
    original_probe = RuntimeProbe(executable, env, original_terminal, old_socket, artifacts)
    dark = app.parent / "themes" / "tokyo_night.toml"
    light = app.parent / "themes" / "github_light.toml"
    expected = {"light": primary_bg(light), "dark": primary_bg(dark)}
    check(expected["light"] != expected["dark"], "Strict fixture themes must be distinct")
    original_root = tomllib.loads(root.read_text(encoding="utf-8"))
    original_pid, original_window = original_terminal.pid, original_probe.window_id
    original_probe.wait("strict pre-enable original process and exact window", root, None, expected["dark"])
    assert_same_window(original_probe, original_terminal, original_pid, original_window)
    nav(wd, "Themes")
    wait_for("strict fixture real Dark portal in application", lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.textContent.trim()==="Dark";',
        testid("auto-system-status"),
    ))
    check(wd.read_dom('return document.querySelector(arguments[0])?.getAttribute("aria-pressed")==="true";',
                      testid("auto-manual")), "Strict fixture did not start Manual")
    click(wd, testid("auto-follow"))
    opt_in = testid("auto-root-metadata-reload")
    wait_for("optional notification offered", lambda: visible(wd, opt_in))
    check(wd.read_dom('return document.querySelector(arguments[0])?.checked===false;', opt_in),
          "Compatibility root metadata option must default OFF")
    # Intentionally never click the compatibility option in this test.
    native_select(wd, testid("auto-light"), light)
    native_select(wd, testid("auto-dark"), dark)
    wait_for("strict two-slot draft enables Save", wd.save_enabled)
    assert_hashes(saved_hashes, "Strict slot draft wrote original files before Save")
    root_before_review = file_state(root)
    click(wd, '[data-guide="save"]')
    wait_for("strict authorization review", lambda: visible(wd, testid("auto-confirm")))
    check(wd.read_dom(
        'const d=document.querySelector("dialog.auto-review[open]");'
        'return !!d&&d.textContent.includes("Fully restart Alacritty once")'
        '&&d.textContent.includes("no root file changes")'
        '&&!d.textContent.includes("You explicitly selected compatibility reload");'),
        "Strict review omitted the upstream one-time restart/no-root-change caveat")
    check(file_state(root) == root_before_review, "Strict review touched root metadata")
    click(wd, testid("auto-cancel"))
    wait_for("strict review canceled", lambda: not visible(wd, testid("auto-confirm")))
    check(file_state(root) == root_before_review, "Canceled strict review touched root")
    assert_hashes(saved_hashes, "Canceled strict review wrote original sources")
    wait_for("strict draft retained after canceled review", wd.save_enabled)
    click(wd, '[data-guide="save"]')
    click(wd, testid("auto-confirm"))
    active = wait_for("strict real managed import", lambda: find_active(root))
    wait_clean(wd, root)
    wait_for("managed strict restart caveat shown", lambda: "fully restart Alacritty once" in wd.text())
    check("Compatibility reload authorized" not in wd.text(),
          "Strict policy unexpectedly authorized root metadata notification")
    other_snapshot = {p: h for p, h in saved_hashes.items() if p != str(root)}
    assert_hashes(other_snapshot, "Strict enable wrote original import/preset files")
    slots = {mode: active.parent / f"{mode}.toml" for mode in ("light", "dark")}
    slot_state = {mode: file_state(path) for mode, path in slots.items()}
    check(active.read_bytes() == slots["dark"].read_bytes(),
          "Initial strict active file is not exact Dark snapshot")
    # Root enable was an explicit reviewed edit. It should reload even before
    # the documented restart; proof requires changed actual import paths, not
    # just the coincidentally identical initial Tokyo Night background.
    original_probe.wait("strict original process after reviewed import enable", root, active, expected["dark"])
    assert_same_window(original_probe, original_terminal, original_pid, original_window)
    enabled_root = file_state(root)

    # Upstream's config watcher does not reliably resubscribe after import-list
    # changes. Restart THIS fixture process fully, once, from the real root.
    # A new socket excludes accidental queries to an old process.
    stop_process(original_terminal)
    check(original_terminal.poll() is not None, "Original fixture process did not stop")
    socket_path = directory / "alacritty-strict-restarted.sock"
    check(not socket_path.exists(), "Restart fixture socket unexpectedly already exists")
    terminal = launch_terminal(executable, root, socket_path, env, directory, terminal_log)
    set_terminal(terminal)  # caller owns cleanup even if subsequent assertions fail
    check(terminal.pid != original_pid, "Full fixture restart reused the original process")
    probe = RuntimeProbe(executable, env, terminal, socket_path, artifacts)
    pid, window_id = terminal.pid, probe.window_id
    probe.wait("strict restarted actual managed process and exact window", root, active, expected["dark"])
    assert_same_window(probe, terminal, pid, window_id)
    check(file_state(root) == enabled_root, "Restart of Alacritty unexpectedly touched root metadata")

    for index in range(10):
        mode = "light" if index % 2 == 0 else "dark"
        portal.set_appearance(mode)
        wait_for(f"strict managed active {mode} {index+1}/10",
                 lambda: primary_bg(active) == expected[mode], timeout=30)
        probe.wait(f"strict actual Alacritty {mode} {index+1}/10", root, active, expected[mode])
        assert_same_window(probe, terminal, pid, window_id)
        check(file_state(root) == enabled_root,
              f"Strict transition {index+1}/10 changed root bytes, identity, mode, mtime or ctime")
        check(active.read_bytes() == slots[mode].read_bytes(),
              f"Strict transition {index+1}/10 wrong active snapshot")
        check({mode: file_state(path) for mode, path in slots.items()} == slot_state,
              "Strict OS transition modified slot snapshots")
        assert_hashes(other_snapshot, "Strict OS transition modified original import/preset files")
    print("PASS strict active-only 10 genuine portal transitions on one restarted actual PID/window; root hash/inode/mode/mtime/ctime unchanged", flush=True)

    before = file_state(active)
    portal.set_appearance("dark")
    time.sleep(2)
    check(file_state(active) == before and file_state(root) == enabled_root,
          "Identical strict system preference rewrote active or root")

    # Non-active edit and pause/resume must keep the root wholly untouched too.
    alternate = app.parent / "themes" / "solarized_light.toml"
    alternate_bg = primary_bg(alternate)
    check(alternate_bg != expected["light"], "Alternate strict palette not distinct")
    native_select(wd, testid("auto-light"), alternate)
    wait_for("strict nonactive draft enables Save", wd.save_enabled)
    click(wd, '[data-guide="save"]')
    click(wd, testid("auto-confirm"))
    wait_clean(wd, root)
    check(file_state(active) == before and file_state(root) == enabled_root,
          "Strict non-active slot Save touched active or root")
    check(primary_bg(slots["light"]) == alternate_bg, "Strict nonactive snapshot was not saved")
    assert_hashes(other_snapshot, "Strict nonactive Save modified original sources")
    click(wd, testid("auto-pause"))
    paused = file_state(active)
    portal.set_appearance("light")
    time.sleep(2)
    check(file_state(active) == paused and file_state(root) == enabled_root,
          "Paused strict mode touched active or root")
    click(wd, testid("auto-resume"))
    wait_for("strict resume applies latest Light slot", lambda: primary_bg(active) == alternate_bg)
    probe.wait("strict resumed actual Light window", root, active, alternate_bg)
    assert_same_window(probe, terminal, pid, window_id)
    check(file_state(root) == enabled_root, "Strict resume touched root metadata")
    assert_hashes(other_snapshot, "Strict resume modified original sources")

    # Restore original import list is explicitly reviewed root mutation.
    click(wd, testid("auto-manual"))
    click(wd, testid("auto-restore"))
    wait_for("strict disable review Save available", wd.save_enabled)
    click(wd, '[data-guide="save"]')
    click(wd, testid("auto-confirm"))
    wait_clean(wd, root)
    check(find_active(root) is None, "Strict disable left managed import in root")
    text = root.read_text(encoding="utf-8")
    check(tomllib.loads(text) == original_root and "# CI-only isolated root comment" in text,
          "Strict restore-original lost original imports or settings/comments")
    probe.wait("strict disabled actual original palette", root, None, expected["dark"])
    assert_same_window(probe, terminal, pid, window_id)
    disabled_root, disabled_active = file_state(root), file_state(active)
    portal.set_appearance("dark")
    time.sleep(2)
    check(file_state(root) == disabled_root and file_state(active) == disabled_active,
          "Disabled strict policy still writes files")
    assert_hashes(other_snapshot, "Strict disable modified original sources")

    return {
        "result": "pass", "fixture": "synthetic", "alacritty": "0.17.0",
        "autoReloadPolicy": "strict-active-only", "rootMetadataOptIn": False,
        "explicitFixtureRestarts": 1, "realPortalTransitions": 10,
        "originalPid": original_pid, "originalWindowId": original_window,
        "testedPid": pid, "testedWindowId": window_id,
        "scope": [
            "actual pre-enable process and exact read-only global/window IPC",
            "unchecked compatibility and strict review/cancel",
            "one full fixture process restart after enabling new imports",
            "ten actual portal flips on same new Alacritty PID and exact window",
            "root bytes, file identity, permissions, mtime and ctime unchanged",
            "exact active slot and original import/preset/snapshot preservation",
            "duplicate, non-active slot Save, pause/resume, disable/restore original",
        ],
    }


def run(args):
    app = args.app.resolve(strict=True)
    executable = args.alacritty.resolve(strict=True)
    artifacts = args.artifacts.resolve()
    artifacts.mkdir(parents=True, exist_ok=True)
    (artifacts / "result.json").unlink(missing_ok=True)
    driver_binary, native_driver = shutil.which("tauri-driver"), shutil.which("WebKitWebDriver")
    check(driver_binary and native_driver, "Install pinned native WebDriver")
    check(os.environ.get("DISPLAY"), "Strict smoke requires actual Xvfb display")
    check(subprocess.check_output([str(executable), "--version"], text=True, timeout=10)
          .split()[1] == "0.17.0", "Strict smoke requires pinned Alacritty 0.17.0")
    with tempfile.TemporaryDirectory(prefix="alacritty-ui-strict-smoke-", dir="/tmp") as temp:
        directory = Path(temp)
        env, root, base, extra = prepare_fixture(directory)
        port, native_port = free_port(), free_port()
        while native_port == port:
            native_port = free_port()
        wd = WebDriver(port)
        driver = terminal = portal = None
        def set_terminal(process):
            nonlocal terminal
            terminal = process
        with (artifacts / "tauri-driver.log").open("wb") as driver_log, (artifacts / "alacritty.log").open("wb") as terminal_log:
            try:
                portal = PrivatePortal(env)
                portal.start()  # actual Settings backend, no mock/fallback
                driver = subprocess.Popen(
                    [driver_binary, "--port", str(port), "--native-port", str(native_port),
                     "--native-driver", native_driver],
                    env=env, cwd=directory, stdout=driver_log, stderr=subprocess.STDOUT,
                    start_new_session=True,
                )
                wait_for("strict Tauri driver readiness", wd.ready, timeout=25)
                wd.start(app)
                _, saved_hashes = theme_smoke(wd, root, base, extra, app)
                terminal = launch_terminal(executable, root, directory / "alacritty-pre-enable.sock",
                                           env, directory, terminal_log)
                result = strict_workflow(wd, root, saved_hashes, app, portal,
                                         executable, env, directory, artifacts, terminal,
                                         terminal_log, set_terminal)
            except BaseException:
                (artifacts / "failure.txt").write_text(traceback.format_exc(), encoding="utf-8")
                wd.diagnostics(artifacts)
                raise
            finally:
                active_failure = sys.exc_info()[0] is not None
                cleanup_errors = []
                tasks = [('WebDriver', wd.close),
                         ('fixture terminal', lambda: stop_process(terminal)),
                         ('fixture driver', lambda: stop_process(driver))]
                if portal is not None:
                    tasks.append(('private document portal', portal.close))
                for name, cleanup in tasks:
                    try:
                        cleanup()
                    except Exception as error:
                        cleanup_errors.append(f'{name}: {type(error).__name__}: {error}')
                if cleanup_errors:
                    (artifacts / "cleanup-error.txt").write_text("\n".join(cleanup_errors), encoding="utf-8")
                    if not active_failure:
                        raise RuntimeError("Strict native smoke cleanup failed: " + "; ".join(cleanup_errors))
    # A successful scenario is not a successful run until its own fixture is cleaned up.
    (artifacts / "result.json").write_text(json.dumps(result, indent=2), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", required=True, type=Path, help="Actual production Tauri binary")
    parser.add_argument("--alacritty", required=True, type=Path, help="Actual Alacritty 0.17.0 binary")
    parser.add_argument("--artifacts", required=True, type=Path)
    run(parser.parse_args())
