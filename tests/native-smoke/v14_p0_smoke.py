#!/usr/bin/env python3
"""v1.4 P0 production Tauri / Alacritty X11 targeted smoke.

Only run on a new, private Xvfb display (never the user's desktop). Interactions
with the editor are actual W3C WebDriver inputs; JS is read-only observation.
Native preview proof uses exact process and scratch ownership plus a mapped
X11 client window and actual background pixels, not get-config or model HTML.
"""
from __future__ import annotations

import argparse
from collections import Counter
from contextlib import contextmanager
import ctypes
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import secrets
import shlex
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
import traceback

from linux_smoke import WebDriver, check, digest, free_port, prepare_fixture, stop_process, wait_for
from v13_smoke import click, enabled, file_state, nav, present, testid, visible, wait_clean

SAVED_RGB = "#284059"
DRAFT_RGB = "#a95f25"
NEW_RGB = "#874b7b"
CLIPBOARD_TEXT = "NPL isolated clipboard sentinel"
FONT_FAMILY = "DejaVu Sans Mono"
FOCUS_TIMEOUT = 8


def run_command(*args, env=None, timeout=10, text=True):
    result = subprocess.run([str(arg) for arg in args], env=env,
                            capture_output=True, timeout=timeout, text=text)
    check(result.returncode == 0,
          f"Fixture command {Path(str(args[0])).name} failed: {result.stderr!r}")
    return result.stdout


def process_stat(pid: int):
    """Return state, parent PID, start ticks. Never parse proc comm on spaces."""
    try:
        raw = Path(f"/proc/{pid}/stat").read_text()
        tail = raw[raw.rfind(")") + 2:].split()
        return tail[0], int(tail[1]), int(tail[19])
    except (OSError, ValueError, IndexError):
        return None


def proc_argv(pid: int):
    return [os.fsdecode(arg) for arg in Path(f"/proc/{pid}/cmdline").read_bytes().split(b"\0") if arg]


def processes():
    return [int(p.name) for p in Path("/proc").iterdir() if p.name.isdigit()]


def is_descendant(pid: int, ancestor: int):
    seen = set()
    while pid > 0 and pid not in seen:
        if pid == ancestor:
            return True
        seen.add(pid)
        info = process_stat(pid)
        if not info:
            return False
        pid = info[1]
    return False


@dataclass(frozen=True)
class OwnedProcess:
    pid: int
    start_ticks: int
    executable: Path

    @classmethod
    def capture(cls, pid, executable, ancestor):
        """Require actual process ancestry and exact executable before tracking."""
        check(type(pid) is int and pid > 1, f"Invalid fixture PID: {pid!r}")
        check(is_descendant(pid, ancestor), "Reported process is not descended from fixture owner")
        expected = Path(executable).resolve(strict=True)
        actual = Path(f"/proc/{pid}/exe").resolve(strict=True)
        check(actual == expected, f"Fixture PID executable mismatch ({actual.name} != {expected.name})")
        info = process_stat(pid)
        check(info and info[0] != "Z", "Fixture process vanished before identity check")
        return cls(pid, info[2], expected)

    def alive(self):
        info = process_stat(self.pid)
        if not info or info[0] == "Z" or info[2] != self.start_ticks:
            return False
        try:
            return Path(f"/proc/{self.pid}/exe").resolve(strict=True) == self.executable
        except OSError:
            return False

    def stop_owned(self):
        """PIDFD confines even failure cleanup to the previously verified process."""
        if not self.alive():
            return
        try:
            fd = os.pidfd_open(self.pid)
        except ProcessLookupError:
            return
        try:
            if self.alive():
                signal.pidfd_send_signal(fd, signal.SIGTERM)
                try:
                    wait_for(f"owned fixture {self.pid} exits", lambda: not self.alive(), timeout=5)
                except TimeoutError:
                    if self.alive():
                        signal.pidfd_send_signal(fd, signal.SIGKILL)
                    wait_for(f"owned fixture {self.pid} killed", lambda: not self.alive(), timeout=5)
        finally:
            os.close(fd)


def require_private_xvfb():
    display = os.environ.get("DISPLAY", "")
    authorization = os.environ.get("XAUTHORITY", "")
    check(re.fullmatch(r":\d+(?:\.\d+)?", display) is not None,
          "Run on a fresh xvfb-run display, not the user's desktop")
    check(authorization and Path(authorization).is_file(), "Private XAUTHORITY is required")
    xa = Path(authorization).stat()
    check(xa.st_uid == os.getuid() and stat.S_IMODE(xa.st_mode) & 0o077 == 0,
          "X authority must be owned/private")
    server_display = display.split(".")[0]
    matches = []
    for pid in processes():
        try:
            exe = Path(f"/proc/{pid}/exe").resolve(strict=True)
            if exe.name != "Xvfb":
                continue
            argv = proc_argv(pid)
            if server_display in argv and "-auth" in argv:
                path = Path(argv[argv.index("-auth") + 1]).resolve(strict=True)
                if path == Path(authorization).resolve(strict=True):
                    matches.append(pid)
        except (OSError, ValueError, IndexError):
            continue
    check(len(matches) == 1, "Cannot establish a dedicated matching Xvfb/auth server")
    for tool in ("xdotool", "xwininfo", "xprop", "xclip", "fc-match", "xdg-mime", "tauri-driver", "WebKitWebDriver"):
        check(shutil.which(tool), f"Install required fixture tool: {tool}")


def setup_p0_fixture(directory):
    env, root, base, extra = prepare_fixture(directory)
    tmp = directory / "tmp"
    tmp.mkdir(mode=0o700)
    env["TMPDIR"] = str(tmp)
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("WAYLAND_SOCKET", None)
    env["XDG_CURRENT_DESKTOP"] = "X-Generic"
    # Harmless sentinels in disposable fixture only: if a regression executes
    # a stripped user shell/binding/hint or the desktop URL opener, it merely
    # creates its own marker. No actual URL fetching or arbitrary command.
    bad_marker = directory / "unexpected-user-program"
    url_marker = directory / "unexpected-url-opener"
    shell = directory / "fixture-shell"
    opener = directory / "fixture-url-opener"
    for path, marker in ((shell, bad_marker), (opener, url_marker)):
        path.write_text("#!/bin/sh\nprintf 'unexpected\\n' > " + shlex.quote(str(marker)) + "\n",
                        encoding="utf-8")
        path.chmod(0o700)
    env["SHELL"] = str(shell)
    fixture_bin = directory / "fixture-bin"
    fixture_bin.mkdir(mode=0o700)
    path_opener = fixture_bin / "xdg-open"
    shutil.copyfile(opener, path_opener)
    path_opener.chmod(0o700)
    env["PATH"] = str(fixture_bin) + os.pathsep + env["PATH"]
    env["NPL_FIXTURE_SECRET"] = "parent-env-sentinel"
    applications = Path(env["XDG_DATA_HOME"]) / "applications"
    applications.mkdir(mode=0o700)
    desktop_name = "npl-fixture-url-opener.desktop"
    # xdg-utils' generic parser treats quoted Exec first words literally;
    # the test directory uses a short safe /tmp path with no whitespace.
    check(re.fullmatch(r"/[A-Za-z0-9_./-]+", str(opener)) is not None,
          "Fixture opener path cannot be safely represented in desktop entry")
    (applications / desktop_name).write_text(
        "[Desktop Entry]\nType=Application\nName=Isolated NPL fixture sentinel\n"
        f'Exec={opener} %u\nNoDisplay=true\nMimeType=x-scheme-handler/http;x-scheme-handler/https;\n',
        encoding="utf-8")
    (Path(env["XDG_CONFIG_HOME"]) / "mimeapps.list").write_text(
        "[Default Applications]\n"
        f"x-scheme-handler/http={desktop_name}\nx-scheme-handler/https={desktop_name}\n",
        encoding="utf-8")
    # No shell, hint or keybinding from this input graph may enter the visual
    # scratch config. The user fixture is nevertheless legal native TOML.
    base.write_text(
        '# v1.4 synthetic base\n[font]\nsize=13.0\nbuiltin_box_drawing=true\n'
        f'[font.normal]\nfamily="{FONT_FAMILY}"\nstyle="Book"\n'
        '[window]\nopacity=1.0\n'
        '[colors.primary]\nforeground="#f6f5f4"\n'
        f'background="{SAVED_RGB}"\n', encoding="utf-8")
    extra.write_text(
        '# v1.4 synthetic untouched unknown/user-owned fields\n'
        '[env]\nNPL_FIXTURE_SECRET="not-for-preview"\n'
        '[terminal]\n'
        f'shell={{program={json.dumps(str(shell))},args=[]}}\n'
        '[[keyboard.bindings]]\nkey="F12"\n'
        f'command={{program={json.dumps(str(shell))},args=[]}}\n'
        '[[hints.enabled]]\nregex="https://example[.]invalid/.*"\n'
        f'command={{program={json.dumps(str(shell))},args=[]}}\n'
        'binding={key="O",mods="Control|Shift"}\n', encoding="utf-8")
    # Safe preflight is read-only desktop-handler lookup, not opening a URL.
    mime = run_command("xdg-mime", "query", "default", "x-scheme-handler/https", env=env).strip()
    check(mime == desktop_name, f"Can't prove isolated URL handler ({mime!r})")
    found = run_command("fc-match", "-f", "%{family}\n", FONT_FAMILY, env=env)
    check(FONT_FAMILY in found, "Fixture requires actual DejaVu Sans Mono, not generic fallback")
    return env, root, base, extra, tmp, bad_marker, url_marker


