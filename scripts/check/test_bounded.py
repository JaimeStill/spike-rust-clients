"""bounded.sh's two lanes: neither waits for the other, one run at a time in each, and --alone waits for both.

systemd is a stand-in here, since CI's machines have none for a user: what it bounds is not tested.
"""

import os
import select
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parents[2] / ".agent/scripts/bounded.sh"
RUN = """#!/usr/bin/env bash
echo "$*" >>"$SAID"
while [ "$1" != env ]; do shift; done
exec "$@"
"""
# What `systemctl show` says of the other lane's run.
SHOW = """#!/usr/bin/env bash
[ "$2" != show ] || cat "$SHOWN"
"""


@unittest.skipUnless(sys.platform == "linux", "bounded.sh is for Linux")
class Bounded(unittest.TestCase):
    def setUp(self):
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        self.top = Path(kept.name).resolve()
        self.said, self.shown = self.top / "said", self.top / "shown"
        self.said.touch()
        self.shown.touch()
        for name, text in (("systemd-run", RUN), ("systemctl", SHOW)):
            (self.top / name).write_text(text)
            (self.top / name).chmod(0o755)
        self.env = {name: value for name, value in os.environ.items()
                    if not name.startswith("GIT_") and name != "BOUNDED"}
        self.env |= {"PATH": f"{self.top}:{os.environ['PATH']}", "SAID": str(self.said), "SHOWN": str(self.shown),
                     "BOUNDED_MEMORY": "1"}
        subprocess.run(["git", "init", "-q", str(self.top)], check=True, env=self.env, timeout=20)

    def start(self, *words):
        """A run that says `on` once it has its lane, and goes on until its input ends."""
        run = subprocess.Popen([str(ASKED), *words, "bash", "-c", "echo on; read -r _ || true"], cwd=self.top,
                               env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.addCleanup(run.stdout.close)
        self.addCleanup(run.communicate, None, 10)
        return run

    def has_begun(self, run, seconds):
        """Whether it has its lane within the time: every wait here has an end."""
        said, _, _ = select.select([run.stdout], [], [], seconds)
        return bool(said) and run.stdout.readline() == b"on\n"

    def test_the_lanes_dont_wait_for_each_other(self):
        self.assertTrue(self.has_begun(self.start(), 10))
        self.assertTrue(self.has_begun(self.start("--light"), 10))

    def test_each_lane_runs_one_at_a_time(self):
        for lane in ([], ["--light"]):
            with self.subTest(lane=lane):
                first = self.start(*lane)
                self.assertTrue(self.has_begun(first, 10))
                second = self.start(*lane)
                self.assertFalse(self.has_begun(second, 0.4))
                first.communicate(None, 10)
                self.assertTrue(self.has_begun(second, 10))
                second.communicate(None, 10)

    def test_alone_waits_for_both(self):
        for lane in ([], ["--light"]):
            with self.subTest(lane=lane):
                first = self.start(*lane)
                self.assertTrue(self.has_begun(first, 10))
                alone = self.start("--alone")
                self.assertFalse(self.has_begun(alone, 0.4))
                first.communicate(None, 10)
                self.assertTrue(self.has_begun(alone, 10))
                alone.communicate(None, 10)

    def bounds(self, *words):
        run = subprocess.run([str(ASKED), *words, "true"], cwd=self.top, env=self.env, capture_output=True, timeout=20)
        return run.returncode, self.said.read_text()

    def test_the_light_lane_is_small_whatever_it_is_asked(self):
        code, said = self.bounds("--light", "--limit", "900")
        self.assertEqual(code, 0)
        self.assertIn("MemoryMax=4G", said)
        self.assertIn("--kill-after=10 120 true", said)

    def test_a_shorter_limit_holds_in_the_light_lane(self):
        self.assertIn("--kill-after=10 30 true", self.bounds("--light", "--limit", "30")[1])

    def test_what_the_other_lane_may_still_take_is_no_free_memory(self):
        much = 1 << 50
        self.shown.write_text(f"ActiveState=active\nMemoryCurrent=0\nMemoryMax={much}\n")
        self.assertEqual(self.bounds(), (75, ""))
        self.shown.write_text(f"ActiveState=active\nMemoryCurrent={much}\nMemoryMax={much}\n")
        self.assertEqual(self.bounds()[0], 0, "it has taken all it may, which is no longer free")

    def test_no_run_in_the_other_lane_owes_nothing(self):
        self.shown.write_text("ActiveState=inactive\nMemoryCurrent=[not set]\nMemoryMax=infinity\n")
        self.assertEqual(self.bounds()[0], 0)


if __name__ == "__main__":
    unittest.main()
