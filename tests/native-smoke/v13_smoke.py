"""Targeted v1.3 production Tauri integration coverage (synthetic fixtures only).

All editor actions go through visible WebDriver controls. Never call Tauri invoke
from injected JavaScript. Portal changes require a dedicated private session bus
created using the fixture HOME/XDG paths; no existing desktop setting is touched.
"""
from __future__ import annotations

import json
import os
import re
import select
import signal
import stat
import shutil
import subprocess
import time
import tomllib
import traceback
from pathlib import Path

from linux_smoke import check, digest, hashes, wait_for, stop_process, query_real_runtime, require_terminal_alive


def testid(value):
    return f'[data-testid="{value}"]'


VISIBILITY_ASSERTION = '''
const e=document.querySelector(arguments[0]);
if(!e||!e.isConnected)return false;
// WebKit can expose non-zero layout boxes for descendants of collapsed
// details. Only the first summary (and its descendants) is interactable.
for(let ancestor=e;ancestor;ancestor=ancestor.parentElement){
    if(ancestor.hidden||ancestor.matches("dialog:not([open])"))return false;
    if(ancestor!==e&&ancestor.matches("details:not([open])")){
        const summary=[...ancestor.children].find(child=>child.tagName==="SUMMARY");
        if(!summary||!summary.contains(e))return false;
    }
    const style=getComputedStyle(ancestor);
    if(style.display==="none"||style.visibility==="hidden"||style.contentVisibility==="hidden")return false;
}
const rect=e.getBoundingClientRect();
return rect.width>0&&rect.height>0;
'''


def visible(wd, selector):
    return wd.read_dom(VISIBILITY_ASSERTION, selector)


def present(wd, selector):
    # A read-only existence probe does not need a WebDriver element handle.
    # React may remove a node while WebKit is constructing a remote handle,
    # which returns stale-element 404 even though the DOM update succeeded.
    return wd.read_dom('return document.querySelector(arguments[0])!==null;', selector)


def enabled(wd, selector):
    return visible(wd, selector) and wd.read_dom(
        'const e=document.querySelector(arguments[0]);return !!e&&!e.matches(":disabled")&&e.getAttribute("aria-disabled")!=="true";', selector
    )


def click(wd, selector, description=None):
    wait_for(description or selector, lambda: enabled(wd, selector))
    wd.click(selector)


def open_details(wd, selector):
    """Actual summary click, not a JS mutation or a hidden rect assertion."""
    summary = selector + ' > summary'
    wait_for(f'disclosure visible: {selector}', lambda: visible(wd, summary))
    def expanded():
        return wd.read_dom('return document.querySelector(arguments[0])?.open===true;', selector)
    if not expanded():
        click(wd, summary)
    wait_for(f'disclosure physically expanded: {selector}', expanded)


def click_text(wd, label, *, dialog=False):
    prefix = '//dialog[@open]//button' if dialog else '//button'
    selector = f"{prefix}[normalize-space(.)={json.dumps(label)}]"
    # Poll exact text/uniqueness without constructing element handles while
    # React is rendering. The actual click still uses real WebDriver once.
    wait_for(label, lambda: wd.read_dom(
        'const matches=document.evaluate(arguments[0],document,null,XPathResult.ORDERED_NODE_SNAPSHOT_TYPE,null);'
        'const button=matches.snapshotItem(0);return matches.snapshotLength===1&&!!button'
        '&&!button.matches(":disabled")&&button.getAttribute("aria-disabled")!=="true";',
        selector
    ))
    wd.click(selector, 'xpath')


def nav(wd, page):
    click(wd, f'button.nav[aria-label="{page}"]')
    wait_for(f'{page} selected', lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.getAttribute("aria-current")==="page";',
        f'button.nav[aria-label="{page}"]'
    ))


def current_path(wd):
    return wd.read_dom('return document.querySelector(".filepath")?.title ?? null;')


def wait_clean(wd, path=None):
    state = None
    def ready():
        nonlocal state
        state = wd.editor_state()
        return (state['saveDisabled'] is True and not state['dialogOpen']
                and not state['error'] and not state['activeErrors']
                and state['reloadDisabled'] is False
                and (path is None or (state['label'] == 'Saved' and state['rootPath'] == str(path))))
    try:
        wait_for(f'clean workspace {path}', ready)
    except TimeoutError as exc:
        raise TimeoutError(f"{exc}; last actual DOM state={json.dumps(state, ensure_ascii=False)}") from exc


def assert_visible_profile(wd, name):
    # Desktop smoke viewport: short profile labels should actually fit, not
    # merely exist in a hidden DOM span while the selector shows a chevron.
    last = None
    def visible_name():
        nonlocal last
        last = wd.read_dom(
            'const e=document.querySelector("[data-testid=profile-selector] > span");'
            'if(!e)return null;'
            'const r=e.getBoundingClientRect(),s=getComputedStyle(e);'
            'return {text:e.textContent.trim(),width:r.width,height:r.height,'
            'clientWidth:e.clientWidth,scrollWidth:e.scrollWidth,'
            'fits:s.visibility!=="hidden"&&s.display!=="none"&&r.width>0&&r.height>0'
            '&&e.scrollWidth<=e.clientWidth+1&&r.left>=0&&r.right<=innerWidth};',
            name
        )
        return last and last['text'] == name and last['fits']
    try:
        wait_for(f'current profile label visibly fits: {name}', visible_name)
    except TimeoutError as error:
        raise AssertionError(f'{error}; actual label layout: {last}') from error


def font_state(wd):
    return wd.read_dom(
        'const e=document.querySelector("input[aria-label=\\"Font size\\"]");'
        'const slider=document.querySelector("input[aria-label=\\"Font size slider\\"]");'
        'const save=document.querySelector("[data-guide=save]");'
        'const status=document.querySelector(".toolbar .status span");'
        'return {value:e?.value??null, slider:slider?.value??null,'
        'invalid:e?.getAttribute("aria-invalid")??null, disabled:e?.matches(":disabled")??null,'
        'focused:document.activeElement===e, selection:[e?.selectionStart??null,e?.selectionEnd??null],'
        'saveDisabled:save?.disabled??null, status:status?.textContent.trim()??null};'
    )


def edit_font(wd, size, description):
    # Real user typing with standard WebDriver clear + send keys. Do not use
    # injected JS to set the value, a slider workaround, delays between digits,
    # or retry a lost keystroke. Numeric text, parsed model and Save must agree.
    selector = 'input[aria-label="Font size"]'
    wait_for('font input enabled', lambda: enabled(wd, selector))
    try:
        wd.fill(selector, str(size))
    except RuntimeError as error:
        raise AssertionError(f'Native text entry failed for {size}; actual DOM: {font_state(wd)}') from error
    last = None
    def ready():
        nonlocal last
        last = font_state(wd)
        return (last['value'] == str(size) and last['slider'] == str(size)
                and last['invalid'] != 'true' and last['disabled'] is False
                and last['saveDisabled'] is False and last['status'] == 'Unsaved')
    try:
        wait_for(description, ready)
    except TimeoutError as error:
        raise AssertionError(f'{error}; intended text and draft={size}; last actual DOM: {last}') from error


def assert_hashes(snapshot, message):
    check(hashes([Path(p) for p in snapshot]) == snapshot, message)


def profile_id(wd, name):
    # Return the actual generated UUID from a visible matching option. Do not
    # manufacture IDs or call the native registry from the test.
    return wd.read_dom(
        'const e=[...document.querySelectorAll("[data-testid^=profile-option-]")].find('
        'el=>el.textContent.includes(arguments[0]));'
        'return e?.getAttribute("data-testid")?.slice("profile-option-".length) ?? null;', name
    )


def open_profile_selector(wd):
    if not visible(wd, testid('profile-option-system-default')):
        click(wd, testid('profile-selector'))
    wait_for('Default pinned in selector', lambda: visible(wd, testid('profile-option-system-default')))
    check(wd.read_dom(
        'return document.querySelector("[data-testid^=profile-option-]")?.getAttribute("data-testid")'
        '==="profile-option-system-default";'
    ), 'Default is not the first Profile')


def select_profile(wd, identifier):
    open_profile_selector(wd)
    click(wd, testid(f'profile-option-{identifier}'))


def profile_management(wd):
    nav(wd, 'Configuration')
    if not visible(wd, testid('profile-register')):
        open_profile_selector(wd)
        click(wd, testid('profile-manage'))
    wait_for('Profiles management', lambda: visible(wd, testid('profile-register')))


def register_profile(wd, name, path):
    profile_management(wd)
    click(wd, testid('profile-register'))
    wait_for('register profile dialog', lambda: visible(wd, testid('profile-path')))
    wd.fill(testid('profile-name'), name)
    wd.fill(testid('profile-path'), str(path))
    click(wd, testid('profile-confirm'))
    wait_for('register dialog closes', lambda: not visible(wd, testid('profile-path')))
    open_profile_selector(wd)
    return wait_for('registered Profile appears', lambda: profile_id(wd, name))