def tracked_state(paths):
    return {str(path): file_state(path) for path in paths}


def source_unchanged(paths, snapshot, wd, dirty, markers):
    check(tracked_state(paths) == snapshot, "Preview/report unexpectedly changed source file state")
    check(wd.save_enabled() is dirty, "Preview/report unexpectedly changed Save/dirty state")
    for marker in markers:
        check(not marker.exists(), f"Unexpected user program or opener executed ({marker.name})")


def select_value(wd, selector, value):
    wait_for(f"visible enabled select {selector}", lambda: enabled(wd, selector))
    wait_for(f"select option {value}", lambda: wd.read_dom(
        'const el=document.querySelector(arguments[0]);return !!el&&[...el.options].some(o=>o.value===arguments[1]&&!o.disabled);',
        selector, value))
    wd.click(f'{selector} > option[value="{value}"]')
    wait_for(f"selected {value}", lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.value===arguments[1];', selector, value))


def row_state(wd):
    return wd.read_dom("""
        const val=(row,id)=>row.querySelector('[data-testid="'+id+'"]')?.textContent.trim()??null;
        return [...document.querySelectorAll('[data-testid="npl-session"]')].map(row=>({
          id:row.dataset.sessionId,
          side:row.dataset.side,
          phaseCode:row.dataset.phase,
          phase:val(row,'npl-session-phase'),
          source:val(row,'npl-session-source'),
          title:val(row,'npl-session-title'),
          pid:val(row,'npl-session-pid'),
          stale:row.dataset.stale==="true"&&!!row.querySelector('[data-testid="npl-session-stale"]')
        }));
    """)


def row_selector(row):
    check(re.fullmatch(r"[A-Za-z0-9_-]+", row["id"] or "") is not None, "Unsafe session ID")
    return f'{testid("npl-session")}[data-session-id="{row["id"]}"]'


def row_pid(row):
    got = re.findall(r"\d+", row.get("pid") or "")
    check(len(got) == 1 and int(got[0]) > 1, f"Expected one actual reported PID, got {row!r}")
    return int(got[0])


def app_process(app, owner):
    def found():
        for pid in processes():
            try:
                if is_descendant(pid, owner) and Path(f"/proc/{pid}/exe").resolve(strict=True) == app:
                    return OwnedProcess.capture(pid, app, owner)
            except (OSError, AssertionError):
                continue
        return None
    return wait_for("production app process descended from WebDriver", found, timeout=25)


def exact_windows(process: OwnedProcess, env):
    """Only mapped windows whose WM PID and process identity are exact."""
    check(process.alive(), "Window process is not alive")
    result = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(process.pid)],
                            env=env, text=True, capture_output=True, timeout=6)
    windows = []
    for value in result.stdout.split():
        if not value.isdecimal():
            continue
        ident = int(value)
        p = run_command("xprop", "-id", ident, "_NET_WM_PID", env=env)
        if not re.search(r"=\s*" + str(process.pid) + r"\s*$", p):
            continue
        info = run_command("xwininfo", "-id", ident, "-stats", env=env)
        if "Map State: IsViewable" not in info:
            continue
        title = run_command("xdotool", "getwindowname", ident, env=env).strip()
        windows.append((ident, title))
    return list(dict.fromkeys(windows))


def bring_app(app_process, env):
    windows = exact_windows(app_process, env)
    check(len(windows) >= 1, "Production app window not mapped")
    # Xvfb deliberately has no window manager, so use raise + focus, not
    # _NET_ACTIVE_WINDOW which requires a real WM.
    ident = windows[0][0]
    run_command("xdotool", "windowraise", ident, "windowfocus", "--sync", ident, env=env)
    wait_for("production editor X11 focused", lambda:
             run_command("xdotool", "getwindowfocus", env=env).strip() == str(ident), timeout=FOCUS_TIMEOUT)


def find_native_window(process, title, env):
    def found():
        return next((ident for ident, actual in exact_windows(process, env) if actual == title), None)
    return wait_for(f"exact mapped preview title {title}", found, timeout=25)


class XImage(ctypes.Structure):
    # Xlib's public XImage prefix on Linux x86_64; masks interpret XGetPixel.
    _fields_ = [("width", ctypes.c_int), ("height", ctypes.c_int), ("xoffset", ctypes.c_int),
                ("format", ctypes.c_int), ("data", ctypes.c_void_p),
                ("byte_order", ctypes.c_int), ("bitmap_unit", ctypes.c_int),
                ("bitmap_bit_order", ctypes.c_int), ("bitmap_pad", ctypes.c_int),
                ("depth", ctypes.c_int), ("bytes_per_line", ctypes.c_int),
                ("bits_per_pixel", ctypes.c_int), ("red_mask", ctypes.c_ulong),
                ("green_mask", ctypes.c_ulong), ("blue_mask", ctypes.c_ulong)]


def component(pixel, mask):
    check(mask != 0, "XImage did not provide RGB masks")
    shift = (mask & -mask).bit_length() - 1
    peak = mask >> shift
    return round(((pixel & mask) >> shift) * 255 / peak)


