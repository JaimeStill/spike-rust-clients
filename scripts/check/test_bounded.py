"""bounded.sh's two lanes: neither waits for the other, one run at a time in each, and --alone waits for both.

systemd is a stand-in here, since CI's machines have none for a user: what it bounds is not tested.
"""

import os
import select
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parents[2] / ".agent/scripts/bounded.sh"
GIB = 1 << 30
# A scope that takes a moment to stand, and is noted for as long as it does.
RUN = """#!/usr/bin/env bash
echo "$*" >>"$SAID"
while [ "$1" != env ]; do
  case "$1" in --unit=*) unit=${1#--unit=} ;; MemoryMax=*) most=${1#MemoryMax=} ;; esac
  shift
done
sleep 0.3
printf 'ActiveState=active\\nMemoryCurrent=0\\nMemoryMax=%s\\n' $((${most%G} << 30)) >"$UNITS/$unit"
"$@"
code=$?
echo ActiveState=inactive >"$UNITS/$unit"
exit $code
"""
SYSTEMCTL = """#!/usr/bin/env bash
case "$2" in
  show) if [ -s "$SHOWN" ]; then cat "$SHOWN"; else cat "$UNITS/$3" 2>/dev/null || echo ActiveState=inactive; fi ;;
  is-active) grep -q =active "$UNITS/$4" 2>/dev/null ;;
esac
"""