def profile_workflow(wd, directory, default_root, default_snapshot):
    """Work root selection, draft cancel/discard/save, actual independent root files."""
    assert_visible_profile(wd, 'Default')
    work = directory / 'work profile'
    work.mkdir()
    work_root = work / 'work.toml'
    inherited = work / 'shared-base.toml'
    inherited.write_text('# independent test source\n[env]\nCI_PROFILE_SENTINEL="work"\n', encoding='utf-8')
    work_root.write_text(
        '# isolated work root\nlive_config_reload = false\n[general]\nimport = ["shared-base.toml"]\nipc_socket = true\n'
        '[font]\nsize = 18.0\n[window]\ntitle = "Profile Work smoke"\n', encoding='utf-8'
    )
    original = hashes([work_root, inherited])
    work_id = register_profile(wd, 'Work smoke', work_root)
    check(work_id != 'system-default', 'Cannot create another Default')
    assert_hashes(original, 'Registration changed existing external Profile files')
    assert_hashes(default_snapshot, 'Registration wrote unrelated Default data')
    # Linux actual hard-link alias must not acquire a second independently
    # writable profile identity. Exercise the visible registration failure.
    alias = work_root.with_name('alias.toml')
    alias.hardlink_to(work_root)
    try:
        profile_management(wd)
        click(wd, testid('profile-register'))
        wd.fill(testid('profile-name'), 'Alias smoke')
        wd.fill(testid('profile-path'), str(alias))
        click(wd, testid('profile-confirm'))
        wait_for('same-inode alias registration refused', lambda: wd.read_dom(
            'return !!document.querySelector("dialog[open] [role=alert]")?.textContent.trim();'
        ))
        click_text(wd, 'Cancel', dialog=True)
        open_profile_selector(wd)
        check(profile_id(wd, 'Alias smoke') is None, 'Alias created a second registered Profile')
    finally:
        alias.unlink()
    assert_hashes(original, 'Rejected alias registration modified original Work files')
    select_profile(wd, work_id)
    wait_clean(wd, work_root)
    assert_visible_profile(wd, 'Work smoke')
    nav(wd, 'Font')
    font = 'input[aria-label="Font size"]'
    wait_for('Work size loaded independently', lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.value==="18";', font
    ))
    edit_font(wd, 19, 'font text/model agree and activate Save')
    select_profile(wd, 'system-default')
    wait_for('dirty Profile switch guard', lambda: wd.editor_state()['dialogOpen'])
    click_text(wd, 'Cancel', dialog=True)
    wait_for('canceled switch preserves Work draft', lambda: current_path(wd) == str(work_root) and wd.save_enabled())
    assert_hashes(original, 'Canceled switch wrote Work data')
    assert_hashes(default_snapshot, 'Canceled switch wrote Default data')
    select_profile(wd, 'system-default')
    wait_for('second dirty switch guard', lambda: wd.editor_state()['dialogOpen'])
    click_text(wd, 'Discard', dialog=True)
    wait_clean(wd, default_root)
    assert_visible_profile(wd, 'Default')
    assert_hashes(original, 'Discard saved Work draft')
    assert_hashes(default_snapshot, 'Discard wrote Default data')
    select_profile(wd, work_id)
    wait_clean(wd, work_root)
    nav(wd, 'Font')
    wait_for('discarded draft not persisted', lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.value==="18";', font
    ))
    edit_font(wd, 20, 'second font text/model agree and activate Save')
    select_profile(wd, 'system-default')
    wait_for('save before switching', lambda: wd.editor_state()['dialogOpen'])
    click_text(wd, 'Save and continue', dialog=True)
    wait_clean(wd, default_root)
    check(tomllib.loads(work_root.read_text(encoding='utf-8'))['font']['size'] == 20,
          'Work save was lost or applied to another root')
    check(digest(inherited) == original[str(inherited)], 'Owned Work save rewrote inherited env source')
    assert_hashes(default_snapshot, 'Saving Work touched Default or preset files')
    print('PASS Profile registration and dirty Cancel/Discard/Save; independent actual root hashes', flush=True)
    return work_id, work_root, inherited


def set_fixture_launch(wd, identifier, sleep, cwd, marker):
    """Only configure explicit, harmless fixture executable and synthetic env."""
    profile_management(wd)
    click(wd, testid(f'profile-settings-{identifier}'))
    wd.fill(testid('profile-shell'), str(sleep))
    wd.fill(testid('profile-cwd'), str(cwd))
    wd.fill(testid('profile-shell-args'), '["60"]')
    click(wd, testid('profile-env-reveal'))
    wd.fill(testid('profile-env'), json.dumps({'CI_PROFILE_LAUNCH_MARKER': marker}))
    click(wd, testid('profile-settings-save'))
    wait_for('profile launch settings persisted', lambda: not visible(wd, testid('profile-settings-save')))


def fixture_process(pid, executable, env, marker):
    """Identify only a known test process by executable and unique fixture env."""
    proc = Path(f'/proc/{pid}')
    if (proc/'exe').resolve(strict=True) != executable.resolve(strict=True):
        return None
    process_env = (proc/'environ').read_bytes().split(b'\0')
    if all(item in process_env for item in (
        f"XDG_RUNTIME_DIR={env['XDG_RUNTIME_DIR']}".encode(),
        f"HOME={env['HOME']}".encode(),
        f'CI_PROFILE_LAUNCH_MARKER={marker}'.encode(),
    )):
        return proc
    return None


def confirm_fixture_launch(wd, executable, env, sleep, cwd, marker, expected_title,
                           expected_font, config_file):
    """Confirm exact reviewed argv and verify the actual isolated native process.

    config_file=None proves the Default native discovery command contains no
    configuration override. The runtime title/font must still come from the
    actual synthetic discovered config, not command-line options.
    """
    wait_for('actual launch review', lambda: visible(wd, testid('profile-launch-arguments')))
    argv = json.loads(wd.read_dom('return document.querySelector(arguments[0]).textContent;', testid('profile-launch-arguments')))
    expected = ([] if config_file is None else ['--config-file', str(config_file)]) + [
        '--working-directory', str(cwd), '--command', str(sleep), '60']
    check(argv == expected, 'Actual launch review does not match exact isolated fixture arguments')
    check('CI_PROFILE_LAUNCH_MARKER' in wd.text(), 'Review omitted the synthetic environment key')
    check(marker not in wd.text(), 'Launch review unnecessarily reveals the synthetic environment value')
    runtime_dir = Path(env['XDG_RUNTIME_DIR'])
    existing_entries = set(runtime_dir.iterdir())
    pid = None
    try:
        click(wd, testid('profile-launch-confirm'))
        wait_for('real launch result', lambda: visible(wd, testid('profile-launch-result')))
        result = wd.read_dom('return document.querySelector(arguments[0]).textContent;', testid('profile-launch-result'))
        match = re.search(r'PID\s+(\d+)', result)
        check(match, 'Launch result did not report actual process ID')
        pid = int(match.group(1))
        proc = fixture_process(pid, executable, env, marker)
        check(proc is not None, 'Reported native process does not identify our isolated Alacritty fixture')
        actual_argv = os.fsdecode((proc/'cmdline').read_bytes()).split('\0')[1:-1]
        check(actual_argv == argv, 'Launched native process argv differs from explicit review')
        def exact_child():
            try:
                children = set()
                for entry in (proc/'task').glob('*/children'):
                    children.update(entry.read_text().split())
                for child in children:
                    child_proc = Path('/proc') / child
                    if ((child_proc/'exe').resolve(strict=True) == sleep
                            and (child_proc/'cwd').resolve(strict=True) == cwd):
                        # The only process inspected is our proven synthetic
                        # sleep child. Assert just fixture keys, never log env.
                        child_env = (child_proc/'environ').read_bytes().split(b'\0')
                        if (f'CI_PROFILE_LAUNCH_MARKER={marker}'.encode() in child_env
                                and f"HOME={env['HOME']}".encode() in child_env):
                            # Upstream supplies ALACRITTY_SOCKET to its child.
                            # Use that exact new socket, not an arbitrary IPC
                            # endpoint found by scanning the user's environment.
                            item = next((e for e in child_env if e.startswith(b'ALACRITTY_SOCKET=')), None)
                            window_id = next((e for e in child_env if e.startswith(b'ALACRITTY_WINDOW_ID=')), None)
                            if item and window_id:
                                path = Path(os.fsdecode(item.split(b'=', 1)[1]))
                                target = window_id.split(b'=', 1)[1].decode('ascii', errors='replace')
                                if (path.parent.resolve() == runtime_dir.resolve()
                                        and path not in existing_entries
                                        and stat.S_ISSOCK(path.stat().st_mode)
                                        and target.isdigit() and 0 < int(target) < 2**63):
                                    return path, target
            except FileNotFoundError:
                return False
            return False
        socket_path, actual_window_id = wait_for('actual harmless child cwd/env and own IPC socket/window ID', exact_child, timeout=15)
        def native_runtime():
            try:
                for target in ('-1', actual_window_id):
                    actual = query_real_runtime(executable, socket_path, env, target)
                    if (actual.get('window', {}).get('identity', {}).get('title') != expected_title
                            or actual.get('font', {}).get('size') != expected_font):
                        return False
                return True
            except (OSError, ValueError, AssertionError, subprocess.TimeoutExpired):
                return False
        wait_for('actual launched Alacritty IPC reflects exact isolated config', native_runtime, timeout=30)
        click_text(wd, 'Close', dialog=True)
        wait_for('launch review closed', lambda: not visible(wd, testid('profile-launch-result')))
    finally:
        if pid is not None:
            # Never kill a PID based on the UI result alone. Re-identify the
            # binary AND unique synthetic HOME/runtime/marker immediately before
            # cleanup. Driver process-group cleanup remains the final fallback.
            try:
                if fixture_process(pid, executable, env, marker) is not None:
                    os.kill(pid, signal.SIGTERM)
            except (FileNotFoundError, ProcessLookupError):
                pass