def pixel_sample(ident, env):
    geometry = run_command("xdotool", "getwindowgeometry", "--shell", ident, env=env)
    dims = dict(line.split("=", 1) for line in geometry.splitlines() if "=" in line)
    width, height = int(dims["WIDTH"]), int(dims["HEIGHT"])
    check(width >= 50 and height >= 50 and width <= 1920 and height <= 1080,
          f"Unexpected preview pixel bounds {width}x{height}")
    x = ctypes.CDLL("libX11.so.6")
    x.XOpenDisplay.argtypes, x.XOpenDisplay.restype = [ctypes.c_char_p], ctypes.c_void_p
    x.XCloseDisplay.argtypes, x.XCloseDisplay.restype = [ctypes.c_void_p], ctypes.c_int
    x.XGetImage.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_int,
                           ctypes.c_uint, ctypes.c_uint, ctypes.c_ulong, ctypes.c_int]
    x.XGetImage.restype = ctypes.POINTER(XImage)
    x.XGetPixel.argtypes = [ctypes.POINTER(XImage), ctypes.c_int, ctypes.c_int]
    x.XGetPixel.restype = ctypes.c_ulong
    x.XDestroyImage.argtypes, x.XDestroyImage.restype = [ctypes.POINTER(XImage)], ctypes.c_int
    display = x.XOpenDisplay(env["DISPLAY"].encode())
    check(bool(display), "Cannot open private Xvfb for swatch measurement")
    image = None
    try:
        image = x.XGetImage(display, ident, 0, 0, width, height, ctypes.c_ulong(-1).value, 2)
        check(bool(image), "Actual mapped window pixel read failed")
        masks = [image.contents.red_mask, image.contents.green_mask, image.contents.blue_mask]
        counts = Counter()
        # Sample only the exact client interior, no desktop screenshot.
        for row in range(1, 31):
            for col in range(1, 41):
                py = height * row // 31
                px = width * col // 41
                raw = x.XGetPixel(image, px, py)
                rgb = tuple(component(raw, mask) for mask in masks)
                counts[rgb] += 1
        return counts, width, height
    finally:
        if image:
            x.XDestroyImage(image)
        x.XCloseDisplay(display)


def rgb_tuple(value):
    return tuple(bytes.fromhex(value.lstrip("#")))


def samples_matching(counts, expected, tolerance=3):
    expected = rgb_tuple(expected)
    return sum(count for rgb, count in counts.items()
               if all(abs(v - e) <= tolerance for v, e in zip(rgb, expected)))


def observe_pixels(owned, ident, expected, other, env):
    check(owned.alive(), "Preview exited before pixel measurement")
    run_command("xdotool", "windowraise", ident, "windowfocus", "--sync", ident, env=env)
    wait_for("preview focus for actual X11 sample", lambda:
             run_command("xdotool", "getwindowfocus", env=env).strip() == str(ident), timeout=FOCUS_TIMEOUT)
    latest = {}
    def measured():
        counts, width, height = pixel_sample(ident, env)
        latest.update({"width": width, "height": height, "samples": sum(counts.values()),
                       "expected": expected, "matching": samples_matching(counts, expected),
                       "other": other, "otherMatching": samples_matching(counts, other),
                       "common": [[("#%02x%02x%02x" % rgb), n] for rgb, n in counts.most_common(6)]})
        # Detect actual background and discriminate both distinct draft colors.
        return latest["matching"] >= 25 and latest["matching"] > latest["otherMatching"]
    try:
        wait_for(f"native rendered background swatch {expected}", measured, timeout=10)
    except TimeoutError as exc:
        raise AssertionError(f"{exc}; actual pixels {latest!r}") from exc
    return latest


def verify_private_preview_search(folder, temp, folder_before, pid):
    """Verify the only real-launch search component contains owned resources."""
    expected_path = os.fsencode(folder)
    check(folder.is_absolute() and folder.resolve(strict=True) == folder
          and folder.parent == temp.resolve(strict=True) and b":" not in expected_path,
          "Preview PATH directory must be a single canonical absolute component")
    required = {"preview.toml", "sample", "alive", "ready"}
    names = set()
    for entry in folder.iterdir():
        names.add(entry.name)
        check(len(names) <= 5 and entry.name in required | {f"Alacritty-{pid}.log"},
              "Unexpected scratch resource/search candidate")
        meta = entry.lstat()
        check(stat.S_ISREG(meta.st_mode) and meta.st_uid == os.getuid() and meta.st_nlink == 1,
              "Scratch resource not owned, regular and unaliased")
        check(bool(meta.st_mode & 0o111) == (entry.name == "sample"),
              "Unexpected executable in scratch PATH")
    check(required <= names, "Missing verified scratch resource")
    after = folder.lstat()
    check((after.st_dev, after.st_ino, after.st_uid, stat.S_IMODE(after.st_mode)) ==
          (folder_before.st_dev, folder_before.st_ino, folder_before.st_uid, 0o700),
          "Scratch PATH directory changed identity")
    return expected_path


