"""look-places.py: what it says of two sides, and that it fails where they can't be compared."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parents[2] / ".agent/scripts/look-places.py"
STATE = "opened\tTalk"


class LookPlaces(unittest.TestCase):
    def ask(self, what, files):
        """What it ends with, and all that it says, of these files of a folder."""
        with tempfile.TemporaryDirectory() as folder:
            for side in ("base", "here"):
                (Path(folder) / side).mkdir()
            for name, lines in files.items():
                (Path(folder) / name).write_text("".join(f"{line}\n" for line in lines))
            run = subprocess.run([sys.executable, "-I", ASKED, what, folder], capture_output=True, text=True, check=False)
        return run.returncode, run.stdout + run.stderr

    def places(self, base, here):
        files = {"base/main.tsv": base, "here/main.tsv": here}
        return self.ask("places", {name: [STATE, *it] for name, it in files.items() if it is not None})

    def test_what_moved_is_said_and_is_no_failure(self):
        cases = [("0", "1 same"), ("1.5", "1 within 2"), ("7", "1 within 8"), ("20", "1 more")]
        for left, said in cases:
            code, out = self.places(["w\tbutton\t0\t0\t9\t9"], [f"w\tbutton\t{left}\t0\t9\t9"])
            self.assertEqual((code, said in out), (0, True), out)

    def test_a_window_with_other_parts_is_not_the_same(self):
        one, two = "w\tbutton\t0\t0\t9\t9", "w\ttext\t0\t0\t9\t9"
        for base, here, said in [([one], [one, two], "+1 text"), ([one, two], [one], "-1 text")]:
            code, out = self.places(base, here)
            self.assertEqual(code, 0, out)
            self.assertIn("0 same", out)
            self.assertIn("1 with other parts", out)
            self.assertIn(said, out)

    def test_a_new_id_hides_no_move_and_is_none(self):
        def node(number, left):
            return f'w\tNodeId({number}) Group Some("card")\t{left}\t0\t9\t9'

        for base, here, said in [
            ([node(1, 0)], [node(2, 0)], "1 same"),
            ([node(1, 0)], [node(2, 20)], "1 more"),
            ([node(1, 0), node(2, 5)], [node(3, 5), node(4, 0)], "1 same"),
            ([node(1, 0), node(2, 5)], [node(3, 5), node(4, 6)], "1 within 8"),
            ([node(1, 0)], [node(2, 0), node(3, 0)], "1 with other parts"),
        ]:
            code, out = self.places(base, here)
            self.assertEqual((code, said in out), (0, True), out)

    def test_sides_with_other_windows_fail(self):
        one, two = "w\tbutton\t0\t0\t9\t9", "v\tbutton\t0\t0\t9\t9"
        for base, here in [([one], [one, two]), ([one, two], [one])]:
            code, out = self.places(base, here)
            self.assertEqual(code, 1, out)
            self.assertIn("only one side has the windows v", out)

    def test_nothing_compared_fails(self):
        one = ["w\tbutton\t0\t0\t9\t9"]
        for base, here in [(None, None), (None, one), (one, None), ([], [])]:
            code, out = self.places(base, here)
            self.assertEqual(code, 1, out)
            self.assertIn("no window was compared", out)
        other = {"base/main.tsv": ["opened\tMain", *one], "here/main.tsv": [STATE, *one]}
        code, out = self.ask("places", other)
        self.assertEqual((code, "not the same state" in out), (1, True), out)

    def test_a_state_that_the_base_does_not_know_is_not_timed_beside(self):
        main = ["base main 1280 400 410\tMain", "here main 1280 500 510\tMain"]
        calls = ["base CALLS=40,main 1280 368 370\tMain", "here CALLS=40,main 1280 1846 1900\tWaiting(40)"]
        code, out = self.ask("frames", {"all": main + calls})
        self.assertEqual(code, 0, out)
        self.assertIn("no such state", out)
        self.assertNotIn("368", out)
        for lines in [calls, main[1:], []]:
            code, out = self.ask("frames", {"all": lines})
            self.assertEqual((code, "no frame was timed" in out), (1, True), out)


if __name__ == "__main__":
    unittest.main()