def profile_launch_workflow(wd, work_id, work_root, inherited, default_root,
                            executable, env, default_snapshot):
    """Launch actual Default and custom saved config while keeping a dirty draft."""
    work_snapshot = hashes([work_root, inherited])
    sleep = Path('/bin/sleep').resolve(strict=True)
    wait_clean(wd, default_root)
    set_fixture_launch(wd, 'system-default', sleep, default_root.parent, 'default-fixture')
    assert_hashes(default_snapshot, 'Changing Default launch settings rewrote actual config')
    # The toolbar activates the current Profile. Default must run with no
    # --config-file at all and discover the synthetic XDG default itself.
    click(wd, '[data-v13-launch]')
    confirm_fixture_launch(wd, executable, env, sleep, default_root.parent,
                           'default-fixture', 'Native smoke fixture', 13, None)
    assert_hashes(default_snapshot, 'Default native launch mutated source file')
    assert_hashes(work_snapshot, 'Default native launch modified independent Work')
    print('PASS actual Default native discovery without forced --config-file; real IPC/title/font and synthetic child', flush=True)

    set_fixture_launch(wd, work_id, sleep, work_root.parent, 'work-fixture')
    assert_hashes(work_snapshot, 'Changing Work launch settings rewrote Profile TOML')
    assert_hashes(default_snapshot, 'Changing Work launch settings rewrote Default')
    select_profile(wd, work_id)
    wait_clean(wd, work_root)
    nav(wd, 'Font')
    font = 'input[aria-label="Font size"]'
    edit_font(wd, 23, 'Work dirty font text/model distinct from saved disk')
    click(wd, '[data-v13-launch]')
    wait_for('dirty launch Cancel/Launch saved/Save and launch guard', lambda: wd.read_dom(
        'return document.querySelector("dialog[open] h2")?.textContent.trim()==="Unsaved changes";'))
    check('Launch saved' in wd.text() and 'Save and launch' in wd.text(),
          'Dirty launch guard omitted explicit preservation/save alternatives')
    click_text(wd, 'Cancel', dialog=True)
    wait_for('canceled launch keeps Work draft', lambda: not wd.editor_state()['dialogOpen'] and wd.save_enabled())
    assert_hashes(work_snapshot, 'Canceled launch wrote Work draft')

    click(wd, '[data-v13-launch]')
    wait_for('second dirty launch guard', lambda: wd.editor_state()['dialogOpen'])
    click_text(wd, 'Launch saved', dialog=True)
    # Disk font is 20; dirty front-end font is 23. Actual launched terminal
    # must use disk content, while the current editor retains its pending 23.
    confirm_fixture_launch(wd, executable, env, sleep, work_root.parent,
                           'work-fixture', 'Profile Work smoke', 20, work_root)
    wait_for('Launch saved kept dirty Work editor intact', lambda:
             current_path(wd) == str(work_root) and wd.save_enabled() and
             wd.read_dom('return document.querySelector(arguments[0])?.value==="23";', font))
    assert_hashes(work_snapshot, 'Launch saved silently committed/discarded Work draft')
    assert_hashes(default_snapshot, 'Independent terminal launch changed Default')
    click(wd, 'button[title="Reload configuration"]')
    wait_for('clean up only test draft', lambda: wd.editor_state()['dialogOpen'])
    click_text(wd, 'Discard', dialog=True)
    wait_clean(wd, work_root)
    wait_for('discard returns actual saved font', lambda:
             wd.read_dom('return document.querySelector(arguments[0])?.value==="20";', font))
    assert_hashes(work_snapshot, 'Discarding post-launch draft changed Work source files')
    print('PASS dirty launch cancel and Launch saved; actual independent Work Alacritty uses saved disk, draft preserved until explicit discard', flush=True)


def doctor_workflow(wd, work_id, work_root, inherited, default_snapshot):
    select_profile(wd, work_id)
    wait_clean(wd, work_root)
    nav(wd, 'Configuration')
    initial = hashes([work_root, inherited])
    click(wd, testid('doctor-scan'))
    wait_for('Doctor completes scan', lambda: visible(wd, testid('doctor-diagnostics')))
    legacy = '[data-testid="doctor-diagnostic"][data-code="legacyReload"]'
    preview = legacy + ' ' + testid('doctor-fix-preview')
    wait_for('visible legacy diagnostic disclosure indicator', lambda: visible(wd, legacy + ' .doctor-disclosure'))
    open_details(wd, legacy)
    check(wd.read_dom(
        'const d=document.querySelector(arguments[0]);return !!d?.open&&[...d.querySelectorAll("code")].some(c=>c.textContent.trim()===arguments[1]);',
        legacy, str(work_root)
    ), 'Expanded Doctor diagnostic failed to identify exact actual source file')
    click(wd, preview)
    wait_for('explicit Doctor fix preview', lambda: visible(wd, testid('doctor-fix-apply')))
    click(wd, testid('doctor-fix-cancel'))
    wait_for('canceled Doctor plan closes', lambda: not visible(wd, testid('doctor-fix-apply')))
    check(not wd.save_enabled(), 'Canceled Doctor fix dirtied draft')
    assert_hashes(initial, 'Doctor scan/preview/cancel modified local files')
    assert_hashes(default_snapshot, 'Doctor scanned Work but modified Default')
    open_details(wd, legacy)
    click(wd, preview)
    wait_for('second Doctor plan preview', lambda: visible(wd, testid('doctor-fix-apply')))
    # Synthetic external edit AFTER the plan. It is not authorization for the
    # old plan to overwrite the file. The user must get a fresh scan/review.
    with work_root.open('a', encoding='utf-8') as stream:
        stream.write('# concurrent synthetic external edit\n')
    changed = hashes([work_root, inherited])
    # Native revision validation and periodic UI expiry are both intentional
    # refusal paths. If the poll already invalidated Apply, do not try to bypass
    # the disabled control; require the explicit expired notice instead.
    def stale_notice():
        return wd.read_dom(
            'const d=document.querySelector("dialog[open]");'
            'return !!d?.querySelector("[data-testid=doctor-fix-apply]")?.disabled &&'
            'd.textContent.includes("Report expired. Cancel and recheck.");'
        )
    if enabled(wd, testid('doctor-fix-apply')):
        try:
            wd.click(testid('doctor-fix-apply'))
        except RuntimeError:
            if not stale_notice():
                raise
    wait_for('stale plan visibly refused', lambda: stale_notice() or wd.read_dom(
        'return [...document.querySelectorAll(".doctor [role=alert]")].some(e=>e.textContent.trim()&&e.getBoundingClientRect().height>0);'
    ))
    check(not wd.save_enabled(), 'Stale fix plan silently became a savable draft')
    assert_hashes(changed, 'Stale Doctor plan overwrote external edit')
    assert_hashes(default_snapshot, 'Stale Work plan wrote another Profile')
    if visible(wd, testid('doctor-fix-cancel')):
        click(wd, testid('doctor-fix-cancel'))
    click(wd, 'button[title="Reload configuration"]')
    wait_clean(wd, work_root)
    click(wd, testid('doctor-scan'))
    wait_for('fresh Doctor scan result', lambda: visible(wd, testid('doctor-diagnostics')))
    open_details(wd, legacy)
    wait_for('fresh Doctor fix', lambda: enabled(wd, preview))
    click(wd, preview)
    click(wd, testid('doctor-fix-apply'))
    wait_for('accepted Doctor fix is draft only', wd.save_enabled)
    assert_hashes(changed, 'Accepting Doctor plan wrote file before explicit Save')
    click(wd, '[data-guide="save"]')
    wait_clean(wd, work_root)
    fixed = tomllib.loads(work_root.read_text(encoding='utf-8'))
    check('live_config_reload' not in fixed and fixed['general']['live_config_reload'] is False,
          'Legacy live_config_reload did not actually migrate')
    check(fixed['font']['size'] == 20 and '# concurrent synthetic external edit' in work_root.read_text(),
          'Doctor fix lost other config field/comment')
    check(digest(inherited) == changed[str(inherited)], 'Doctor fix rewrote inherited source')
    assert_hashes(default_snapshot, 'Doctor Save wrote Default/presets instead of Work')
    print('PASS Doctor read-only/cancel/stale external edit rejection, draft-only approved fix and explicit actual Save', flush=True)