def check_scratch(row, app, executable, temp, expected, evidence, owned):
    p = OwnedProcess.capture(row_pid(row), executable, app.pid)
    owned[p.pid] = p
    argv = proc_argv(p.pid)
    # The explicit scratch path and final command establish it is not ordinary
    # profile launch or the user's real configuration.
    check("--config-file" in argv, "Native preview didn't select explicit scratch configuration")
    path = Path(argv[argv.index("--config-file") + 1])
    resolved = path.resolve(strict=True)
    check(path.is_absolute() and resolved == path and path.is_relative_to(temp),
          "Native preview config is not exact private fixture path")
    check(path.name == "preview.toml" and path.parent.name.startswith("alacritty-preview-"),
          "Unexpected scratch config identity")
    folder = path.parent
    folder_before = folder.lstat()
    check(stat.S_ISDIR(folder_before.st_mode) and stat.S_IMODE(folder_before.st_mode) == 0o700
          and folder_before.st_uid == os.getuid(),
          "Scratch directory permissions/ownership")
    check(stat.S_IMODE(path.stat().st_mode) & 0o077 == 0 and not path.is_symlink(),
          "Scratch TOML must be private, non-symlink")
    raw = path.read_text()
    config = tomllib.loads(raw)
    general = config.get("general", {})
    check(not general.get("import") and not config.get("import") and "env" not in config,
          "Original imports/env leaked into scratch")
    check(general.get("ipc_socket") is False and general.get("live_config_reload") is False,
          "Preview must have no IPC/reload side effects")
    check(config.get("hints", {}).get("enabled") == [], "Explicit empty hints required")
    check(config.get("selection", {}).get("save_to_clipboard") is False, "Automatic copy must be off")
    check(config.get("terminal", {}).get("osc52", "").lower() == "disabled", "OSC52 must be disabled")
    check(config.get("colors", {}).get("primary", {}).get("background", "").lower() == expected.lower(),
          "Scratch visual value does not match reviewed source")
    check("NPL_FIXTURE_SECRET" not in raw and "fixture-shell" not in raw
          and "fixture-url-opener" not in raw and "command =" not in raw and "chars =" not in raw,
          "User shell/bindings/env/hints leaked into scratch")
    for key in ("--command", "-e"):
        if key in argv:
            pos = argv.index(key)
            break
    else:
        raise AssertionError("Fixed helper must override PTY shell independently of scratch TOML")
    helper = Path(argv[pos + 1])
    check(helper == folder / "sample" and helper.resolve(strict=True) == helper,
          "Final native command is not exact private helper")
    check(helper.is_file() and stat.S_IMODE(helper.stat().st_mode) & 0o077 == 0,
          "Extracted helper not private")
    check(os.access(helper, os.X_OK), "Extracted helper not executable")
    marker = folder / "ready"
    marker_text = wait_for("actual owned sample helper handshake", lambda:
                           marker.read_text().strip() if marker.is_file() else None, timeout=20)
    match = re.fullmatch(r"NPL1 ([a-f0-9]{32}) (\d+) (\d+)", marker_text)
    check(match is not None, f"Unexpected helper handshake {marker_text!r}")
    nonce, helper_pid, parent_pid = match.group(1), int(match.group(2)), int(match.group(3))
    check(parent_pid == p.pid, "Helper handshake parent does not match exact Alacritty PID")
    check(nonce in argv[pos + 2:], "Handshake nonce not bound to actual launch arguments")
    check(argv[pos + 2:] == ["--preview-v1", nonce, "colors", "1F600"],
          "Actual fixed sample arguments did not match reviewed valid astral input")
    child = OwnedProcess.capture(helper_pid, helper, p.pid)
    owned[child.pid] = child
    check(nonce in proc_argv(child.pid), "Actual child command not bound to helper nonce")
    check(config["terminal"]["shell"]["program"] == str(helper) and
          config["terminal"]["shell"]["args"] == argv[pos + 2:], "Scratch terminal helper mismatch")
    check(stat.S_IMODE(marker.stat().st_mode) & 0o077 == 0, "Handshake marker is not private")
    # Read only environment keys from the verified fixture process. Never
    # publish raw env values in CI artifacts.
    expected_path = verify_private_preview_search(folder, temp, folder_before, p.pid)
    forbidden = {b"ALACRITTY_SOCKET", b"WAYLAND_SOCKET", b"NPL_FIXTURE_SECRET", b"LD_PRELOAD",
                 b"LD_LIBRARY_PATH", b"DYLD_INSERT_LIBRARIES", b"DYLD_LIBRARY_PATH", b"SHELL"}
    for process in (p, child):
        check(process.alive(), "Preview environment owner exited")
        environ = Path(f"/proc/{process.pid}/environ").read_bytes().split(b"\0")
        env_items = dict(entry.split(b"=", 1) for entry in environ if b"=" in entry)
        check(env_items.get(b"PATH") == expected_path, "Preview could resolve injected PATH commands")
        check(not set(env_items) & forbidden, "Unexpected inherited user runtime environment in preview")
        check(all(env_items.get(os.fsencode(key)) == expected_path for key in ("TMPDIR", "TMP", "TEMP")),
              "Preview temporary files could escape scratch")
        if process == p:
            check(not set(env_items) & {b"ALACRITTY_WINDOW_ID", b"WINDOWID"}, "Inherited terminal window ID")
        else:
            native_id = env_items.get(b"ALACRITTY_WINDOW_ID", b"")
            check(re.fullmatch(rb"[1-9][0-9]*", native_id) is not None
                  and native_id == env_items.get(b"WINDOWID"),
                  "PTY helper window IDs are not native-generated matching IDs")
    # Independent command-line safety overrides remain even if scratch parsing
    # should fail. Their exact application to malformed production launch is a
    # separate negative-path test, not inferred here.
    prefix = argv[:pos]
    check("--option" in prefix, "Missing independent CLI policy")
    # The production CLI has exact per-field options following --option;
    # compare the independently parsed safety leaves against the scratch.
    opts = prefix[prefix.index("--option") + 1:]
    expected_options = {
        ("hints", "enabled"): [],
        ("general", "ipc_socket"): False,
        ("general", "live_config_reload"): False,
        ("selection", "save_to_clipboard"): False,
        ("terminal", "osc52"): "Disabled",
        ("keyboard", "bindings"): config["keyboard"]["bindings"],
        ("mouse", "bindings"): config["mouse"]["bindings"],
    }
    parsed_options = {}
    for option in opts:
        decoded = tomllib.loads(option)
        for section, leaves in decoded.items():
            for field, setting in leaves.items():
                parsed_options[(section, field)] = setting
    check(all(parsed_options.get(key) == expected for key, expected in expected_options.items()),
          "Independent CLI safety overrides do not match safe scratch policy")
    for group in ("keyboard", "mouse"):
        check(config[group]["bindings"] and all(row.get("action") == "None" for row in config[group]["bindings"]),
              "Unexpected action-bearing preview binding")
    evidence.update({"pid": p.pid, "pidStartTicks": p.start_ticks, "helperPid": child.pid,
                     "helperStartTicks": child.start_ticks, "helperSha256": digest(helper),
                     "scratchConfigSha256": digest(path), "scratchBackground": expected,
                     "helperHandshake": True, "independentCliSafetyOptionsPresent": True})
    return p, child, folder


def preview_row_ready(wd, prior_ids, count):
    fresh = [row for row in row_state(wd) if row["id"] not in prior_ids]
    if len(fresh) != count:
        return None
    # Backend labels actual helper/owned readiness explicitly, not generic
    # launch success. UI may mark actual window unknown, independent proof follows.
    for row in fresh:
        if not row.get("title") or not row.get("pid"):
            return None
        phase = (row.get("phase") or "").lower()
        if not re.search(r"helper ready|window verified", phase) or "failed" in phase or "closed" in phase:
            return None
    return fresh


def finish_plan(wd, prior_ids, count=1):
    click(wd, testid("npl-confirm"))
    return wait_for(f"{count} new owned preview rows", lambda: preview_row_ready(wd, prior_ids, count), timeout=35)


def seed_clipboard(env):
    process = subprocess.Popen(["xclip", "-selection", "clipboard", "-in", "-quiet"],
                               env=env, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, start_new_session=True)
    process.stdin.write(CLIPBOARD_TEXT.encode())
    process.stdin.close()
    wait_for("isolated clipboard selection", lambda:
             run_command("xclip", "-selection", "clipboard", "-out", env=env) == CLIPBOARD_TEXT, timeout=5)
    return process


def check_native_gestures(wd, app, process, ident, folder, env, markers, evidence):
    clip = seed_clipboard(env)
    try:
        run_command("xdotool", "windowraise", ident, "windowfocus", "--sync", ident, env=env)
        wait_for("own terminal active", lambda:
                 run_command("xdotool", "getwindowfocus", env=env).strip() == str(ident), timeout=FOCUS_TIMEOUT)
        # Physically type/click only within the owned fixed sample PTY.
        # F12 and Ctrl+Shift+O would activate user-supplied commands/hint.
        # Ctrl+Shift+N exercises stock create-window/new-instance path.
        # Regular clipboard should stay unchanged during selection-copy/paste.
        geo = run_command("xdotool", "getwindowgeometry", "--shell", ident, env=env)
        dims = dict(line.split("=", 1) for line in geo.splitlines() if "=" in line)
        w = int(dims["WIDTH"])
        run_command("xdotool", "mousemove", "--window", ident, 15, 14,
                    "mousedown", 1, "mousemove", "--window", ident, min(w-10, 180), 14,
                    "mouseup", 1, env=env)
        for chord in ("F12", "ctrl+shift+o", "j", "ctrl+shift+c", "ctrl+shift+v", "ctrl+shift+n"):
            run_command("xdotool", "key", "--clearmodifiers", chord, env=env)
            time.sleep(0.15)
        check(process.alive(), "Safety gesture unexpectedly terminated preview")
        check(len(exact_windows(process, env)) == 1, "Safety gesture created unexpected window")
        check(run_command("xclip", "-selection", "clipboard", "-out", env=env) == CLIPBOARD_TEXT,
              "Owned native preview modified regular clipboard")
        check(all(not marker.exists() for marker in markers), "User command/hint or URL launcher invoked")
        evidence["nativeGestures"] = "F12; Ctrl+Shift+O + j; selection drag and Ctrl+Shift+C/V; Ctrl+Shift+N; regular clipboard sentinel unchanged"
        evidence["primarySelection"] = "not asserted (documented platform selection mechanism)"
    finally:
        stop_process(clip)
        bring_app(app, env)


def edit_background(wd, color):
    nav(wd, "Colors")
    selector = 'input[aria-label="Background HEX"]'
    wait_for("actual background input enabled", lambda: enabled(wd, selector))
    wd.fill(selector, color)
    wait_for("actual new draft background and Save", lambda: wd.read_dom(
        'const e=document.querySelector(arguments[0]);return e?.value.toLowerCase()===arguments[1]&&e.getAttribute("aria-invalid")==="false"&&!document.querySelector("[data-guide=save]")?.disabled;',
        selector, color.lower()))


