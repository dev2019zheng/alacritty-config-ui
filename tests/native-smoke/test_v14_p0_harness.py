"""Fast standard-library checks of v1.4 fixture evidence helpers (not GUI)."""
from collections import Counter
import os
import unittest

from v14_p0_smoke import component, is_descendant, process_stat, rgb_tuple, samples_matching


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