def doctor_ui_state(wd):
    # Observe both the actual loaded editor import order and Doctor report.
    # The latter can fail independently of a successful disk reload.
    return wd.read_dom(
        'const imports=[...document.querySelectorAll("section.section")].find(s=>s.querySelector("h2")?.textContent.trim()==="Imports");'
        'const doctor=document.querySelector(".doctor");const scan=doctor?.querySelector("[data-testid=doctor-scan]");'
        'const report=doctor?.querySelector("[data-testid=doctor-diagnostics]");'
        'return {imports:[...(imports?.querySelectorAll(".row > code")??[])].map(e=>e.textContent.trim()),'
        'source:doctor?.querySelector(".doctor-source .mono")?.textContent.trim()??null,'
        'scanLabel:scan?.textContent.trim()??null,scanDisabled:scan?.matches(":disabled")??null,'
        'report:report?.querySelector(".notice")?.textContent.trim()??null,'
        'diagnostics:[...(report?.querySelectorAll("[data-testid=doctor-diagnostic]")??[])].map(e=>({'
        'code:e.getAttribute("data-code"),summary:e.querySelector("summary")?.textContent.trim()??null})),'
        'alerts:[...(doctor?.querySelectorAll(":scope > p[role=alert]")??[])].filter(e=>e.getBoundingClientRect().height>0).map(e=>e.textContent.trim())};'
    )


class RestoredDoctorScenarioFailure(AssertionError):
    """Missing-import scenario failed, but original Work state was verified restored."""


def doctor_missing_workflow(wd, work_root, inherited, default_snapshot, artifacts):
    # Real missing import diagnosis after external file edit, without performing
    # any repair. The synthetic Work root is returned to its valid saved state.
    prior = work_root.read_bytes()
    original_imports = tomllib.loads(prior.decode('utf-8'))['general']['import']
    original_hashes = hashes([work_root, inherited])
    check(original_imports == ['shared-base.toml'],
          'Missing-import fixture must start from its exact prior valid graph')
    check(b'"shared-base.toml"' in prior or b"'shared-base.toml'" in prior,
          'Saved Work fixture no longer has original relative import')
    if b'"shared-base.toml"' in prior:
        altered = prior.replace(b'"shared-base.toml"', b'"shared-base.toml", "intentionally-missing.toml"', 1)
    else:
        altered = prior.replace(b"'shared-base.toml'", b"'shared-base.toml', 'intentionally-missing.toml'", 1)
    missing_name = 'intentionally-missing.toml'
    missing_path = work_root.parent / missing_name
    altered_imports = original_imports + [missing_name]
    check(tomllib.loads(altered.decode('utf-8'))['general']['import'] == altered_imports
          and not missing_path.exists(), 'Missing-import fixture is not an actual unresolved import')
    failure = None
    try:
        work_root.write_bytes(altered)
        missing = hashes([work_root, inherited])
        click(wd, 'button[title="Reload configuration"]')
        # Same-root Reload can otherwise briefly look clean before React has
        # received the new graph. Prove the actual imports changed on screen.
        wait_for('editor loaded genuinely missing imported path', lambda:
                 doctor_ui_state(wd)['imports'] == altered_imports)
        wait_clean(wd, work_root)
        click(wd, testid('doctor-scan'))
        diagnostic = '[data-testid="doctor-diagnostic"][data-code="missing"]'
        def found():
            state = doctor_ui_state(wd)
            if state['alerts']:
                raise AssertionError(f'Current missing-import scan emitted error instead of report: {state}')
            return visible(wd, diagnostic)
        wait_for('actual missing-import diagnostic', found)
        open_details(wd, diagnostic)
        check(wd.read_dom(
            'const d=document.querySelector(arguments[0]);return !!d?.open&&!!d.querySelector(".doctor-severity.error")'
            '&&[...d.querySelectorAll("code")].some(c=>c.textContent.trim()===arguments[1]);',
            diagnostic, str(missing_path)
        ), 'Missing import diagnostic did not identify exact unresolved path and severity')
        check('Partial check' in (doctor_ui_state(wd)['report'] or ''),
              'Missing import must report partial configuration coverage')
        check(not wd.save_enabled() and not missing_path.exists(), 'Read-only missing diagnostic changed draft/disk')
        assert_hashes(missing, 'Missing-import scan rewrote fixture')
        assert_hashes(default_snapshot, 'Missing Work import scan changed Default')
    except Exception as error:
        failure = error
        # Capture while the actual broken fixture and its live report still
        # exist. The outer session diagnostics occur after restoration.
        stage_artifacts = artifacts / 'doctor-missing'
        stage_artifacts.mkdir(exist_ok=True)
        (stage_artifacts/'failure.txt').write_text(traceback.format_exc(), encoding='utf-8')
        try:
            (stage_artifacts/'state.json').write_text(json.dumps({
                'editor': wd.editor_state(), 'doctor': doctor_ui_state(wd),
                'diskImports': tomllib.loads(work_root.read_text(encoding='utf-8'))['general']['import'],
                'missingPathExists': missing_path.exists(),
                'hashes': hashes([work_root, inherited]),
            }, indent=2), encoding='utf-8')
        except Exception as capture_error:
            (stage_artifacts/'state-error.txt').write_text(str(capture_error), encoding='utf-8')
        wd.diagnostics(stage_artifacts)
    finally:
        work_root.write_bytes(prior)
        click(wd, 'button[title="Reload configuration"]')
        wait_for('actual original Work imports restored', lambda:
                 doctor_ui_state(wd)['imports'] == original_imports)
        wait_clean(wd, work_root)
        assert_hashes(original_hashes, 'Missing scenario cleanup did not restore exact original Work graph')
        assert_hashes(default_snapshot, 'Missing scenario cleanup changed Default/preset files')
        check(not missing_path.exists(), 'Missing scenario unexpectedly created imported file')
    if failure is not None:
        # Only this recoverable failure permits later independent scenarios;
        # cleanup/readback errors above stop the run immediately.
        raise RestoredDoctorScenarioFailure(f'Missing-import diagnosis failed; original Work restored: {failure}') from failure
    print('PASS actual missing import diagnosis, precise source/error and no write; original graph restored', flush=True)


def open_dialog_if_any(wd):
    return bool(wd.read_dom('return !!document.querySelector("dialog[open]");'))


def clone_or_export(wd, action, source_id, destination, name=None):
    profile_management(wd)
    click(wd, testid(f'profile-{action}-{source_id}'))
    if name is not None:
        wd.fill(testid('profile-name'), name)
    wd.fill(testid('profile-path'), str(destination))
    click(wd, testid('profile-confirm'))
    wait_for(f'{action} actual root', lambda: (destination/'alacritty.toml').is_file())
    wait_for(f'{action} dialog closed', lambda: not visible(wd, testid('profile-confirm')))


def remove_custom(wd, identifier):
    profile_management(wd)
    root = current_path(wd)
    click(wd, testid(f'profile-remove-{identifier}'))
    click(wd, testid('profile-confirm'))
    # One atomic read-only DOM assertion: both row removal and dialog
    # completion. No stale handle creation in the poll and no retry of
    # either physical mutation. Caller still checks exact file hashes.
    wait_for('custom unregister complete', lambda: wd.read_dom(
        'return !document.querySelector(arguments[0])&&!document.querySelector("dialog[open] [data-testid=profile-confirm]");',
        testid(f'profile-row-{identifier}')
    ))
    wait_clean(wd, root)