def close_session(wd, row, pair, env):
    selector = row_selector(row)
    click(wd, selector + " " + testid("npl-session-close"))
    process, child, folder = pair
    wait_for("actual Alacritty preview exits", lambda: not process.alive(), timeout=12)
    wait_for("actual fixed PTY helper exits", lambda: not child.alive(), timeout=12)
    wait_for("owned scratch cleanup after actual close", lambda: not folder.exists(), timeout=10)
    wait_for("closed session UI state", lambda:
             not any(item["id"] == row["id"] and "closed" not in (item.get("phase") or "").lower()
                     for item in row_state(wd)), timeout=10)



@contextmanager
def malformed_native_control(pair, directory, executable, env, artifacts, evidence):
    """Direct native fallback control, intentionally not an app launch.

    Reuse the verified exact fixed helper bytes and the generated CLI safety
    policy under new scratch/nonce, but supply deliberately malformed TOML.
    This independently proves the released Alacritty can still launch a
    bounded helper despite config rejection, not that the product itself
    accepted or rejected a malformed generated file.
    """
    source_process, _, old_folder = pair
    argv = proc_argv(source_process.pid)
    old_helper = old_folder / "sample"
    old_config = old_folder / "preview.toml"
    before = argv.index("--command")
    check(argv[before+1] == str(old_helper) and argv[before+2] == "--preview-v1",
          "Native control helper template not the verified fixed executable")
    old_nonce = argv[before+3]
    nonce = secrets.token_hex(16)
    folder = directory / f"alacritty-preview-negative-{nonce[:12]}"
    folder.mkdir(mode=0o700)
    helper = folder / "sample"
    shutil.copyfile(old_helper, helper)
    helper.chmod(0o700)
    check(digest(helper) == digest(old_helper), "Native control helper bytes differ")
    config = folder / "preview.toml"
    config.write_text("[broken fixture syntax\nthis deliberately does not parse\n", encoding="utf-8")
    config.chmod(0o600)
    try:
        tomllib.loads(config.read_text())
    except tomllib.TOMLDecodeError:
        pass
    else:
        raise AssertionError("Malformed native control accidentally parses")
    control_title = "NPL unrelated malformed native control"
    swaps = {
        str(old_folder): str(folder), str(old_helper): str(helper),
        str(old_config): str(config), old_nonce: nonce,
        argv[argv.index("--title")+1]: control_title,
    }
    control_argv = [str(executable), *(swaps.get(arg, arg) for arg in argv[1:])]
    check(control_argv[control_argv.index("--command")+1] == str(helper),
          "Malformed control could launch a different executable")
    heartbeat = folder / "alive"
    heartbeat.write_text(f"{nonce} 0\n")
    heartbeat.chmod(0o600)
    done = threading.Event()
    def keep_alive():
        counter = 1
        while not done.wait(0.8):
            stage = folder / "alive.next"
            stage.write_text(f"{nonce} {counter}\n")
            stage.chmod(0o600)
            stage.replace(heartbeat)
            counter += 1
    thread = threading.Thread(target=keep_alive, daemon=True)
    # Deliberately retain only the fixture's GUI/locale/path context.
    control_env = {key: value for key, value in env.items() if key in {
        "HOME", "DISPLAY", "XAUTHORITY", "XDG_CONFIG_HOME", "XDG_DATA_HOME",
        "XDG_DATA_DIRS", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR", "LANG", "LC_ALL",
        "LOGNAME", "USER", "LIBGL_ALWAYS_SOFTWARE"
    }}
    control_env["PATH"] = "/nonexistent/alacritty-preview"
    for name in ("TMPDIR", "TMP", "TEMP"):
        control_env[name] = str(folder)
    process = control = child = None
    log_path = artifacts / "direct-malformed-native-control.log"
    try:
        thread.start()
        with log_path.open("wb") as log:
            process = subprocess.Popen(control_argv, cwd=folder, env=control_env,
                                       stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            control = OwnedProcess.capture(process.pid, executable, os.getpid())
            marker = folder / "ready"
            def ready():
                check(control.alive(), "Direct malformed native control exited early")
                return marker.read_text().strip() if marker.is_file() else None
            text = wait_for("actual native fallback still started fixed helper", ready, timeout=15)
            handshake = re.fullmatch(r"NPL1 ([a-f0-9]{32}) (\d+) (\d+)", text)
            check(handshake and handshake.group(1) == nonce and int(handshake.group(3)) == control.pid,
                  "Malformed control fixed helper handshake mismatch")
            child = OwnedProcess.capture(int(handshake.group(2)), helper, control.pid)
            window_id = find_native_window(control, control_title, env)
            wait_for("native config-load error despite actual helper startup", lambda:
                     re.search(r"Unable to load config|error parsing|parse error|invalid table header",
                               log_path.read_text(errors="replace"), re.I) is not None, timeout=8)
            item = {"actualConfigRejected": True, "fixedHelperStillStarted": True,
                    "nativePid": control.pid, "helperPid": child.pid, "mappedX11WindowId": window_id,
                    "scope": "direct Alacritty malformed input, not a product launch"}
            evidence["malformedNativeControl"] = item
            yield control, child, window_id
            check(control.alive() and child.alive() and any(i == window_id for i, _ in exact_windows(control, env)),
                  "App preview close affected the explicitly unrelated native control")
            item["unrelatedControlSurvivedProductPreviewClose"] = True
    finally:
        done.set()
        if thread.ident is not None:
            thread.join(timeout=3)
        if process is not None:
            stop_process(process)
        if child and child.alive():
            # Wait for own parent-death/heartbeat before exact PIDFD cleanup.
            try:
                wait_for("direct malformed native helper exits", lambda: not child.alive(), timeout=8)
            except TimeoutError:
                child.stop_owned()
                raise
        shutil.rmtree(folder)

def check_capacity(wd, temp, expected_rows):
    # Physically choose a third single-source launch and observe the exact
    # visible 2/2 cap and disabled preparation; never submit a third launch.
    existing = {p.name for p in temp.glob("alacritty-preview-*")}
    select_value(wd, testid("npl-source"), "saved")
    wait_for("actual UI reports two owned sessions", lambda: wd.read_dom(
        'return document.querySelector("[data-testid=npl-active-count]")?.textContent.trim()==="2/2";'))
    check(visible(wd, testid("npl-prepare")) and not enabled(wd, testid("npl-prepare")),
          "Third native preview preparation not disabled at 2/2")
    check({p.name for p in temp.glob("alacritty-preview-*")} == existing, "Capacity check created scratch")
    rows = row_state(wd)
    check({row["id"] for row in rows} >= {row["id"] for row in expected_rows}, "Capacity check removed valid sessions")

def test_npl(wd, app_process, executable, env, root, paths, temp, markers, owned, artifacts, evidence):
    snapshot = tracked_state(paths)
    # Actual app initialized clean and source is the isolated fixture, not demo.
    wait_clean(wd, root)
    check("Development demo" not in wd.text(), "Incorrect browser mock")
    nav(wd, "Configuration")
    wd.fill('input[aria-label="Alacritty executable path"]', str(executable))
    click(wd, 'button[title="Detect"]') if present(wd, 'button[title="Detect"]') else click_text_detect(wd)
    wait_for("real installed 0.17 binary detection", lambda: "0.17.0" in wd.text())
    source_unchanged(paths, snapshot, wd, False, markers)

    edit_background(wd, DRAFT_RGB)
    source_unchanged(paths, snapshot, wd, True, markers)
    # Explicit plan/review cancellation may not create a process or persist.
    click(wd, testid("npl-open"))
    select_value(wd, testid("npl-source"), "saved")
    # Invalid control scalar must visibly fail before preparing any process.
    scalar_selector = testid("npl-scalar")
    wd.fill(scalar_selector, "U+001B")
    wait_for("control scalar rejected", lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.getAttribute("aria-invalid")==="true";', scalar_selector))
    check(not enabled(wd, testid("npl-prepare")) and not list(temp.glob("alacritty-preview-*")),
          "Control scalar can prepare a native launch")
    wd.fill(scalar_selector, "U+1F600")
    wait_for("valid astral scalar accepted", lambda: enabled(wd, testid("npl-prepare")))
    click(wd, testid("npl-prepare"))
    wait_for("explicit review with valid astral scalar", lambda: visible(wd, testid("npl-confirm")))
    check(not list(temp.glob("alacritty-preview-*")), "Plan preparation started a native preview")
    click(wd, testid("npl-cancel-plan"))
    wait_for("cancelled review disappears", lambda: not visible(wd, testid("npl-confirm")))
    check(not list(temp.glob("alacritty-preview-*")), "Cancelled plan leaked scratch")
    source_unchanged(paths, snapshot, wd, True, markers)

    # One explicit A/B review starts two distinct real native windows.
    # npl dialog remains open after cancelling only the review.
    if not visible(wd, testid("npl-source")):
        click(wd, testid("npl-open"))
    select_value(wd, testid("npl-source"), "ab")
    click(wd, testid("npl-prepare"))
    wait_for("A/B explicit review", lambda: visible(wd, testid("npl-confirm")))
    check(not list(temp.glob("alacritty-preview-*")), "A/B prepare created a native session")
    rows = finish_plan(wd, set(), count=2)
    check({r["side"] for r in rows} == {"a", "b"} and
          len({r["id"] for r in rows}) == 2 and len({row_pid(r) for r in rows}) == 2,
          "A/B UI reused native instance")
    evidence["nativePreviews"] = []
    pairs = {}
    native_windows = set()
    for row in rows:
        source = (row.get("source") or "").lower()
        check("saved" in source or "draft" in source, f"Wrong source in actual A/B row: {row!r}")
        expected = SAVED_RGB if "saved" in source else DRAFT_RGB
        other = DRAFT_RGB if expected == SAVED_RGB else SAVED_RGB
        item = {"session": row["id"], "sourceLabel": row["source"], "title": row["title"]}
        pair = check_scratch(row, app_process, executable, temp, expected, item, owned)
        pairs[row["id"]] = pair
        ident = find_native_window(pair[0], row["title"], env)
        check(ident not in native_windows, "A/B unexpectedly mapped the same native X11 client")
        native_windows.add(ident)
        item["mappedX11WindowId"] = ident
        # Actual displayed pixels, not inferred from PID or the TOML file.
        item["renderedSwatch"] = observe_pixels(pair[0], ident, expected, other, env)
        evidence["nativePreviews"].append(item)
        if expected == DRAFT_RGB:
            check_native_gestures(wd, app_process, pair[0], ident, pair[2], env, markers, item)
        else:
            bring_app(app_process, env)
        source_unchanged(paths, snapshot, wd, True, markers)
    check({item["scratchBackground"].lower() for item in evidence["nativePreviews"]} ==
          {SAVED_RGB.lower(), DRAFT_RGB.lower()}, "A/B did not contain actual saved and draft colors")
    check_capacity(wd, temp, rows)
    source_unchanged(paths, snapshot, wd, True, markers)
    print("PASS actual owned A/B native Alacritty windows and discriminated rendered background swatches; no source writes, two-session capacity", flush=True)

    # Direct native malformed-config control (independent of app ownership)
    # also proves closing the two product previews never kills an unrelated
    # real Alacritty process. No default shell or user config is involved.
    with malformed_native_control(pairs[rows[0]["id"]], temp.parent, executable, env,
                                  artifacts, evidence):
        bring_app(app_process, env)
        # Active windows remain frozen after a new draft edit. Reopening shows
        # stale source (no hidden auto-relaunch/Save).
        click(wd, testid("npl-close-dialog"))
        edit_background(wd, NEW_RGB)
        click(wd, testid("npl-open"))
        wait_for("active draft preview explicitly stale", lambda:
                 any(row["id"] in pairs and "draft" in (row["source"] or "").lower() and row["stale"]
                     for row in row_state(wd)))
        for row in rows:
            item = next(e for e in evidence["nativePreviews"] if e["session"] == row["id"])
            pair = pairs[row["id"]]
            check(pair[0].alive() and pair[1].alive(), "Draft edit invalidated live owned preview unexpectedly")
            check(digest(pair[2] / "preview.toml") == item["scratchConfigSha256"],
                  "Frozen scratch changed after draft edit")
            item["afterEditRenderedSwatch"] = observe_pixels(
                pair[0], item["mappedX11WindowId"], item["scratchBackground"], NEW_RGB, env)
            bring_app(app_process, env)
            close_session(wd, row, pair, env)
        source_unchanged(paths, snapshot, wd, True, markers)
    print("PASS independent real Alacritty malformed-config loader still starts bounded helper; unaffected by product preview close", flush=True)
    check(not list(temp.glob("alacritty-preview-*")), "Closed preview left scratch directories")
    evidence["staleEditPreservesFrozenPixelsAndScratch"] = True
    evidence["cleanupTwoOwnedProcessesAndHelpers"] = True
    print("PASS draft edit marks frozen session stale; both old native pixel values and scratch config preserved, exact owned cleanup", flush=True)

    # Stale reviewed source after actual external edit must not launch. This
    # is an intentional change to disposable fixture only, not a production
    # malformed-scratch injection. Snapshot baseline updates after external change.
    if not visible(wd, testid("npl-source")):
        click(wd, testid("npl-open"))
    select_value(wd, testid("npl-source"), "draft")
    click(wd, testid("npl-prepare"))
    wait_for("stale review ready", lambda: visible(wd, testid("npl-confirm")))
    root_before = root.read_bytes()
    root.write_bytes(root_before + b"\n# external fixture revision after review\n")
    changed = tracked_state(paths)
    check(changed[str(root)]["hash"] != snapshot[str(root)]["hash"], "External fixture revision failed")
    stale_pattern = "stale|changed|revision|outdated|prepare.*again|reopen|conflict|modified"
    def stale_rejected():
        return wd.read_dom(
            'const e=document.querySelector("[data-testid=npl-error]");'
            'const confirm=document.querySelector("[data-testid=npl-confirm]");'
            'const notice=[...document.querySelectorAll("[data-testid=npl-review] [role=status], .npl-review-footer [role=status]")];'
            'const match=text=>new RegExp(arguments[0],"i").test(text??"");'
            'return !!e&&match(e.innerText) || !!confirm?.disabled&&notice.some(x=>match(x.innerText));',
            stale_pattern)
    if not stale_rejected():
        click(wd, testid("npl-confirm"))
    wait_for("explicit stale review rejection", stale_rejected, timeout=18)
    check(not list(temp.glob("alacritty-preview-*")), "Stale-reviewed source started/saved scratch")
    check(tracked_state(paths) == changed, "Rejected stale plan modified actual source")
    evidence["staleExternalReviewRejected"] = True
    print("PASS actual external root edit between review and confirmation refused; no launch or source writes", flush=True)
    # Restore only the fixture intentionally changed by the test. Metadata
    # changes from external input are deliberate and tracked into the new base.
    root.write_bytes(root_before)
    restored = tracked_state(paths)
    if visible(wd, testid("npl-close-dialog")):
        click(wd, testid("npl-close-dialog"))
    click(wd, 'button[title="Reload configuration"]')
    from v13_smoke import click_text
    click_text(wd, "Discard", dialog=True)
    wait_clean(wd, root)
    source_unchanged(paths, restored, wd, False, markers)
    evidence["staleRecoveryReloadedSameRootWithoutWrites"] = True
    print("PASS actual Reload/Discard restored clean same-root editor after stale review; no source writes", flush=True)
    return tracked_state(paths)


def click_text_detect(wd):
    from v13_smoke import click_text
    click_text(wd, "Detect")


def test_font_doctor(wd, base, root, paths, markers, evidence):
    # Source fixture has actual system font installed. Raw bold/italic omitted
    # as approved inherited-family/automatic-style case, not copied normal.
    snapshot = tracked_state(paths)
    nav(wd, "Font")
    if not visible(wd, testid("fd-run")):
        click(wd, testid("fd-open"))
    if visible(wd, testid("fd-source")):
        select_value(wd, testid("fd-source"), "saved")
    click(wd, testid("fd-run"))
    def report_rows():
        return wd.read_dom("""
            return [...document.querySelectorAll('[data-testid="fd-face"]')].map(row=>({
                face:row.dataset.face,
                status:row.querySelector('[data-testid="fd-face-status"]')?.dataset.status,
                text:row.innerText,
                glyphs:[...row.querySelectorAll('[data-testid="fd-coverage"]')].map(g=>({
                    scalar:g.dataset.scalar,state:g.dataset.state,
                    builtinEligible:g.dataset.builtinEligible,text:g.innerText
                }))
            }));
        """)
    rows = wait_for("actual four-face font doctor report with glyph evidence", lambda:
                    (r if len(r:=report_rows()) == 4 and all(x.get("status") and x["glyphs"] for x in r) else None),
                    timeout=45)
    check({r["face"] for r in rows} == {"normal", "bold", "italic", "boldItalic"},
          f"Missing independent face identities {rows!r}")
    for face in ("normal", "bold", "italic", "boldItalic"):
        row_selector_fd = f'{testid("fd-face")}[data-face="{face}"]'
        click(wd, row_selector_fd + " > summary")
        wait_for("physically open report details", lambda: wd.read_dom(
            'return document.querySelector(arguments[0])?.open===true;', row_selector_fd))
    rows = report_rows()
    for row in rows:
        check(FONT_FAMILY in row["text"], "Actual configured font family not shown")
        ascii_result = [g for g in row["glyphs"] if str(g.get("scalar","")).upper() == "U+0041"]
        check(any(g.get("state") == "present" and "Present in selected font" in g["text"] for g in ascii_result),
              f"Known installed face did not report actual ASCII glyph: {row['face']}: {ascii_result!r}")
        eligible = [g for g in row["glyphs"] if g.get("scalar") == "U+E0B0"]
        check(len(eligible) == 1 and eligible[0].get("builtinEligible") == "eligible",
              "Powerline native built-in eligibility must not be confused with file glyph coverage")
        if row["face"] != "normal":
            check("Inherited" in row["text"] and "Automatic style" in row["text"] and row["status"] != "exact",
                  "Omitted secondary requests falsely copied normal style or claimed exact")
        else:
            check(row["status"] == "exact", "Known unique normal Book face not matched exactly")
    source_unchanged(paths, snapshot, wd, False, markers)
    evidence["fontDoctor"] = {"actualConfiguredFamily": FONT_FAMILY, "faces": rows,
                              "sourceUnchanged": True, "scope": "native font inventory/cmap report, not final rasterization"}
    print("PASS actual four-face Font Doctor system font/cmap report, explicit coverage, source clean", flush=True)

    # Independent explicit missing optional secondary style. Unlike automatic
    # role style, a distinct invalid name must not be reported as exact.
    base_before = base.read_bytes()
    base.write_bytes(base_before + b'\n[font.bold]\nstyle="NPL deliberately missing style"\n')
    check(tomllib.loads(base.read_text())["font"]["bold"]["style"] == "NPL deliberately missing style",
          "Invalid-style test fixture didn't parse")
    click(wd, 'button[title="Reload configuration"]')
    wait_clean(wd, root)
    changed = tracked_state(paths)
    nav(wd, "Font")
    if not visible(wd, testid("fd-run")):
        click(wd, testid("fd-open"))
    if visible(wd, testid("fd-source")):
        select_value(wd, testid("fd-source"), "draft")
    click(wd, testid("fd-run"))
    def missing_style_report():
        values = report_rows()
        return next((row for row in values if row["face"] == "bold"
                     and "NPL deliberately missing style" in row["text"]), None)
    bold = wait_for("actual unavailable explicit Bold style report", missing_style_report, timeout=45)
    check(bold["status"] == "candidate", "Missing style did not return explicit inspected candidate")
    click(wd, f'{testid("fd-face")}[data-face="bold"] > summary')
    source_unchanged(paths, changed, wd, False, markers)
    # Select actual candidate with explicit user adoption; never invoke native
    # adoption from JS. An available replacement must be specific to Bold row.
    adopt = f'{testid("fd-candidate")}[data-face="bold"][data-family="{FONT_FAMILY}"][data-style="Bold"] {testid("fd-adopt")}'
    wait_for("actual installed Bold candidate has explicit adoption control", lambda: enabled(wd, adopt), timeout=15)
    click(wd, adopt)
    wait_for("visible explicit candidate adoption review", lambda: visible(wd, testid("fd-adopt-confirm")))
    source_unchanged(paths, changed, wd, False, markers)
    click(wd, testid("fd-adopt-cancel"))
    wait_for("cancelled adoption review closes", lambda: not visible(wd, testid("fd-adopt-confirm")))
    source_unchanged(paths, changed, wd, False, markers)
    click(wd, adopt)
    click(wd, testid("fd-adopt-confirm"))
    wait_for("explicit candidate adoption dirties draft", wd.save_enabled, timeout=15)
    source_unchanged(paths, changed, wd, True, markers)
    # The dedicated token-bound undo restores the exact old draft, with no
    # disk write. Recheck before accepting a fresh adoption and actual Save.
    click(wd, testid("fd-undo"))
    wait_clean(wd, root)
    source_unchanged(paths, changed, wd, False, markers)
    evidence["fontDoctor"]["explicitAdoptionCancelAndUndoUnchanged"] = True
    click(wd, testid("fd-run"))
    wait_for("fresh font Doctor report after undo", missing_style_report, timeout=45)
    selector_fd = f'{testid("fd-face")}[data-face="bold"]'
    if not wd.read_dom('return document.querySelector(arguments[0])?.open===true;', selector_fd):
        click(wd, selector_fd + " > summary")
    click(wd, adopt)
    click(wd, testid("fd-adopt-confirm"))
    wait_for("fresh explicit adoption dirties draft", wd.save_enabled, timeout=15)
    source_unchanged(paths, changed, wd, True, markers)
    # Only explicit normal Save may modify disk; unrelated root/theme files
    # are checked separately, and actual TOML is re-read.
    root_before_save = tomllib.loads(root.read_text())
    base_before_save = tomllib.loads(base.read_text())
    click(wd, "[data-guide=save]")
    wait_clean(wd, root)
    saved = tomllib.loads(base.read_text())
    saved_root = tomllib.loads(root.read_text())
    check(saved.get("font", {}).get("bold", {}).get("style") == "Bold",
          "Explicit Font Doctor adoption did not update existing Base style owner")
    check(saved_root.get("font", {}).get("bold", {}).get("family") == FONT_FAMILY,
          "Explicit Font Doctor adoption did not materialize omitted family in writable Root")
    expected_root = root_before_save
    expected_root.setdefault("font", {}).setdefault("bold", {})["family"] = FONT_FAMILY
    expected_base = base_before_save
    expected_base["font"]["bold"]["style"] = "Bold"
    check(saved == expected_base and saved_root == expected_root,
          "Explicit single-face Save changed unrelated Root/Base semantic values")
    check(saved["font"]["normal"] == tomllib.loads(base_before.decode())["font"]["normal"],
          "Bold adoption changed unrelated Normal face")
    after = tracked_state(paths)
    check(all(after[p] == changed[p] for p in changed if p not in (str(base), str(root))),
          "Explicit Font Doctor Save also changed unrelated source")
    check(all(not marker.exists() for marker in markers), "Unexpected command during font doctor")
    evidence["fontDoctor"]["unavailableStyleNotExact"] = True
    evidence["fontDoctor"]["explicitBoldAdoptionSaved"] = saved["font"]["bold"]
    print("PASS actual missing Bold style diagnostic, explicit one-face adoption remains draft until real Save; unrelated source untouched", flush=True)


def failure_close_previews(wd, app, executable, env, scratch, owned, errors):
    """Attempt application-managed cleanup of exact owned sessions on failure."""
    if app is None or not app.alive() or wd.session_id is None:
        return
    try:
        bring_app(app, env)
        active = [r for r in row_state(wd) if r.get("pid") and r["pid"].isdigit()
                  and visible(wd, row_selector(r) + " " + testid("npl-session-close"))]
        check(len(active) <= 2, "Unexpected number of live preview rows")
    except Exception as exc:
        errors.append(f"failure-path inspect owned rows: {exc!r}")
        return
    pairs = []
    for row in active:
        try:
            p = OwnedProcess.capture(row_pid(row), executable, app.pid)
            owned[p.pid] = p
            argv = proc_argv(p.pid)
            cfg = Path(argv[argv.index("--config-file") + 1])
            folder = cfg.parent
            fm = folder.lstat()
            check(cfg.name == "preview.toml" and cfg.resolve(strict=True) == cfg
                  and folder.parent == scratch.resolve(strict=True)
                  and folder.name.startswith("alacritty-preview-")
                  and stat.S_ISDIR(fm.st_mode) and stat.S_IMODE(fm.st_mode) == 0o700
                  and fm.st_uid == os.getuid(), "Failure cleanup requires exact private preview path")
            marker = folder / "ready"
            mm = marker.lstat()
            check(stat.S_ISREG(mm.st_mode) and mm.st_uid == os.getuid()
                  and mm.st_nlink == 1 and mm.st_size <= 128,
                  "Failure cleanup requires exact private marker")
            h = re.fullmatch(r"NPL1 ([a-f0-9]{32}) (\d+) (\d+)", marker.read_text().strip())
            check(h and int(h.group(3)) == p.pid and argv[argv.index("--command") + 1:argv.index("--command") + 4] ==
                  [str(folder / "sample"), "--preview-v1", h.group(1)], "Failure cleanup marker mismatch")
            child = OwnedProcess.capture(int(h.group(2)), folder / "sample", p.pid)
            owned[child.pid] = child
            pairs.append((row, (p, child, folder)))
        except Exception as exc:
            errors.append(f"failure-path capture owned row: {exc!r}")
    for row, pair in pairs:
        try:
            bring_app(app, env)
            close_session(wd, row, pair, env)
        except Exception as exc:
            errors.append(f"failure-path physical Close: {exc!r}")


def run(args):
    app = args.app.resolve(strict=True)
    executable = args.alacritty.resolve(strict=True)
    artifacts = args.artifacts.resolve()
    artifacts.mkdir(parents=True, exist_ok=True)
    for old in ("result.json", "failure.txt", "cleanup-error.txt", "failure-cleanup.txt"):
        (artifacts / old).unlink(missing_ok=True)
    require_private_xvfb()
    check(run_command(executable, "--version").split()[1] == "0.17.0",
          "This targeted fixture requires actual Alacritty 0.17.0")
    driver_binary, native_driver = shutil.which("tauri-driver"), shutil.which("WebKitWebDriver")
    owned = {}
    evidence = {"fixture": "synthetic private Xvfb", "nativeVersion": "0.17.0",
                "backend": "Linux X11", "fullAcceptance": False}
    with tempfile.TemporaryDirectory(prefix="alacritty-ui-p0-", dir="/tmp") as temp:
        directory = Path(temp)
        env, root, base, extra, scratch, user_marker, url_marker = setup_p0_fixture(directory)
        bundled = sorted((app.parent / "themes").glob("*.toml"))
        check(len(bundled) == 174, "Exact pinned 174 bundled presets missing")
        paths = [root, base, extra, *bundled]
        port, native_port = free_port(), free_port()
        while native_port == port:
            native_port = free_port()
        wd = WebDriver(port)
        driver = None
        process = None
        try:
            with (artifacts / "tauri-driver.log").open("wb") as log:
                driver = subprocess.Popen(
                    [driver_binary, "--port", str(port), "--native-port", str(native_port),
                     "--native-driver", native_driver],
                    env=env, cwd=directory, stdout=log, stderr=subprocess.STDOUT,
                    start_new_session=True)
                wait_for("native WebDriver ready", wd.ready, timeout=25)
                wd.start(app)
                process = app_process(app, driver.pid)
                test_npl(wd, process, executable, env, root, paths, scratch,
                         (user_marker, url_marker), owned, artifacts, evidence)
                test_font_doctor(wd, base, root, paths, (user_marker, url_marker), evidence)
        except BaseException:
            (artifacts / "failure.txt").write_text(traceback.format_exc(), encoding="utf-8")
            wd.diagnostics(artifacts)
            raise
        finally:
            failed = sys.exc_info()[0] is not None
            cleanup_errors = []
            if failed:
                failure_close_previews(wd, process, executable, env, scratch, owned, cleanup_errors)
            for p in reversed(list(owned.values())):
                if p.alive():
                    # Finding an owned preview alive at normal end is a
                    # cleanup failure, even if test can terminate its exact PID.
                    if not failed:
                        cleanup_errors.append(f"owned PID {p.pid} still alive at normal completion")
                    try:
                        p.stop_owned()
                    except Exception as exc:
                        cleanup_errors.append(f"owned PID {p.pid}: {exc!r}")
            try:
                wd.close()
            except Exception as exc:
                cleanup_errors.append(f"WebDriver: {exc!r}")
            try:
                stop_process(driver)
            except Exception as exc:
                cleanup_errors.append(f"driver group: {exc!r}")
            remaining = list(scratch.glob("alacritty-preview-*"))
            if remaining:
                cleanup_errors.append(f"application left {len(remaining)} private scratch session dirs")
            if cleanup_errors:
                (artifacts / "cleanup-error.txt").write_text("\n".join(cleanup_errors), encoding="utf-8")
                if not failed:
                    raise AssertionError("Native owned cleanup failed: " + "; ".join(cleanup_errors))
            elif failed:
                (artifacts / "failure-cleanup.txt").write_text(
                    "Failure-path owned cleanup completed; original failure remains.\n", encoding="utf-8")
    # Write successful scoped evidence only after all confined cleanup.
    evidence["result"] = "pass"
    evidence["notRun"] = [
        "full NPL01-NPL14/FD01-FD12 acceptance matrix",
        "macOS, Windows, Wayland physical native GUI",
        "Alacritty 0.16.1/0.15.1 regression",
        "forced malformed generated scratch at production launch without approved seam",
        "paired built-in-vs-font rasterization and actual glyph fallback chain",
        "auto-theme slot-specific native preview; theme trial, virtual Default, crash/TTL",
        "stock opener mouse URL activation if no safe instrumented target",
    ]
    (artifacts / "result.json").write_text(json.dumps(evidence, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=Path, required=True)
    parser.add_argument("--alacritty", type=Path, required=True)
    parser.add_argument("--artifacts", type=Path, required=True)
    run(parser.parse_args())


if __name__ == "__main__":
    main()
