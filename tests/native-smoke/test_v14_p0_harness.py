"""Fast standard-library checks of v1.4 fixture evidence helpers (not GUI)."""
from collections import Counter
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import MagicMock, patch
from urllib.error import HTTPError

from linux_smoke import WebDriver
from v13_smoke import wait_clean

from v14_p0_smoke import component, is_descendant, process_stat, rgb_tuple, samples_matching, verify_private_preview_search


class FixtureHelpers(unittest.TestCase):
    def test_x11_color_component_8bit_and_565(self):
        self.assertEqual(component(0xA95F25, 0xFF0000), 0xA9)
        self.assertEqual(component(0xA95F25, 0x00FF00), 0x5F)
        self.assertEqual(component(0xA95F25, 0x0000FF), 0x25)
        self.assertEqual(component(0xF800, 0xF800), 255)
        self.assertEqual(component(0x07E0, 0x07E0), 255)
        self.assertEqual(component(0x001F, 0x001F), 255)
        with self.assertRaises(AssertionError):
            component(0, 0)

    def test_color_evidence_discriminates_distinct_sources(self):
        counts = Counter({(40, 64, 89): 500,
                          (42, 64, 91): 5,
                          (169, 95, 37): 20,
                          (255, 0, 0): 8})
        self.assertEqual(rgb_tuple("#284059"), (40, 64, 89))
        self.assertEqual(samples_matching(counts, "#284059"), 505)
        self.assertEqual(samples_matching(counts, "#A95F25"), 20)
        self.assertEqual(samples_matching(counts, "#284059", tolerance=0), 500)
        with self.assertRaises(ValueError):
            rgb_tuple("#ZZZ000")

    def test_private_search_path_rejects_unexpected_executable_and_aliases(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            folder = root / "alacritty-preview-fixture"
            folder.mkdir(mode=0o700)
            for name in ("preview.toml", "sample", "alive", "ready"):
                entry = folder / name
                entry.write_text(name)
                entry.chmod(0o700 if name == "sample" else 0o600)
            initial = folder.lstat()
            self.assertEqual(verify_private_preview_search(folder, root, initial, 42),
                             os.fsencode(folder))
            log = folder / "Alacritty-42.log"
            log.touch(mode=0o600)
            self.assertEqual(verify_private_preview_search(folder, root, initial, 42), os.fsencode(folder))
            log.unlink()
            unexpected = folder / "xdg-open"
            unexpected.touch(mode=0o700)
            with self.assertRaisesRegex(AssertionError, "Unexpected scratch resource"):
                verify_private_preview_search(folder, root, initial, 42)
            unexpected.unlink()
            (folder / "ready").unlink()
            (folder / "ready").symlink_to(folder / "alive")
            with self.assertRaisesRegex(AssertionError, "unaliased"):
                verify_private_preview_search(folder, root, initial, 42)
            (folder / "ready").unlink()
            os.link(folder / "alive", folder / "ready")
            with self.assertRaisesRegex(AssertionError, "unaliased"):
                verify_private_preview_search(folder, root, initial, 42)
            (folder / "ready").unlink()
            (folder / "ready").touch(mode=0o700)
            with self.assertRaisesRegex(AssertionError, "Unexpected executable"):
                verify_private_preview_search(folder, root, initial, 42)

    def test_webdriver_successful_dom_error_field_is_not_protocol_error(self):
        wd = WebDriver(1234)
        wd.session_id = "fixture"
        value = {"label": "Unsaved", "error": "Preview source changed", "reloadDisabled": True}
        wd.opener = MagicMock()
        wd.opener.open.return_value = io.BytesIO(json.dumps({"value": value}).encode())
        self.assertEqual(wd.editor_state(), value)
        wd.opener.open.return_value = io.BytesIO(b'{"value":null}')
        self.assertIsNone(wd.command("POST", "/element/fixture/click", {}))

    def test_webdriver_actual_http_error_and_malformed_response_remain_failures(self):
        wd = WebDriver(1234)
        wd.session_id = "fixture"
        wd.opener = MagicMock()
        wd.opener.open.side_effect = HTTPError(
            wd.url, 400, "Bad Request", {}, io.BytesIO(
                b'{"value":{"error":"element not interactable","message":"hidden"}}'))
        with self.assertRaisesRegex(RuntimeError, "HTTP 400.*element not interactable"):
            wd.command("POST", "/element/fixture/click", {})
        wd.opener.open.side_effect = None
        wd.opener.open.return_value = io.BytesIO(b'{"unexpected":true}')
        with self.assertRaisesRegex(RuntimeError, "missing response value"):
            wd.editor_state()

    def test_clean_workspace_requires_actual_path_and_no_active_errors(self):
        wd = MagicMock()
        state = {"saveDisabled": True, "dialogOpen": False, "error": None,
                 "activeErrors": [], "closedDialogErrors": ["Previously rejected stale review"],
                 "reloadDisabled": False, "label": "Saved", "rootPath": "/fixture/root.toml"}

        def single_poll(_description, condition):
            if not condition():
                raise TimeoutError("fixture state not clean")
        with patch("v13_smoke.wait_for", side_effect=single_poll):
            wd.editor_state.return_value = state
            wait_clean(wd, Path("/fixture/root.toml"))
            for bad in ({"rootPath": "/fixture/wrong.toml"}, {"saveDisabled": False},
                        {"reloadDisabled": True}, {"dialogOpen": True}, {"label": "Unsaved"},
                        {"error": "Global error", "activeErrors": ["Global error"]},
                        {"error": None, "activeErrors": ["Active error"]}):
                wd.editor_state.return_value = {**state, **bad}
                with self.assertRaisesRegex(TimeoutError, "last actual DOM state"):
                    wait_clean(wd, Path("/fixture/root.toml"))

    def test_proc_identity_own_parent_chain_read_only(self):
        info = process_stat(os.getpid())
        self.assertIsNotNone(info)
        state, parent, start_ticks = info
        self.assertNotEqual(state, "Z")
        self.assertEqual(parent, os.getppid())
        self.assertGreater(start_ticks, 0)
        self.assertTrue(is_descendant(os.getpid(), os.getpid()))
        self.assertTrue(is_descendant(os.getpid(), os.getppid()))
        self.assertFalse(is_descendant(os.getpid(), 2**31 - 1))
        self.assertIsNone(process_stat(2**31 - 1))


if __name__ == "__main__":
    unittest.main()