def profile_copy_workflow(wd, work_id, work_root, inherited, directory, default_snapshot):
    work_snapshot = hashes([work_root, inherited])
    copy_dir = directory/'independent copied profile'
    clone_or_export(wd, 'duplicate', work_id, copy_dir, 'Clone smoke')
    copy_root = copy_dir/'alacritty.toml'
    copy_value = tomllib.loads(copy_root.read_text(encoding='utf-8'))
    check(copy_value['font']['size'] == 20, 'Deep copy lost actual Work value')
    imports = copy_value['general']['import']
    check(len(imports) == 1 and not Path(imports[0]).is_absolute(), 'Duplicate retained external dependency')
    copy_import = (copy_dir / imports[0]).resolve(strict=True)
    check(copy_import.is_relative_to(copy_dir) and copy_import != inherited, 'Copied import escapes destination')
    check(tomllib.loads(copy_import.read_text(encoding='utf-8'))['env']['CI_PROFILE_SENTINEL'] == 'work',
          'Duplicate did not preserve actual unknown/non-UI environment')
    assert_hashes(work_snapshot, 'Deep copy changed Work sources')
    open_profile_selector(wd)
    copy_id = wait_for('independent clone visible', lambda: profile_id(wd, 'Clone smoke'))
    select_profile(wd, copy_id)
    wait_clean(wd, copy_root)
    nav(wd, 'Font')
    edit_font(wd, 21, 'clone exact font text/model draft')
    click(wd, '[data-guide="save"]')
    wait_clean(wd, copy_root)
    check(tomllib.loads(copy_root.read_text(encoding='utf-8'))['font']['size'] == 21,
          'Independent copy Save did not change copied root')
    assert_hashes(work_snapshot, 'Saving duplicate mutated source profile')
    select_profile(wd, work_id)
    wait_clean(wd, work_root)
    clone_hashes = hashes([copy_root, copy_import])
    remove_custom(wd, copy_id)
    assert_hashes(clone_hashes, 'Unregister removed copied files')
    print('PASS actual independent deep copy, independent Save and unregister retains exact copied files', flush=True)

    # A shared-base profile must preserve the actual original source and write
    # only its own scalar override. It is intentionally different from copying.
    shared_dir = directory/'shared overlay profile'
    clone_or_export(wd, 'shared', work_id, shared_dir, 'Shared smoke')
    shared_root = shared_dir/'alacritty.toml'
    shared_imports = tomllib.loads(shared_root.read_text(encoding='utf-8'))['general']['import']
    check(len(shared_imports) == 1 and (shared_dir/shared_imports[0]).resolve() == work_root.resolve(),
          'Shared profile did not import the exact original Work root')
    open_profile_selector(wd)
    shared_id = wait_for('shared Profile visible', lambda: profile_id(wd, 'Shared smoke'))
    select_profile(wd, shared_id)
    wait_clean(wd, shared_root)
    nav(wd, 'Font')
    wait_for('shared real source font inherited', lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.value==="20";', 'input[aria-label="Font size"]'
    ))
    edit_font(wd, 22, 'shared exact font text/model draft')
    click(wd, '[data-guide="save"]')
    wait_clean(wd, shared_root)
    check(tomllib.loads(shared_root.read_text(encoding='utf-8'))['font']['size'] == 22,
          'Shared scalar edit not serialized as owned overlay')
    assert_hashes(work_snapshot, 'Shared overlay mutated read-only source graph')
    select_profile(wd, work_id)
    wait_clean(wd, work_root)
    shared_hashes = hashes([shared_root])
    remove_custom(wd, shared_id)
    assert_hashes(shared_hashes, 'Unregister removed or changed shared overlay root')
    assert_hashes(work_snapshot, 'Unregister shared changed original source')
    print('PASS actual shared-base inheritance, own overlay Save, original source and unregister-retained root', flush=True)

    package = directory/'portable fixture'
    clone_or_export(wd, 'export', work_id, package)
    manifest = json.loads((package/'profile.json').read_text(encoding='utf-8'))
    check(not manifest['launchSettings']['env'], 'Portable default exported launch env keys/values')
    for file in package.glob('*.toml'):
        check('env' not in tomllib.loads(file.read_text(encoding='utf-8')),
              'Portable default retained config env table')
    for file in package.glob('*'):
        check(b'CI_PROFILE_SENTINEL' not in file.read_bytes() and b'CI_PROFILE_LAUNCH_MARKER' not in file.read_bytes(),
              'Portable default retained a synthetic config/launch environment marker')
    package_snapshot = hashes(list(package.glob('*')))
    profile_management(wd)
    click(wd, testid('profile-import'))
    destination = directory/'imported portable fixture'
    wd.fill(testid('profile-name'), 'Imported smoke')
    wd.fill(testid('profile-import-source'), str(package))
    wd.fill(testid('profile-path'), str(destination))
    click(wd, testid('profile-confirm'))
    wait_for('portable import creates actual independent root', lambda: (destination/'alacritty.toml').is_file())
    wait_for('import closes confirmation', lambda: not visible(wd, testid('profile-confirm')))
    check(current_path(wd) == str(work_root), 'Import unexpectedly activated a different profile')
    assert_hashes(package_snapshot, 'Import modified portable source package')
    open_profile_selector(wd)
    imported_id = wait_for('imported profile registered', lambda: profile_id(wd, 'Imported smoke'))
    imported_root = destination/'alacritty.toml'
    imported_value = tomllib.loads(imported_root.read_text(encoding='utf-8'))
    check(imported_value['font']['size'] == 20, 'Portable import lost actual saved Work font')
    for file in destination.glob('*.toml'):
        check('env' not in tomllib.loads(file.read_text(encoding='utf-8')),
              'Portable import reintroduced excluded TOML environment')
    select_profile(wd, imported_id)
    wait_clean(wd, imported_root)
    profile_management(wd)
    click(wd, testid(f'profile-settings-{imported_id}'))
    check(not visible(wd, testid('profile-env')), 'Imported environment values were unexpectedly exposed by default')
    click(wd, testid('profile-env-reveal'))
    check(json.loads(wd.read_dom('return document.querySelector(arguments[0])?.value;', testid('profile-env'))) == {},
          'Imported Profile launch settings restored excluded environment')
    click_text(wd, 'Cancel', dialog=True)
    select_profile(wd, work_id)
    wait_clean(wd, work_root)
    imported_hashes = hashes(sorted(destination.glob('*.toml')))
    remove_custom(wd, imported_id)
    assert_hashes(imported_hashes, 'Unregister removed or changed imported portable files')
    assert_hashes(work_snapshot, 'Portable operations changed original Work')
    assert_hashes(default_snapshot, 'Portable/copy/shared operations changed Default')
    print('PASS actual deep copy/independent save, shared scalar overlay, portable default env exclusion/import; sources unchanged', flush=True)


def default_workflow(wd, work_id, work_root, inherited, default_root, default_snapshot):
    # Remove a clean custom registration, never its external files. Default is
    # still present even if every custom profile is unregistered.
    work_snapshot = hashes([work_root, inherited])
    select_profile(wd, 'system-default')
    wait_clean(wd, default_root)
    profile_management(wd)
    for control in ('remove', 'rename', 'relocate'):
        check(not present(wd, testid(f'profile-{control}-system-default')),
              f'Default exposed destructive/rename/rebind control: {control}')
    remove_custom(wd, work_id)
    assert_hashes(work_snapshot, 'Unregister deleted/modified a user-owned config')
    assert_hashes(default_snapshot, 'Unregister modified Default or preset files')
    open_profile_selector(wd)
    check(not present(wd, testid(f'profile-option-{work_id}')), 'Unregistered Profile remains in selector')
    select_profile(wd, 'system-default')
    wait_clean(wd, default_root)
    # Remove only the synthetic fixture's original root via rename, leave both
    # inherited files and presets intact. Select Default again; no auto-create.
    check(not any(os.path.lexists(f'/etc/alacritty/alacritty.{suffix}') for suffix in ('toml', 'yml')),
          'No-file Default fixture blocked by existing real /etc/alacritty system configuration')
    hidden = default_root.with_name('fixture-original.toml')
    default_root.rename(hidden)
    try:
        select_profile(wd, 'system-default')
        wait_for('built-in Default state', lambda: visible(wd, testid('profile-default-create')))
        check(not default_root.exists(), 'Default discovery silently created a config file')
        check(not wd.save_enabled(), 'No-file Default gave user an invalid Save button')
        check(wd.editor_state()['label'] == 'Built-in defaults' and not current_path(wd),
              'No-file Default did not accurately identify built-in state')
        nav(wd, 'Themes')
        check(visible(wd, testid('auto-follow')) and not enabled(wd, testid('auto-follow')),
              'No-file Default incorrectly permits managed automatic theme setup')
        check(not default_root.exists(), 'Browsing built-in settings automatically created a config')
        nav(wd, 'Configuration')
        click(wd, testid('profile-default-create'))
        wait_for('explicit Default creation confirmation', lambda: visible(wd, testid('profile-confirm')))
        check(not default_root.exists(), 'Opening Default creation review wrote a file')
        click(wd, testid('profile-confirm'))
        wait_for('Default creation committed', default_root.is_file)
        wait_clean(wd, default_root)
        tomllib.loads(default_root.read_text(encoding='utf-8'))
        check(digest(hidden) == default_snapshot[str(default_root)], 'Explicit Default creation modified old root')
        assert_hashes({p: h for p, h in default_snapshot.items() if p != str(default_root)},
                      'Default create touched original imports or presets')
    finally:
        # Temp fixture only; restore the original to keep the baseline test
        # environment stable even if the assertion above fails.
        if default_root.exists():
            default_root.unlink()
        hidden.rename(default_root)
    click(wd, 'button[title="Reload configuration"]')
    wait_clean(wd, default_root)
    assert_hashes(default_snapshot, 'Restoring original synthetic Default changed fixture files')
    print('PASS Default retained; custom unregister leaves files; virtual Default does not write until explicit create', flush=True)


