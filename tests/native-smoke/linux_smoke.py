#!/usr/bin/env python3
"""Actual Linux Tauri WebDriver smoke; only temporary, synthetic configurations.

This uses Tauri/WebKit's documented W3C WebDriver HTTP interface, rather than
running the Vite UI, browser mock, or invoking the backend from test JS.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import shutil
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import time
import tomllib
import traceback
import urllib.error
import urllib.request
from pathlib import Path

ELEMENT_KEY = "element-6066-11e4-a52e-4f735466cecf"
THEME_NAME = "ci-native-theme"
THEME_FILENAME = "tokyo_night.toml"


def check(condition, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def hashes(paths: list[Path]) -> dict[str, str]:
    return {str(path): digest(path) for path in paths}


def wait_for(description, condition, timeout=35):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        result = condition()
        if result:
            return result
        time.sleep(0.15)
    raise TimeoutError(f"Timed out waiting for {description}")


class WebDriver:
    def __init__(self, port: int):
        self.url = f"http://127.0.0.1:{port}"
        # Local WebDriver traffic must not use an inherited HTTP proxy.
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        self.session_id: str | None = None

    def request(self, method: str, path: str, payload=None, timeout=10):
        data = None if payload is None else json.dumps(payload).encode()
        req = urllib.request.Request(
            self.url + path, data=data, method=method,
            headers={"Content-Type": "application/json; charset=utf-8"},
        )
        try:
            with self.opener.open(req, timeout=timeout) as response:
                result = json.load(response)
        except urllib.error.HTTPError as exc:
            raise RuntimeError(
                f"WebDriver {method} {path}: HTTP {exc.code}: "
                f"{exc.read().decode(errors='replace')[:2000]}"
            ) from exc
        # W3C WebDriver reports command errors with HTTP 4xx/5xx (handled
        # above). A successful execute/sync result may itself contain a
        # user-visible "error" field: it is observation data, not a protocol
        # error. Keep the entire successful result so callers can wait for
        # the actual UI error to clear or assert its expected contents.
        if not isinstance(result, dict) or "value" not in result:
            raise RuntimeError(f"WebDriver {method} {path}: missing response value")
        return result["value"]

    def start(self, app: Path):
        value = self.request("POST", "/session", {
            "capabilities": {
                "alwaysMatch": {
                    "browserName": "wry",
                    "tauri:options": {"application": str(app)},
                },
                "firstMatch": [{}],
            }
        }, timeout=60)
        check(isinstance(value, dict) and value.get("sessionId"), "Missing WebDriver session ID")
        self.session_id = value["sessionId"]
        self.command("POST", "/timeouts", {"implicit": 0, "pageLoad": 30000, "script": 10000})

    def command(self, method, path, payload=None, timeout=10):
        check(self.session_id is not None, "WebDriver session not started")
        return self.request(method, f"/session/{self.session_id}{path}", payload, timeout=timeout)

    def ready(self) -> bool:
        try:
            value = self.request("GET", "/status", timeout=2)
            return bool(isinstance(value, dict) and value.get("ready"))
        except (OSError, RuntimeError, ValueError):
            return False

    def read_dom(self, script: str, *args):
        # All scripts in the test are read-only UI assertions. User interactions
        # use real WebDriver element click/clear/value commands.
        return self.command("POST", "/execute/sync", {"script": script, "args": list(args)})

    def elements(self, selector: str, using="css selector"):
        return self.command("POST", "/elements", {"using": using, "value": selector})

    def element(self, selector: str, using="css selector"):
        items = self.elements(selector, using)
        check(len(items) == 1, f"Expected one element for {selector!r}, got {len(items)}")
        return items[0][ELEMENT_KEY]

    def click(self, selector: str, using="css selector"):
        self.command("POST", f"/element/{self.element(selector, using)}/click", {})

    def fill(self, selector: str, value: str):
        element = self.element(selector)
        self.command("POST", f"/element/{element}/clear", {})
        self.command("POST", f"/element/{element}/value", {"text": value, "value": list(value)})

    def save_enabled(self):
        return self.read_dom(
            'const node = document.querySelector("[data-guide=save]"); return !!node && !node.disabled;'
        )

    def editor_state(self, current_theme=None):
        # The status span is sometimes hidden at narrow widths; innerText is
        # layout-dependent and may include whitespace from the leading icon.
        # Read the exact label and button state in one DOM snapshot.
        return self.read_dom(
            "const status = document.querySelector('.toolbar .status');"
            "const label = status?.querySelector('span');"
            "const save = document.querySelector('[data-guide=save]');"
            "const reload = document.querySelector('button[title=\"Reload configuration\"]');"
            # A mounted but closed native dialog may retain a local error
            # from an intentionally rejected review. It is not an active
            # editor error. Still report every active notice, including open
            # dialogs and page-wide notices, and preserve closed diagnostics.
            "const errors = [...document.querySelectorAll('.notice.error[role=alert]')];"
            "const activeErrors = errors.filter(e => !e.closest('dialog:not([open])'));"
            "const error = activeErrors[0];"
            "const rootPath = document.querySelector('.filepath')?.title ?? null;"
            "const tile = [...document.querySelectorAll('button.tile')].find(t => t.title === arguments[0]);"
            "return {label: label?.textContent.trim() ?? null,"
            " labelTextContent: label?.textContent ?? null, labelInnerText: label?.innerText ?? null,"
            " statusTextContent: status?.textContent ?? null, statusInnerText: status?.innerText ?? null,"
            " saveDisabled: save ? save.disabled : null, reloadDisabled: reload ? reload.disabled : null,"
            " dialogOpen: !!document.querySelector('dialog[open]'), error: error?.textContent.trim() ?? null,"
            " activeErrors: activeErrors.map(e=>e.textContent.trim()),"
            " closedDialogErrors: errors.filter(e=>e.closest('dialog:not([open])')).map(e=>e.textContent.trim()),"
            " rootPath,"
            " currentTheme: !!tile?.querySelector('.current'),"
            " viewport: {width: window.innerWidth, height: window.innerHeight, dpr: window.devicePixelRatio}};",
            current_theme,
        )

    def text(self):
        return self.read_dom("return document.body.innerText;")

    def close(self):
        if self.session_id is not None:
            try:
                self.command("DELETE", "", timeout=5)
            except Exception as exc:
                print(f"WebDriver session cleanup: {exc}", flush=True)
            finally:
                self.session_id = None

    def diagnostics(self, artifacts: Path):
        if self.session_id is None:
            return
        try:
            (artifacts / "screen.png").write_bytes(base64.b64decode(self.command("GET", "/screenshot")))
            (artifacts / "page.txt").write_text(self.text(), encoding="utf-8")
        except Exception as exc:
            (artifacts / "screenshot-error.txt").write_text(str(exc), encoding="utf-8")


def stop_process(process: subprocess.Popen | None) -> None:
    if process is None:
        return
    # Child tree is exclusively the app/driver or isolated terminal started by
    # this test. No system-wide killall/pkill.
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        process.wait(timeout=8)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait(timeout=5)


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def prepare_fixture(directory: Path):
    env = os.environ.copy()
    for key in ("ALACRITTY_SOCKET", "ALACRITTY_WINDOW_ID", "WAYLAND_DISPLAY", "WAYLAND_SOCKET"):
        env.pop(key, None)
    for key, name in [
        ("HOME", "home"), ("XDG_CONFIG_HOME", "config"), ("XDG_CACHE_HOME", "cache"),
        ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_RUNTIME_DIR", "runtime"),
        ("XDG_CONFIG_DIRS", "config-fallback"),
    ]:
        path = directory / name
        path.mkdir(mode=0o700)
        env[key] = str(path)
    env["GDK_BACKEND"] = "x11"
    env["LIBGL_ALWAYS_SOFTWARE"] = "1"
    env["LC_ALL"] = "C.UTF-8"
    root = Path(env["XDG_CONFIG_HOME"]) / "alacritty" / "alacritty.toml"
    root.parent.mkdir()
    root.write_text(
        '# CI-only isolated root comment\n'
        '[general]\nimport = ["base.toml", "extra.toml"]\n'
        'live_config_reload = true\nipc_socket = true\n'
        '[window]\ntitle = "Native smoke fixture"\n',
        encoding="utf-8",
    )
    base = root.with_name("base.toml")
    base.write_text('# CI-only base\n[font]\nsize = 13.0\n[cursor]\nblink_interval = 600\n', encoding="utf-8")
    extra = root.with_name("extra.toml")
    extra.write_text('# CI-only extra import\n[env]\nCI_SMOKE_MARKER = "kept"\n', encoding="utf-8")
    return env, root, base, extra


def wait_editor_state(wd: WebDriver, description, label, *, save_disabled,
                      file_created=None, dialog_closed=False, current_theme=None,
                      reload_ready=False, timeout=35):
    state = None

    def ready():
        nonlocal state
        state = wd.editor_state(str(current_theme) if current_theme is not None else None)
        return (
            state["label"] == label and state["saveDisabled"] is save_disabled
            and (file_created is None or file_created.is_file())
            and (not dialog_closed or not state["dialogOpen"])
            and (current_theme is None or state["currentTheme"])
            and (not reload_ready or (state["reloadDisabled"] is False and state["error"] is None))
        )

    try:
        wait_for(description, ready, timeout=timeout)
    except TimeoutError as exc:
        raise TimeoutError(
            f"{exc}; expected label={label!r}, saveDisabled={save_disabled}, "
            f"fileCreated={file_created is None or file_created.is_file()}, "
            f"dialogClosed={dialog_closed}, currentTheme={current_theme}, reloadReady={reload_ready}; "
            f"last DOM state={json.dumps(state, ensure_ascii=False)}"
        ) from exc


def guide_smoke(wd: WebDriver, initial_hashes):
    check(not wd.read_dom("return !!document.querySelector('.driver-popover');"),
          "Optional tour must not start automatically")
    # Fresh fixture: prove the optional invitation and labeled manual entry are
    # actually visible at the native test viewport, not merely in the DOM.
    wait_for("visible first-run invitation and labeled toolbar Help", lambda: wd.read_dom(
        "const visible = el => { if (!el) return false; const r = el.getBoundingClientRect();"
        " const style = getComputedStyle(el); return r.width > 0 && r.height > 0"
        " && style.display !== 'none' && style.visibility === 'visible' && Number(style.opacity) > 0"
        " && r.bottom > 0 && r.right > 0 && r.left < innerWidth && r.top < innerHeight; };"
        "const invites = [...document.querySelectorAll('.quickstart[aria-label=\"Optional quick start\"]')];"
        "const invite = invites[0]; const start = invite?.querySelector('button.start');"
        "const help = document.querySelector('[data-guide=help]');"
        "const label = help?.querySelector('.guide-label');"
        "return invites.length === 1 && visible(invite) && visible(start) && !start.disabled"
        " && start.textContent.trim() === 'Quick start' && visible(help) && !help.disabled"
        " && visible(label) && label.textContent.trim() === 'Guide'"
        " && help.getAttribute('aria-label') === 'Quick start help';"
    ))
    check(not wd.read_dom("return !!document.querySelector('.driver-popover');"),
          "Optional invitation must not auto-start the tour")
    # Use Help as before so its discoverable entry independently works.
    wd.click('[data-guide="help"]')
    steps = ["Open your config", "Find a theme", "Preview and apply", "Make it yours", "Save when ready"]
    for index, title in enumerate(steps, 1):
        wait_for(f"native guide step {index}/5", lambda: wd.read_dom(
            "return document.querySelector('.driver-popover-title')?.textContent.trim()===arguments[0] && "
            "document.querySelector('.driver-popover-progress-text')?.textContent.trim()===arguments[1];",
            title, f"{index} / 5"
        ))
        wd.click(".driver-popover-next-btn")
    wait_for("tour dismissal", lambda: wd.read_dom("return !document.querySelector('.driver-popover');"))
    wait_for("first-run invitation dismissed after explicit tour", lambda: wd.read_dom(
        "return document.querySelectorAll('.quickstart[aria-label=\"Optional quick start\"]').length === 0;"
    ))
    check(not wd.save_enabled(), "Optional onboarding changed the editor's save state")
    check(hashes([Path(path) for path in initial_hashes]) == initial_hashes,
          "Optional onboarding wrote configuration or preset data")
    print("PASS visible first-run invitation and labeled Help, optional five-step native guide with unchanged draft/files", flush=True)


def theme_smoke(wd: WebDriver, root: Path, base: Path, extra: Path, app: Path):
    source = app.parent / "themes" / THEME_FILENAME
    check(source.is_file(), "Production portable theme assets are missing")
    bundled = sorted((app.parent / "themes").glob("*.toml"))
    check(len(bundled) == 174, f"Expected pinned 174 real presets, got {len(bundled)}")
    tracked = [root, base, extra, *bundled]
    initial = hashes(tracked)

    wait_for("native catalog of 174 real themes", lambda: wd.read_dom(
        "return document.querySelectorAll('button.tile').length === 174;"
    ))
    check("Development demo" not in wd.text(), "Incorrect browser demo/mocked build")
    check(wd.read_dom("return document.querySelector('.filepath')?.title;") == str(root),
          "Editor did not load isolated fixture")
    check(not wd.save_enabled(), "Unchanged fixture must not enable Save")
    guide_smoke(wd, initial)

    tile = f'button.tile[title="{source}"]'
    wd.click(tile)
    wait_editor_state(wd, "Save immediately enabled and pending theme after selection",
                      "Theme not saved", save_disabled=False)
    check(hashes(tracked) == initial, "Theme preview unexpectedly changed disk")

    wd.click("[data-guide=save]")
    wait_for("explicit copy-and-save dialog", lambda: wd.read_dom(
        "return document.querySelector('dialog[open] h2')?.textContent.trim() === 'Copy & save theme';"
    ))
    check(hashes(tracked) == initial, "Opening copy dialog unexpectedly changed disk")
    wd.fill('dialog[open] input[aria-label="Custom theme name"]', THEME_NAME)
    wd.click('dialog[open] button.primary')
    custom = root.parent / "themes" / "custom" / f"{THEME_NAME}.toml"
    wait_editor_state(wd, "native file creation and saved UI state",
                      "Saved", save_disabled=True, file_created=custom, dialog_closed=True,
                      current_theme=custom, reload_ready=True)

    root_value = tomllib.loads(root.read_text(encoding="utf-8"))
    imports = root_value["general"]["import"]
    resolved = [(root.parent / item).resolve() for item in imports]
    check(base.resolve() in resolved and extra.resolve() in resolved and custom.resolve() in resolved,
          f"Import graph lost base, extra or custom theme: {imports}")
    check(resolved.index(base.resolve()) < resolved.index(extra.resolve()), "Existing import order changed")
    check("# CI-only isolated root comment" in root.read_text(encoding="utf-8"), "Root comment lost")
    check(digest(base) == initial[str(base)] and digest(extra) == initial[str(extra)],
          "Unrelated base/extra file changed")
    check(all(digest(path) == initial[str(path)] for path in bundled),
          "A bundled preset changed on disk")
    source_primary = tomllib.loads(source.read_text(encoding="utf-8"))["colors"]["primary"]
    copied_primary = tomllib.loads(custom.read_text(encoding="utf-8"))["colors"]["primary"]
    for key in ("foreground", "background"):
        check(copied_primary[key].lower() == source_primary[key].lower(),
              f"Copied preset {key} does not match actual bundled source")

    saved_hashes = hashes([root, base, extra, custom, *bundled])
    wd.click('button[title="Reload configuration"]')
    # Re-fetch current DOM state after reload and require the copied theme marked Current.
    wait_editor_state(wd, "reloaded real custom theme and clean Save state",
                      "Saved", save_disabled=True, current_theme=custom,
                      dialog_closed=True, reload_ready=True)
    check(hashes([root, base, extra, custom, *bundled]) == saved_hashes,
          "Reload changed native files")
    print("PASS GUI theme preview/copy/save/reload + real import and preset file hashes", flush=True)
    return custom, saved_hashes


def query_real_runtime(executable: Path, path: Path, env: dict[str, str], window_id="-1"):
    result = subprocess.run(
        [str(executable), "msg", "--socket", str(path), "get-config", "--window-id", str(window_id)],
        env=env, capture_output=True, timeout=8, text=True,
    )
    check(result.returncode == 0, f"Alacritty get-config failed: {result.stderr}")
    return json.loads(result.stdout)


def require_terminal_alive(terminal: subprocess.Popen, phase: str, artifacts: Path) -> None:
    exit_code = terminal.poll()
    if exit_code is None:
        return
    # This file belongs exclusively to the isolated synthetic smoke process.
    # Bounded tail prevents a verbose terminal from flooding the CI failure log.
    try:
        with (artifacts / "alacritty.log").open("rb") as log:
            size = log.seek(0, os.SEEK_END)
            log.seek(max(0, size - 8192))
            tail = log.read(8192).decode("utf-8", errors="replace")
    except OSError as exc:
        tail = f"<unable to read synthetic terminal log: {exc}>"
    raise AssertionError(
        f"Actual Alacritty exited before {phase} (exit code {exit_code}). "
        f"Last 8192 bytes of synthetic terminal log:\n{tail or '<empty>'}"
    )


def runtime_smoke(wd, executable, socket_path, env, root, files, terminal, artifacts):
    def ready():
        require_terminal_alive(terminal, "creating IPC socket", artifacts)
        try:
            return stat.S_ISSOCK(socket_path.stat().st_mode)
        except FileNotFoundError:
            return False

    wait_for("actual Alacritty IPC socket", ready, timeout=25)
    # This is an independent, read-only CLI request to the same explicitly selected
    # server. The marker is an override on the isolated process only.
    def read_ready():
        require_terminal_alive(terminal, "responding to IPC", artifacts)
        try:
            return query_real_runtime(executable, socket_path, env)
        except (AssertionError, ValueError, subprocess.TimeoutExpired):
            return None
    actual = wait_for("actual runtime IPC reply", read_ready, timeout=20)
    check(actual["font"]["size"] == 15.5, f"Unexpected actual runtime font: {actual.get('font')}")
    check("bindings" not in actual.get("keyboard", {}) and "bindings" not in actual.get("mouse", {}),
          "Unexpected 0.17 IPC result: expected upstream unreported key/mouse bindings")
    (artifacts / "runtime-cli.json").write_text(json.dumps(actual, indent=2), encoding="utf-8")

    wd.click('button.nav[aria-label="Configuration"]')
    wait_for("Configuration heading", lambda: "Configuration files" in wd.text())
    wd.fill('input[aria-label="Alacritty executable path"]', str(executable))
    wd.click("//button[normalize-space(.)='Detect']", "xpath")
    wd.click("//summary[normalize-space(.)='Runtime config comparison']", "xpath")
    wd.fill("#ipc-socket", str(socket_path))
    wd.fill("#ipc-window", "-1")
    button = "//button[normalize-space(.)='Read runtime config']"
    wait_for("real 0.17 IPC capability", lambda: wd.read_dom(
        "return [...document.querySelectorAll('button')].some(b=>"
        "b.textContent.trim()==='Read runtime config' && !b.disabled);"
    ))
    wd.click(button, "xpath")
    wait_for("actual runtime comparison with explicit target and missing sections", lambda:
        str(socket_path) in wd.text() and "Not reported:" in wd.text()
        and "keyboard.bindings" in wd.text() and "mouse.bindings" in wd.text()
    )
    check("0.17.0" in wd.text(), "Wrong Alacritty native version")
    check(" · -1 · " in wd.text(), "Runtime global target was not shown")
    # The reported section must visibly compare user draft 13pt vs actual 15.5pt.
    font_summary = "//details/summary[starts-with(normalize-space(.), 'font · ')]"
    wd.click(font_summary, "xpath")
    contents = wd.read_dom(
        "const field = [...document.querySelectorAll('code')].find(x=>x.textContent==='font.size');"
        "const row = field?.closest('.row');"
        "return row && {values: [...row.querySelectorAll('code')].map(x=>x.textContent.trim()),"
        " difference: row.querySelector('small')?.textContent.trim(),"
        " expanded: !!row.closest('details')?.open, rendered: row.innerText};"
    )
    check(contents is not None and contents["expanded"] and contents["difference"] == "Different"
          and contents["values"] == ["font.size", "13", "15.5"]
          and "13" in contents["rendered"] and "15.5" in contents["rendered"],
          f"Real runtime font difference not displayed: {contents!r}")
    check(not wd.save_enabled(), "Read-only IPC dirtied the configuration draft")
    check(hashes([Path(path) for path in files]) == files, "Read-only comparison changed disk")
    after = query_real_runtime(executable, socket_path, env)
    check(after == actual, "Read-only comparison changed the running process config")
    print("PASS actual Alacritty 0.17 global socket, missing bindings, runtime diff, and unchanged hashes", flush=True)


def run(args):
    app = args.app.resolve(strict=True)
    executable = args.alacritty.resolve(strict=True)
    artifacts = args.artifacts.resolve()
    artifacts.mkdir(parents=True, exist_ok=True)
    # A local rerun may reuse its output directory. Never leave an earlier
    # run's success marker if this run fails before completing cleanup.
    (artifacts / "result.json").unlink(missing_ok=True)
    driver_binary = shutil.which("tauri-driver")
    native_driver = shutil.which("WebKitWebDriver")
    check(driver_binary and native_driver, "Install pinned tauri-driver and WebKitWebDriver")
    check(os.environ.get("DISPLAY"), "Run via xvfb-run, not a browser development mock")
    check(subprocess.check_output([str(executable), "--version"], text=True, timeout=10)
          .split()[1] == "0.17.0", "This native smoke requires real Alacritty 0.17.0")
    # Short temporary path keeps Unix socket addresses within AF_UNIX limits.
    with tempfile.TemporaryDirectory(prefix="alacritty-ui-smoke-", dir="/tmp") as temp:
        directory = Path(temp)
        env, root, base, extra = prepare_fixture(directory)
        port, native_port = free_port(), free_port()
        while native_port == port:
            native_port = free_port()
        wd = WebDriver(port)
        driver = terminal = portal = None
        with (artifacts / "tauri-driver.log").open("wb") as driver_log, (artifacts / "alacritty.log").open("wb") as terminal_log:
            try:
                if args.require_system_appearance:
                    # Isolate dconf/portal activation in a new bus created with
                    # the synthetic HOME/XDG environment. Never write the
                    # invoking user's desktop settings, even locally.
                    from v13_smoke import PrivatePortal
                    portal = PrivatePortal(env)
                    portal.start()
                driver = subprocess.Popen(
                    [driver_binary, "--port", str(port), "--native-port", str(native_port),
                     "--native-driver", native_driver],
                    env=env, cwd=directory, stdout=driver_log, stderr=subprocess.STDOUT,
                    start_new_session=True,
                )
                wait_for("Tauri driver readiness", wd.ready, timeout=25)
                wd.start(app)
                custom, saved_hashes = theme_smoke(wd, root, base, extra, app)
                socket_path = directory / "alacritty.sock"
                terminal = subprocess.Popen(
                    [str(executable), "--config-file", str(root), "--socket", str(socket_path),
                     "-o", "font.size=15.5", "--hold", "-e", "/bin/sleep", "120"],
                    env=env, cwd=directory, stdout=terminal_log, stderr=subprocess.STDOUT,
                    start_new_session=True,
                )
                runtime_smoke(wd, executable, socket_path, env, root, saved_hashes, terminal, artifacts)
                scope = ["visible first-run invitation and labeled Help",
                         "optional five-step guide", "native theme preview/copy/save/reload",
                         "real read-only global IPC"]
                if not args.baseline_only:
                    from v13_smoke import run_v13
                    scope += run_v13(wd, directory, root, saved_hashes, app, portal,
                                     executable, socket_path, env, terminal, artifacts, args.auto_reload_policy)
                result_record = {
                    "result": "pass", "fixture": "synthetic", "preset": THEME_FILENAME,
                    "custom": custom.name, "alacritty": "0.17.0",
                    "scope": scope,
                    "systemAppearanceTransitions": "tested on real private portal" if portal else "not run",
                    "autoReloadPolicy": args.auto_reload_policy if portal else "not run",
                }
            except BaseException:
                (artifacts / "failure.txt").write_text(traceback.format_exc(), encoding="utf-8")
                wd.diagnostics(artifacts)
                raise
            finally:
                # Continue all confined cleanup even if another cleanup step
                # fails. Keep the original GUI failure and cleanup diagnostic
                # separate, and never publish a success artifact before cleanup.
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
                        raise RuntimeError("Native smoke cleanup failed: " + "; ".join(cleanup_errors))
    # Only now has the private tempfile and all owned process/mount cleanup
    # succeeded. A late cleanup exception must not leave a pass result.json.
    (artifacts / "result.json").write_text(json.dumps(result_record, indent=2), encoding="utf-8")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--app", required=True, type=Path, help="Actual production Tauri binary, with adjacent themes")
    p.add_argument("--alacritty", required=True, type=Path, help="Actual Alacritty 0.17.0 executable")
    p.add_argument("--artifacts", required=True, type=Path)
    p.add_argument("--baseline-only", action="store_true", help="Run only the original v1.2 GUI and IPC smoke")
    p.add_argument("--require-system-appearance", action="store_true",
                   help="Require real XDG desktop portal using an isolated fixture bus; fail if unavailable")
    p.add_argument("--auto-reload-policy", choices=["metadata-notification"],
                   help="Explicit approved root metadata-only reload opt-in; required for real appearance test")
    args = p.parse_args()
    if args.baseline_only and args.require_system_appearance:
        p.error("--baseline-only and --require-system-appearance are mutually exclusive")
    if args.require_system_appearance and not args.auto_reload_policy:
        p.error("--require-system-appearance requires an explicit --auto-reload-policy")
    if args.auto_reload_policy and not args.require_system_appearance:
        p.error("--auto-reload-policy requires --require-system-appearance")
    run(args)