@unittest.skipUnless(sys.platform == "linux", "bounded.sh is for Linux")
class Bounded(unittest.TestCase):
    def setUp(self):
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        self.top = Path(kept.name).resolve()
        self.runs = []
        self.addCleanup(self.end_all)
        self.said, self.shown = self.top / "said", self.top / "shown"
        self.said.touch()
        self.shown.touch()
        (self.top / "units").mkdir()
        self.meminfo = self.top / "meminfo"
        self.has_free(100)
        for name, text in (("systemd-run", RUN), ("systemctl", SYSTEMCTL)):
            (self.top / name).write_text(text)
            (self.top / name).chmod(0o755)
        self.env = {name: value for name, value in os.environ.items()
                    if not name.startswith("GIT_") and name not in ("BOUNDED", "CARGO_TARGET_DIR")}
        self.env |= {"PATH": f"{self.top}:{os.environ['PATH']}", "SAID": str(self.said), "SHOWN": str(self.shown),
                     "BOUNDED_MEMORY": "1", "BOUNDED_MEMINFO": str(self.meminfo), "BOUNDED_TRIES": "0",
                     "UNITS": str(self.top / "units")}
        subprocess.run(["git", "init", "-q", str(self.top)], check=True, env=self.env, timeout=20)

    def has_free(self, gib):
        self.meminfo.write_text(f"MemTotal: 1 kB\nMemAvailable: {gib << 20} kB\n")

    def start(self, *words, stderr=None, within=None):
        """A run that says `on` once it has its lane, and goes on until its input ends."""
        run = subprocess.Popen([str(ASKED), *words, "bash", "-c", "echo on; read -r _ || true"], cwd=within or self.top,
                               env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr)
        self.runs.append(run)
        return run

    def end_all(self):
        """Ends every run before it waits for any, since one may wait for another."""
        for run in self.runs:
            run.stdin.close()
            run.terminate()
        for run in self.runs:
            run.wait(10)
            run.stdout.close()

    def has_begun(self, run, seconds):
        """Whether it has its lane within the time: every wait here has an end."""
        said, _, _ = select.select([run.stdout], [], [], seconds)
        return bool(said) and run.stdout.readline() == b"on\n"

    def test_help_waits_for_nothing_and_runs_nothing(self):
        before = sorted(self.top.rglob("*.lock"))
        for word in ("--help", "-h"):
            run = subprocess.run([str(ASKED), word], cwd=self.top, env=self.env, capture_output=True, text=True,
                                 timeout=10, check=False)
            self.assertEqual((run.returncode, "# usage:" in run.stdout, "--alone" in run.stdout), (0, True, True), run)
        self.assertEqual((self.said.read_text(), sorted(self.top.rglob("*.lock"))), ("", before))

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

    def test_alone_keeps_both(self):
        self.assertTrue(self.has_begun(self.start("--alone"), 10))
        for lane in ([], ["--light"]):
            with self.subTest(lane=lane):
                self.assertFalse(self.has_begun(self.start(*lane), 0.6))

    def test_of_two_that_start_together_the_later_counts_the_earlier(self):
        # Enough for each, and not for both.
        self.has_free(7)
        self.env["BOUNDED_TRIES"] = "20"
        runs = [self.start(), self.start("--light")]
        begun, _, _ = select.select([run.stdout for run in runs], [], [], 10)
        self.assertEqual(len(begun), 1)
        first = next(run for run in runs if run.stdout in begun)
        second = next(run for run in runs if run is not first)
        self.assertTrue(self.has_begun(first, 10))
        self.assertFalse(self.has_begun(second, 1.5))
        first.communicate(None, 10)
        self.assertTrue(self.has_begun(second, 10), "it waited for the memory, and wasn't refused")

    def test_one_that_is_killed_as_it_waits_for_the_second_lane_lets_the_first_go(self):
        self.assertTrue(self.has_begun(self.start("--light"), 10))
        alone = self.start("--alone")
        self.assertFalse(self.has_begun(alone, 0.6))
        alone.terminate()
        alone.wait(10)
        self.assertTrue(self.has_begun(self.start(), 10))

    def bounds(self, *words):
        run = subprocess.run([str(ASKED), *words, "true"], cwd=self.top, env=self.env, capture_output=True, timeout=20)
        return run.returncode, self.said.read_text()

    def in_tree(self, tree, target, *command, **more):
        """How a run in a tree ends that builds into the target folder named, or into the tree's own."""
        env = self.env | more | ({"CARGO_TARGET_DIR": str(target)} if target else {})
        run = subprocess.run([str(ASKED), *command], cwd=tree, env=env, capture_output=True, text=True, timeout=20)
        return run.returncode, run.stderr

    def trees(self):
        """Two trees, the second within the first as a copy is, each with a folder to run in."""
        for tree in (one := self.top / "one", two := one / ".agent/tmp/two"):
            (tree / ".cargo").mkdir(parents=True)
            (tree / ".cargo/config.toml").touch()
            (tree / "native").mkdir()
        return one / "native", two / "native"

    def test_a_target_folder_serves_one_tree(self):
        one, two = self.trees()
        beside = self.top / "beside"
        self.assertEqual(self.in_tree(one, beside, "true"), (0, ""))
        for more in ({}, {"BOUNDED": "1"}):
            with self.subTest(more=more):
                code, why = self.in_tree(two, beside, "touch", self.top / "ran", **more)
                self.assertEqual((code, str(one.parent) in why, str(two.parent) in why), (2, True, True), why)
                self.assertFalse((self.top / "ran").exists())
                self.assertEqual(self.in_tree(one, "../../beside", "true", **more), (0, ""), "relative, as Cargo takes it")
        # What stood before folders were marked is the next builder's, and so is one whose mark was cut short.
        for name in ("unmarked", "cut"):
            with self.subTest(name=name):
                (self.top / name).mkdir()
                if name == "cut":
                    (self.top / name / "built-from").touch()
                self.assertEqual(self.in_tree(two, self.top / name, "true"), (0, ""))
                self.assertEqual(self.in_tree(one, self.top / name, "true")[0], 2)

    def test_a_trees_own_target_folder_is_no_other_trees(self):
        one, two = self.trees()
        for tree in (one, two):
            (tree.parent / "target").mkdir()
            self.assertEqual(self.in_tree(tree, None, "true"), (0, ""))
            self.assertEqual(list((tree.parent / "target").iterdir()), [], "it needs no mark")
        self.assertEqual(self.in_tree(two, one.parent / "target", "true")[0], 2)

    def test_a_new_target_folder_is_marked_before_the_run_and_stays_so_when_that_is_killed(self):
        one, two = self.trees()
        beside = self.top / "beside"
        self.env["CARGO_TARGET_DIR"] = str(beside)
        first = self.start(within=one)
        self.assertTrue(self.has_begun(first, 10))
        self.assertTrue((beside / "CACHEDIR.TAG").exists(), "as Cargo tags a folder that it makes")
        self.assertEqual(self.in_tree(two, beside, "--light", "true")[0], 2)
        first.kill()
        first.communicate(None, 10)
        self.assertEqual(self.in_tree(two, beside, "true")[0], 2)
        self.assertEqual(self.in_tree(one, beside, "true"), (0, ""))

    def test_the_light_lane_is_small_whatever_it_is_asked(self):
        code, said = self.bounds("--light", "--limit", "900")
        self.assertEqual(code, 0)
        self.assertIn("MemoryMax=4G", said)
        self.assertIn("OOMPolicy=kill", said)
        self.assertIn("--kill-after=10 120 true", said)

    def test_a_shorter_limit_holds_in_the_light_lane(self):
        self.assertIn("--kill-after=10 30 true", self.bounds("--light", "--limit", "30")[1])

    def test_a_long_run_belongs_elsewhere_where_there_is_an_elsewhere(self):
        long = ("--limit", "1801")
        self.assertEqual(self.bounds(*long)[0], 0, "no other machine is named")
        named = self.top / ".agent/remote-host"
        named.parent.mkdir()
        named.write_text("other\n")
        self.said.write_text("")
        self.assertEqual(self.bounds(*long), (2, ""))
        for words in (("--limit", "1800"), ("--alone", *long), ("--light", *long)):
            self.assertEqual(self.bounds(*words)[0], 0, words)
        self.env["BOUNDED"] = "1"
        self.assertEqual(self.bounds(*long)[0], 0, "one inside another keeps that one's time")

    def test_the_run_in_the_lane_is_told_once_that_others_wait(self):
        self.env["BOUNDED_PATIENCE"] = "2"
        told = self.top / "told"
        with told.open("w") as stderr:
            first = self.start(stderr=stderr)
        self.assertTrue(self.has_begun(first, 10))
        time.sleep(3)
        self.assertEqual(told.read_text(), "", "nobody waits")
        for _ in range(2):
            self.start()
        end = time.monotonic() + 20
        while not told.read_text():
            self.assertLess(time.monotonic(), end)
            time.sleep(0.1)
        self.assertRegex(told.read_text(), r"^bounded: waiting for this lane: 2, the first for [2-9] s;")
        time.sleep(2.5)
        self.assertEqual(len(told.read_text().splitlines()), 1)

    def test_what_the_other_lane_may_still_take_is_no_free_memory(self):
        # The run asks for 1 with 2 to spare, and the other's 4 may take 3 more: 6 at the least, with a rounding up.
        for state in ("active", "deactivating"):
            self.shown.write_text(f"ActiveState={state}\nMemoryCurrent={GIB}\nMemoryMax={4 * GIB}\n")
            self.has_free(6)
            self.assertEqual(self.bounds(), (75, ""), state)
        self.has_free(7)
        self.assertEqual(self.bounds()[0], 0)

    def test_what_the_other_lane_has_taken_isnt_counted_twice(self):
        self.shown.write_text(f"ActiveState=active\nMemoryCurrent={4 * GIB}\nMemoryMax={4 * GIB}\n")
        self.has_free(3)
        self.assertEqual(self.bounds()[0], 0)

    def test_one_that_ended_owes_nothing(self):
        self.shown.write_text(f"ActiveState=inactive\nMemoryCurrent=[not set]\nMemoryMax={4 * GIB}\n")
        self.has_free(3)
        self.assertEqual(self.bounds()[0], 0)

    def test_each_run_leaves_how_long_it_waited_and_ran(self):
        first = self.start()
        self.assertTrue(self.has_begun(first, 10))
        second = self.start()
        self.assertFalse(self.has_begun(second, 1.2))
        first.communicate(None, 10)
        self.assertTrue(self.has_begun(second, 10))
        second.communicate(None, 10)
        self.has_free(0)
        self.assertEqual(self.bounds("--light")[0], 75)
        runs = [line.split("\t")[1:] for line in (self.top / ".git/mikoshi-runs.tsv").read_text().splitlines()]
        self.assertEqual([(lane, code) for lane, _, _, code in runs], [("build", "0"), ("build", "0"), ("light", "75")])
        self.assertGreaterEqual(int(runs[1][1]), 1, "it waited for the first")
        self.assertEqual([ran.isdigit() for _, _, ran, _ in runs], [True, True, False])

    def test_the_runs_noted_are_the_last_ones(self):
        noted = self.top / ".git/mikoshi-runs.tsv"
        noted.write_text("".join(f"{line}\n" for line in range(11000)))
        self.assertEqual(self.bounds()[0], 0)
        lines = noted.read_text().splitlines()
        self.assertEqual((len(lines), lines[0]), (10000, "1001"))
        self.assertEqual(lines[-1].split("\t")[1], "build")
        self.assertEqual(list(noted.parent.glob("mikoshi-runs.tsv.*")), [])

    def test_no_answer_from_systemd_lets_nothing_in(self):
        self.shown.write_text("\n")
        self.assertEqual(self.bounds(), (75, ""))


if __name__ == "__main__":
    unittest.main()