def exact_mounts(mountinfo, path):
    """Read only the mount records whose decoded mountpoint is exactly path."""
    def unescape(value):
        return re.sub(r'\\([0-7]{3})', lambda match: chr(int(match.group(1), 8)), value)
    matches = []
    for line in mountinfo.splitlines():
        left, separator, right = line.partition(' - ')
        before, after = left.split(), right.split()
        if separator and len(before) >= 5 and len(after) >= 3 and unescape(before[4]) == str(path):
            matches.append((after[0], unescape(after[1]), after[2]))
    return matches


class PrivatePortal:
    """Real portal provider isolated from host settings, shared with test app."""
    def __init__(self, env):
        self.env = env
        self.process = None

    def start(self):
        for command in ('dbus-run-session', 'gdbus', 'gsettings'):
            check(shutil.which(command), f'{command} required for real isolated portal test')
        self.env.pop('DBUS_SESSION_BUS_ADDRESS', None)
        self.env.pop('GSETTINGS_BACKEND', None)
        self.env.pop('DCONF_PROFILE', None)
        self.env['XDG_CURRENT_DESKTOP'] = 'GNOME'
        self.env['XDG_SESSION_TYPE'] = 'x11'
        # Explicit GTK backend in the fixture's own config home; the CI
        # runner does not have a real GNOME desktop session.
        portal_config = Path(self.env['XDG_CONFIG_HOME']) / 'xdg-desktop-portal' / 'portals.conf'
        portal_config.parent.mkdir(parents=True, exist_ok=True)
        backend_preferences='[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.Settings=gtk\n'
        portal_config.write_text(backend_preferences, encoding='utf-8')
        portal_config.with_name('gnome-portals.conf').write_text(backend_preferences, encoding='utf-8')
        self.process = subprocess.Popen(
            ['dbus-run-session', '--', 'sh', '-c', 'printf "%s\\n" "$DBUS_SESSION_BUS_ADDRESS"; exec sleep 3600'],
            env=self.env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, start_new_session=True,
        )
        ready, _, _ = select.select([self.process.stdout], [], [], 10)
        check(ready, 'Private D-Bus session did not return address')
        address = self.process.stdout.readline().strip()
        check(address.startswith('unix:'), 'Private D-Bus address is not a Unix endpoint')
        self.env['DBUS_SESSION_BUS_ADDRESS'] = address
        self.set_appearance('dark')

    def _document_mount(self):
        runtime = Path(self.env['XDG_RUNTIME_DIR'])
        home = Path(self.env['HOME'])
        root = runtime.parent
        # This test's private tempfile uses sibling HOME/runtime dirs. Never
        # unmount a caller's real runtime or follow an arbitrary symlink.
        check(runtime.is_absolute() and runtime.name == 'runtime' and home.parent == root
              and home.name == 'home' and root.name.startswith('alacritty-ui-')
              and root.parent.resolve(strict=True) == Path('/tmp').resolve(strict=True)
              and not root.is_symlink() and not runtime.is_symlink()
              and root.stat().st_uid == os.getuid() and runtime.stat().st_uid == os.getuid(),
              'Refusing document-portal cleanup outside the exact private smoke fixture')
        doc = runtime/'doc'
        def mounted():
            return exact_mounts(Path('/proc/self/mountinfo').read_text(encoding='utf-8'), doc)
        return doc, mounted

    def _unmount_documents(self):
        doc, mounted = self._document_mount()
        before = mounted()
        if not before:
            return
        # The private document portal can outlive the bus long enough to
        # leave a disconnected FUSE mount (R3 Errno 103 in tempfile cleanup).
        # Only the known portal mount at the exact synthetic doc pathname
        # may be detached. No sudo, recursive unmount or host cleanup.
        def verify(records):
            check(len(records) == 1 and records[0][0] == 'fuse.portal'
                  and records[0][1] == 'portal',
                  'Refusing to unmount an unexpected filesystem at private doc path')
            owners = [option for option in records[0][2].split(',') if option.startswith('user_id=')]
            check(not owners or owners == [f'user_id={os.getuid()}'],
                  'Refusing to unmount a portal owned by another user')
        verify(before)
        tool = shutil.which('fusermount3') or shutil.which('fusermount')
        check(tool, 'Install fuse3 to clean up the fixture-private document portal')
        last_error = ''
        for extra in ([], ['-z']):
            records = mounted()
            if not records:
                return
            verify(records)
            result = subprocess.run([tool, '-u', *extra, str(doc)], env=self.env,
                                    capture_output=True, text=True, timeout=8)
            last_error = result.stderr[:512]
            if result.returncode == 0:
                try:
                    wait_for('private document FUSE unmounted', lambda: not mounted(), timeout=3)
                    return
                except TimeoutError:
                    pass
        check(not mounted(), f'Could not detach the exact private document portal: {last_error}')

    def close(self):
        if self.process is None:
            return
        try:
            # Prefer graceful detach while the owning service still answers.
            self._unmount_documents()
        except (OSError, AssertionError, subprocess.TimeoutExpired) as error:
            print(f'Private portal pre-stop cleanup: {error}; retry after stopping isolated bus', flush=True)
        finally:
            stop_process(self.process)
        # Confirm no private FUSE remains, including a disconnected mount.
        # Do not mark successful cleanup unless actually absent.
        self._unmount_documents()

    def read_appearance(self):
        result = subprocess.run([
            'gdbus', 'call', '--session', '--dest', 'org.freedesktop.portal.Desktop',
            '--object-path', '/org/freedesktop/portal/desktop',
            '--method', 'org.freedesktop.portal.Settings.Read', 'org.freedesktop.appearance', 'color-scheme',
        ], env=self.env, capture_output=True, text=True, timeout=12)
        if result.returncode != 0:
            return None
        match = re.search(r'uint32\s+(\d+)', result.stdout)
        return {'1': 'dark', '2': 'light'}.get(match.group(1)) if match else None

    def set_appearance(self, appearance):
        check(self.process is not None and self.process.poll() is None,
              'Refusing settings write without live fixture-private bus')
        check(appearance in ('light', 'dark'), 'Unknown system theme')
        result = subprocess.run([
            'gsettings', 'set', 'org.gnome.desktop.interface', 'color-scheme', f'prefer-{appearance}'
        ], env=self.env, capture_output=True, text=True, timeout=10)
        check(result.returncode == 0, f'Fixture desktop scheme could not be set: {result.stderr[:512]}')
        wait_for(f'real portal reports {appearance}', lambda: self.read_appearance() == appearance, timeout=30)


def native_select(wd, selector, value):
    wait_for(selector, lambda: enabled(wd, selector))
    check(wd.read_dom(
        'return [...document.querySelector(arguments[0]).options].some(o=>o.value===arguments[1]);',
        selector, str(value)
    ), f'Actual selector {selector} does not contain theme fixture {value}')
    # W3C WebDriver click on an actual option triggers the native select's real
    # change event. JavaScript is only used above and below to assert selection.
    wd.click(f'{selector} option[value={json.dumps(str(value))}]')
    wait_for(f'{selector} selected', lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.value===arguments[1];', selector, str(value)
    ))


def primary_bg(path):
    return color(tomllib.loads(path.read_text(encoding='utf-8'))['colors']['primary']['background'])


def color(value):
    # Both #RRGGBB and Alacritty's accepted 0xRRGGBB representations mean the
    # same color. Refuse unknown formats rather than silently dropping assertion.
    if isinstance(value, dict) and set(value) == {'r', 'g', 'b'}:
        check(all(type(value[k]) is int and 0 <= value[k] <= 255 for k in ('r', 'g', 'b')),
              f'Invalid RGB object: {value!r}')
        return ''.join(f'{value[k]:02x}' for k in ('r', 'g', 'b'))
    check(isinstance(value, str) and re.fullmatch(r'(?:#|0x)?[0-9a-fA-F]{6}', value),
          f'Unexpected color representation: {value!r}')
    return value.lower().lstrip('#').removeprefix('0x')


def find_active(root):
    value = tomllib.loads(root.read_text(encoding='utf-8'))
    imports = value.get('import', value.get('general', {}).get('import', []))
    found = [(root.parent / entry).resolve() for entry in imports if Path(entry).name == 'active.toml']
    return found[0] if len(found) == 1 and found[0].is_file() else None


def file_state(path):
    info = path.stat()
    return {'hash': digest(path), 'device': info.st_dev, 'inode': info.st_ino,
            'permissions': stat.S_IMODE(info.st_mode), 'mtimeNs': info.st_mtime_ns,
            'ctimeNs': info.st_ctime_ns}


