"""Every clippy.toml of a workspace's holds the shared rules of the one at the top: Clippy reads the nearest and merges none."""

import tomllib
import unittest
from pathlib import Path

TOP = Path(__file__).resolve().parents[2]


class Clippy(unittest.TestCase):
    def test_the_nearest_rules_hold_the_shared_ones_too(self):
        shared = tomllib.loads((TOP / "clippy.toml").read_text())
        banned = {it["path"] for it in shared.pop("disallowed-methods")}
        nearer = [TOP / "mikoshi/clippy.toml", *TOP.glob("native/*/clippy.toml"), *TOP.glob("mikoshi/*/clippy.toml")]
        self.assertGreater(len(nearer), 1)
        for path in nearer:
            with self.subTest(path=str(path.relative_to(TOP))):
                own = tomllib.loads(path.read_text())
                self.assertEqual(shared, {key: own.get(key) for key in shared})
                self.assertLessEqual(banned, {it["path"] for it in own.get("disallowed-methods", [])})


if __name__ == "__main__":
    unittest.main()