def assert_root_policy(before, after, changed_active):
    for field in ('hash', 'device', 'inode', 'permissions'):
        check(before[field] == after[field], f'OS event changed root {field}')
    if changed_active:
        check(before['mtimeNs'] != after['mtimeNs'], 'Changed active slot did not send authorized root metadata notification')
    else:
        check(before == after, 'Non-active/idle/paused operation unexpectedly changed root metadata')


class RuntimeProbe:
    """Dual read-only actual IPC, using a proven existing fixture child window ID."""
    def __init__(self, executable, env, terminal, socket_path, artifacts):
        self.executable = executable
        self.env = env
        self.terminal = terminal
        self.socket_path = socket_path
        self.artifacts = artifacts
        self.window_id = wait_for('actual fixture child window ID and socket', self._actual_window_id, timeout=15)

    def _actual_window_id(self):
        require_terminal_alive(self.terminal, 'reading actual synthetic window ID', self.artifacts)
        proc = Path('/proc') / str(self.terminal.pid)
        try:
            if (proc/'exe').resolve(strict=True) != self.executable.resolve(strict=True):
                return None
            own = (proc/'environ').read_bytes().split(b'\0')
            if f"HOME={self.env['HOME']}".encode() not in own or f"XDG_RUNTIME_DIR={self.env['XDG_RUNTIME_DIR']}".encode() not in own:
                return None
            children = set()
            for entry in (proc/'task').glob('*/children'):
                children.update(entry.read_text().split())
            for child in children:
                child_path = Path('/proc') / child
                if (child_path/'exe').resolve(strict=True) != Path('/bin/sleep').resolve(strict=True):
                    continue
                values = (child_path/'environ').read_bytes().split(b'\0')
                if (f"HOME={self.env['HOME']}".encode() not in values
                        or f"ALACRITTY_SOCKET={self.socket_path}".encode() not in values
                        or b'CI_SMOKE_MARKER=kept' not in values):
                    continue
                item = next((v for v in values if v.startswith(b'ALACRITTY_WINDOW_ID=')), None)
                if item:
                    raw = item.split(b'=', 1)[1].decode('ascii')
                    if raw.isdigit() and 0 < int(raw) < 2**63:
                        return raw
        except (FileNotFoundError, ProcessLookupError, UnicodeError):
            return None
        return None

    def _summary(self, target):
        try:
            actual = query_real_runtime(self.executable, self.socket_path, self.env, target)
            return {'background': color(actual['colors']['primary']['background']),
                    'imports': actual.get('general', {}).get('import'),
                    'liveReload': actual.get('general', {}).get('live_config_reload'),
                    'fontSize': actual.get('font', {}).get('size'),
                    'windowTitle': actual.get('window', {}).get('identity', {}).get('title')}
        except (AssertionError, OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
            return {'error': f'{type(error).__name__}: {str(error)[:512]}'}

    def sample(self):
        require_terminal_alive(self.terminal, 'reading actual runtime colors', self.artifacts)
        return {'pid': self.terminal.pid, 'windowId': self.window_id,
                'global': self._summary('-1'), 'window': self._summary(self.window_id)}

    def _record(self, phase, root, active, observed, expected=None, matched=None):
        entry = {'phase': phase, 'time': time.time(), 'runtime': observed,
                 'root': file_state(root), 'active': file_state(active) if active and active.exists() else None,
                 'expected': expected, 'matched': matched}
        with (self.artifacts/'runtime-auto.jsonl').open('a', encoding='utf-8') as file:
            file.write(json.dumps(entry, ensure_ascii=False)+'\n')

    def record(self, phase, root, active=None):
        observed = self.sample()
        self._record(phase, root, active, observed)
        return observed

    def wait(self, phase, root, active, background, timeout=30):
        expected_imports = tomllib.loads(root.read_text(encoding='utf-8')).get('general', {}).get('import', [])
        expected = {'background': background, 'imports': expected_imports,
                    'liveReload': True, 'fontSize': 15.5, 'windowTitle': 'Native smoke fixture'}
        last = None
        def ready():
            nonlocal last
            last = self.sample()
            return last['global'] == expected and last['window'] == expected
        try:
            wait_for(phase, ready, timeout=timeout)
        except TimeoutError as error:
            self._record(phase, root, active, last, expected, False)
            raise AssertionError(f'{error}; expected actual global and fixture window: {expected}; last observation: {last}') from error
        self._record(phase, root, active, last, expected, True)
        return last


def auto_workflow(wd, root, default_snapshot, app, portal, executable, socket_path, env,
                  terminal, artifacts, reload_policy):
    """AUTO01 always; native portal and real terminal transitions only on private bus."""
    nav(wd, 'Themes')
    wait_for('manual color policy shown', lambda: visible(wd, testid('auto-manual')))
    check(wd.read_dom('return document.querySelector(arguments[0])?.getAttribute("aria-pressed")==="true";',
                      testid('auto-manual')), 'Automatic terminal colors enabled on first use')
    check(not wd.save_enabled(), 'Default/manual policy unexpectedly dirtied the workspace')
    # App appearance is deliberately not Alacritty/system appearance.
    appearance = 'button[aria-label="Switch to dark appearance"]'
    if not visible(wd, appearance):
        appearance = 'button[aria-label="Switch to light appearance"]'
    click(wd, appearance)
    check(not wd.save_enabled(), 'App appearance toggle activated terminal Save')
    assert_hashes(default_snapshot, 'App appearance toggle modified terminal files')
    click(wd, 'button[aria-label="Switch to dark appearance"],button[aria-label="Switch to light appearance"]')
    check(not wd.save_enabled(), 'App appearance restore dirtied configuration')
    assert_hashes(default_snapshot, 'Default manual policy wrote files')
    print('PASS manual/default automatic theme policy independent of app appearance', flush=True)
    evidence = ['AUTO01 manual policy, app appearance no-write']
    if portal is None:
        # There may be a real portal in an existing local session. Deliberately
        # do not mutate any settings unless private isolation was established.
        print('NOT RUN AUTO04/AUTO07 OS transitions: --require-system-appearance not supplied', flush=True)
        return evidence

    check(reload_policy == 'metadata-notification', 'Approved root metadata policy must be explicit')
    probe = RuntimeProbe(executable, env, terminal, socket_path, artifacts)
    probe.record('pre-enable original actual terminal', root)
    original_root_text = root.read_text(encoding='utf-8')
    original_root = tomllib.loads(original_root_text)
    wait_for('app reports real private portal Dark', lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.textContent.trim()==="Dark";',
        testid('auto-system-status')
    ))
    light = app.parent / 'themes' / 'github_light.toml'
    dark = app.parent / 'themes' / 'tokyo_night.toml'
    check(light.is_file() and dark.is_file(), 'Two pinned actual preset fixtures required')
    expected = {'light': primary_bg(light), 'dark': primary_bg(dark)}
    check(expected['light'] != expected['dark'], 'Chosen themes have indistinguishable background')
    click(wd, testid('auto-follow'))
    opt_in = testid('auto-root-metadata-reload')
    wait_for('optional metadata notification offered', lambda: visible(wd, opt_in))
    check(wd.read_dom('return document.querySelector(arguments[0])?.checked===false;',opt_in),
          'Root metadata notification should default OFF')
    click(wd, opt_in)
    wait_for('explicit metadata notification consent checked', lambda: wd.read_dom(
        'return document.querySelector(arguments[0])?.checked===true;',opt_in))
    native_select(wd, testid('auto-light'), light)
    native_select(wd, testid('auto-dark'), dark)
    wait_for('two-slot draft enables Save', wd.save_enabled)
    assert_hashes(default_snapshot, 'Selecting auto slots wrote actual files before Save')
    click(wd, '[data-guide="save"]')
    wait_for('first auto authorization review', lambda: visible(wd, testid('auto-confirm')))
    check(wd.read_dom('const d=document.querySelector("dialog.auto-review[open]");return !!d&&d.textContent.includes("You explicitly selected compatibility reload")&&d.textContent.includes("modification timestamp")&&d.textContent.includes("External file watchers");'),
          'Authorization review did not disclose timestamp-only root notification and watcher effects')
    assert_hashes(default_snapshot, 'Auto plan creation wrote actual files')
    click(wd, testid('auto-cancel'))
    wait_for('auto plan canceled', lambda: not visible(wd, testid('auto-confirm')))
    assert_hashes(default_snapshot, 'Canceling auto plan wrote actual files')
    wait_for('auto slot draft retained after review cancellation', wd.save_enabled)
    click(wd, '[data-guide="save"]')
    click(wd, testid('auto-confirm'))
    active = wait_for('real managed active file imported', lambda: find_active(root))
    wait_clean(wd, root)
    wait_for('explicit compatibility permission shown for managed profile', lambda: 'Compatibility reload authorized' in wd.text())
    other_snapshot = {p: h for p, h in default_snapshot.items() if p != str(root)}
    assert_hashes(other_snapshot, 'Auto enable modified original preset/import files')
    # Initial dark equals the pre-enable palette. Prove actual managed import,
    # not just unchanged color, using both real global and exact window IPC.
    probe.record('post-enable original actual terminal', root, active)
    root_enabled = digest(root)
    slots = {mode: active.parent/f'{mode}.toml' for mode in ('light','dark')}
    slot_state = {mode: file_state(path) for mode,path in slots.items()}
    wait_for('initial OS dark color written', lambda: primary_bg(active) == expected['dark'])
    check(active.read_bytes() == slots['dark'].read_bytes(), 'Initial active file does not equal exact Dark slot')
    probe.wait('initial actual managed dark import and window', root, active, expected['dark'])
    same_pid = terminal.pid
    for index in range(10):
        mode = 'light' if index % 2 == 0 else 'dark'
        before_root = file_state(root)
        portal.set_appearance(mode)
        wait_for(f'actual managed active {mode} {index+1}/10', lambda:
                 primary_bg(active) == expected[mode], timeout=30)
        probe.wait(f'actual Alacritty terminal {mode} {index+1}/10', root, active, expected[mode])
        check(terminal.pid == same_pid and terminal.poll() is None, 'Terminal restarted during actual system transitions')
        assert_root_policy(before_root, file_state(root), True)
        check(digest(root) == root_enabled, 'OS event rewrote root rather than only managed active bytes')
        check(active.read_bytes() == slots[mode].read_bytes(), 'Managed active bytes do not match selected slot exactly')
        check({m: file_state(p) for m,p in slots.items()} == slot_state, 'OS event modified slot snapshots')
        assert_hashes(other_snapshot, f'OS event {index+1}/10 changed original preset/import files')
    # Real same-value system setting must not trigger any periodic rewrite. Do
    # not claim a duplicate signal was emitted by the portal, merely no rewrite.
    before = file_state(active)
    before_root = file_state(root)
    portal.set_appearance('dark')
    time.sleep(2)
    check(file_state(active) == before, 'Idle identical OS appearance rewrote managed active')
    assert_root_policy(before_root, file_state(root), False)
    evidence.append('AUTO02/03 explicit review, actual active import and original hashes')
    evidence.append('AUTO04 ten actual private portal transitions on same process, global and exact window IPC, opted-in root metadata only')
    print('PASS 10 genuine portal transitions, same actual terminal process/window and root bytes/inode/permissions unchanged', flush=True)

    # Saving a non-active slot is a real transaction but must not rewrite the
    # active (dark) import. The next actual OS light event uses the new palette.
    alternate = app.parent/'themes'/'solarized_light.toml'
    alternate_bg = primary_bg(alternate)
    check(alternate_bg != expected['light'], 'Alternate non-active test palette not distinct')
    before = file_state(active)
    before_root = file_state(root)
    native_select(wd, testid('auto-light'), alternate)
    wait_for('non-active slot draft available', wd.save_enabled)
    click(wd, '[data-guide="save"]')
    click(wd, testid('auto-confirm'))
    wait_clean(wd, root)
    check(file_state(active) == before, 'Saving a non-active palette rewrote managed active file')
    assert_root_policy(before_root, file_state(root), False)
    check(digest(root) == root_enabled, 'Saving a non-active palette rewrote root')
    assert_hashes(other_snapshot, 'Saving a non-active palette touched original/preset files')
    expected['light'] = alternate_bg
    click(wd, testid('auto-pause'))
    paused = file_state(active)
    before_root = file_state(root)
    portal.set_appearance('light')
    time.sleep(2)
    check(file_state(active) == paused, 'Paused policy wrote managed active')
    assert_root_policy(before_root, file_state(root), False)
    click(wd, testid('auto-resume'))
    wait_for('resume applies latest actual system signal', lambda: primary_bg(active) == expected['light'])
    probe.wait('actual resumed window Light', root, active, expected['light'])
    assert_root_policy(before_root, file_state(root), True)
    nav(wd, 'Font')
    edit_font(wd, 14, 'automatic-theme actual text/model draft remains dirty')
    paused = file_state(active)
    before_root = file_state(root)
    portal.set_appearance('dark')
    time.sleep(2)
    check(file_state(active) == paused, 'OS event wrote while local editor draft was dirty')
    assert_root_policy(before_root, file_state(root), False)
    check(wd.save_enabled(), 'OS event discarded pending editor draft')
    click(wd, 'button[title="Reload configuration"]')
    wait_for('dirty reload guard', lambda: wd.editor_state()['dialogOpen'])
    click_text(wd, 'Discard', dialog=True)
    wait_clean(wd, root)
    wait_for('discard/resume applies latest system event', lambda: primary_bg(active) == expected['dark'])
    probe.wait('actual discarded draft now resumes Dark', root, active, expected['dark'])
    assert_root_policy(before_root, file_state(root), True)
    check(digest(root) == root_enabled, 'Dirty edit/discard rewrote root')
    assert_hashes(other_snapshot, 'Dirty/resume touched original import or preset')
    evidence.append('AUTO07 dirty/pause and discard applies latest pending OS event')
    nav(wd, 'Themes')
    click(wd, testid('auto-manual'))
    click(wd, testid('auto-restore'))
    wait_for('disable review Save available', wd.save_enabled)
    click(wd, '[data-guide="save"]')
    click(wd, testid('auto-confirm'))
    wait_clean(wd, root)
    check(find_active(root) is None, 'Disabling/restoring did not remove managed import')
    # The root's managed import was intentionally edited; TOML formatting of
    # that item may change. Compare the exact original ordered import values
    # and all other semantic fields/comments, and the original source hashes.
    restored = root.read_text(encoding='utf-8')
    check(tomllib.loads(restored) == original_root and '# CI-only isolated root comment' in restored,
          'Restore-original lost original import order or non-target fields/comment')
    assert_hashes(other_snapshot, 'Restore-original wrote original import/preset files')
    default_snapshot[str(root)] = digest(root)
    probe.wait('actual window restored original imported palette', root, None, primary_bg(dark))
    disabled_root = file_state(root)
    disabled_active = file_state(active) if active.is_file() else None
    portal.set_appearance('light')
    time.sleep(2)
    check(file_state(root) == disabled_root, 'Disabled policy still writes root on OS event')
    if disabled_active is not None:
        check(file_state(active) == disabled_active, 'Disabled policy still rewrites managed file')
    assert_hashes(default_snapshot, 'Disabled policy modified original files')
    evidence.append('AUTO09 disable restore-original and stopped policy')
    return evidence


def run_v13(wd, directory, root, saved_hashes, app, portal, executable, socket_path, env,
            terminal, artifacts, reload_policy):
    evidence = auto_workflow(wd, root, saved_hashes, app, portal, executable, socket_path, env,
                             terminal, artifacts, reload_policy)
    work_id, work_root, inherited = profile_workflow(wd, directory, root, saved_hashes)
    profile_launch_workflow(wd, work_id, work_root, inherited, root, executable, env, saved_hashes)
    doctor_workflow(wd, work_id, work_root, inherited, saved_hashes)
    missing_failure = None
    failures = []
    try:
        doctor_missing_workflow(wd, work_root, inherited, saved_hashes, artifacts)
    except RestoredDoctorScenarioFailure as error:
        missing_failure = error
        failures.append({'scenario': 'doctor-missing', 'error': str(error)})
        (artifacts/'scenario-failures.json').write_text(json.dumps(failures, indent=2), encoding='utf-8')
        print(f'FAIL Doctor missing import; original fixture restored, continuing independent Profiles checks: {error}', flush=True)
    # Only continue after doctor_missing_workflow's exact root hash, displayed
    # imports and clean-scoped readback succeeded. No failed diagnosis can
    # yield a passing run, even if the independent Profiles checks later pass.
    try:
        profile_copy_workflow(wd, work_id, work_root, inherited, directory, saved_hashes)
        default_workflow(wd, work_id, work_root, inherited, root, saved_hashes)
    except Exception as error:
        failures.append({'scenario': 'remaining-profiles', 'error': str(error)})
        (artifacts/'scenario-failures.json').write_text(json.dumps(failures, indent=2), encoding='utf-8')
        raise
    if missing_failure is not None:
        raise missing_failure
    evidence += [
        'PRF01/02/05 actual Default/protected registration and explicit create; custom unregister non-destructive',
        'PRF06/07 actual dirty switch Cancel/Discard/Save and scope-isolated hash checks',
        'PRF08/09/10 actual Default and Work native launch, exact actual/reviewed argv, IPC/cwd/env and dirty Launch saved',
        'PRF03/04/11 actual deep copy, independent scalar save, shared overlay and portable default env exclusion/import',
        'DC05/07/08 actual missing import, read-only scan, plan cancel, external stale plan refusal, draft-only fix + explicit Save',
    ]
    return evidence
