"""remote.sh: what it refuses, that a refused call isn't a failed run, and that a run ends as its asker does.

ssh is a stand-in that runs the other side here, in a folder of the test's own; docker, and that machine, are not tested.
"""

import fcntl
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parents[2] / ".agent/scripts/remote.sh"
# Fails in the calls that $REFUSED names: none; all; later, from the third on; or often, but for each third. A refused
# one isn't made, unless $LOST is set: then its answer alone is lost.
SSH = """#!/usr/bin/env bash
echo call >>"$TOP/calls"
echo "a banner of far-away.example at 192.0.2.7 and 2001:db8::7" >&2
count=$(wc -l <"$TOP/calls") refused=
case "$REFUSED" in
  all) refused=1 ;;
  later) [ "$count" -lt 3 ] || refused=1 ;;
  often) [ $((count % 3)) -eq 0 ] || refused=1 ;;
esac
[ -z "$refused" ] || echo "$REASON" >&2
[ -z "$refused" ] || [ -n "$LOST" ] || exit 255
eval "REMOTE_WORK='$TOP/far' ${*: -1:1}" || exit
[ -z "$refused" ] || exit 255
"""
DOCKER = """#!/usr/bin/env bash
while [ "$1" != bash ]; do shift; done
exec "$@"
"""
MISE = """#!/usr/bin/env bash
case "$1" in
  exec) shift 2; exec "$@" ;;
  run) echo "ran $2 without ${CHECK_APART:-nothing}" ;;
esac
"""


@unittest.skipUnless(sys.platform == "linux", "both sides are for Linux")
class Remote(unittest.TestCase):
    def setUp(self):
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        self.top = Path(kept.name).resolve()
        self.work, self.far = self.top / "work", self.top / "far"
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        self.env |= {"PATH": f"{self.top}/bin:{os.environ['PATH']}", "TOP": str(self.top), "REFUSED": "none", "LOST": "", "REASON": "Permission denied (publickey).", "REMOTE_PAUSE": "0",
                     "REMOTE_FREE_MIB": "0",
                     "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null"}
        for who in ("AUTHOR", "COMMITTER"):
            self.env |= {f"GIT_{who}_NAME": "a", f"GIT_{who}_EMAIL": "a@example.test"}
        for path, text in {"bin/ssh": SSH, "bin/docker": DOCKER, "far/home/bin/mise": MISE}.items():
            (self.top / path).parent.mkdir(parents=True, exist_ok=True)
            (self.top / path).write_text(text)
            (self.top / path).chmod(0o755)
        (self.far / "tmp").mkdir()
        self.git(self.top, "init", "-q", "--bare", "-b", "main", "hub")
        self.git(self.top, "clone", "-q", "hub", "work")
        self.git(self.work, "switch", "-qc", "main")
        private = self.work / "scripts/check/private.sh"
        private.parent.mkdir(parents=True)
        private.write_text("#!/bin/sh\necho private here\n")
        private.chmod(0o755)
        (self.work / ".gitignore").write_text(".agent/\ntarget/\n")
        (self.work / "mise.toml").touch()
        self.commit()
        self.git(self.top, "clone", "-q", "--bare", "hub", "far/repo.git")
        for slot in ("w1", "w2"):
            self.git(self.far / "repo.git", "worktree", "add", "-q", "--detach", str(self.far / slot))
        self.named = self.work / ".agent/remote-host"
        self.named.parent.mkdir()
        self.named.write_text("me@far-away.example\n")

    def git(self, folder, *words):
        subprocess.run(["git", *words], cwd=folder, env=self.env, check=True, capture_output=True, timeout=20)

    def commit(self):
        self.git(self.work, "add", "-A")
        self.git(self.work, "commit", "-qm", "x")
        self.git(self.work, "push", "-q", "origin", "main")

    def begin(self, *words):
        return subprocess.Popen([str(ASKED), *words], cwd=self.work, env=self.env, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, text=True)

    def remote(self, *words):
        run = self.begin(*words)
        said, told = run.communicate(timeout=60)
        # Each with a sign that no commit's id has, since what is told names one.
        for name in ("far-away", "192.0.2.7", "2001:db8"):
            self.assertNotIn(name, told)
        return run.returncode, said, told

    def calls(self):
        return len((self.top / "calls").read_text().splitlines()) if (self.top / "calls").exists() else 0

    def test_what_the_other_machine_would_not_see_is_refused(self):
        (self.work / "new").write_text("x")
        self.assertEqual(self.remote("true")[0], 2, "not committed")
        self.git(self.work, "add", "-A")
        self.git(self.work, "commit", "-qm", "y")
        code, _, told = self.remote("true")
        self.assertEqual(code, 2, "not pushed")
        self.assertIn("push it first", told)
        self.assertEqual(self.calls(), 0)

    def test_without_a_name_nothing_is_asked(self):
        self.named.unlink()
        code, _, told = self.remote("true")
        self.assertEqual((code, self.calls()), (75, 0))
        self.assertIn("bounded.sh", told)

    def test_a_refused_call_is_asked_again_and_the_run_is_made_once(self):
        # Each call is refused twice before it goes through: the start, those of the wait for a slot, those as the command
        # runs, and the one that brings its end.
        (self.far / "slots").mkdir()
        self.env["REFUSED"] = "often"
        for lost in ("", "1"):
            with self.subTest(lost=lost), open(self.far / "slots/w1.lock", "w") as one, open(self.far / "slots/w2.lock", "w") as two:
                self.env["LOST"] = lost
                (self.top / "made").unlink(missing_ok=True)
                for slot in (one, two):
                    fcntl.flock(slot, fcntl.LOCK_EX)
                run = self.begin("sh", "-c", f"echo 'one  two'; echo x >>{self.top}/made; sleep 1; echo $((1 + 2)); exit 7")
                self.assertIn("it waits", run.stdout.readline())
                two.close()
                said, told = run.communicate(timeout=60)
                self.assertEqual((run.returncode, said.splitlines()[1:]), (7, ["one  two", "3"]))
                # Once nothing of it is left there, so that a second one would have had its turn.
                self.wait_for(lambda: subprocess.run(["pgrep", "-f", f"{self.far}/runs/"], stdout=subprocess.DEVNULL).returncode)
                self.assertEqual((self.top / "made").read_text(), "x\n")
                self.assertIn("it is asked again", told)
        # A run is told from another by chance, and not by its caller's process number alone.
        self.assertRegex(next((self.far / "runs").iterdir()).name, r"^\d+-[0-9a-f]{16}$")

    def test_one_that_is_never_reached_did_not_run_and_the_tries_have_a_limit(self):
        self.env["REFUSED"] = "all"
        del self.env["REMOTE_PAUSE"]
        slept = self.top / "bin/sleep"
        slept.write_text('#!/bin/sh\necho "$1" >>"$TOP/slept"\n')
        slept.chmod(0o755)
        for reason, quick in (("me@far-away.example: Permission denied (publickey).", 5), ("Connection timed out", 0)):
            with self.subTest(reason=reason):
                self.env["REASON"] = reason
                (self.top / "slept").unlink(missing_ok=True)
                code, _, told = self.remote("true")
                self.assertEqual(code, 75)
                self.assertIn("the last of 12 tries", told)
                self.assertIn(reason.split(": ")[-1], told)
                self.assertIn("couldn't be started", told)
                # The start's, and then those of the word that it is to end.
                last = min(quick, 2)
                self.assertEqual((self.top / "slept").read_text().split(),
                                 ["1"] * quick + ["5"] * (11 - quick) + ["1"] * last + ["5"] * (2 - last))
        self.assertFalse((self.far / "runs").exists())

    def test_one_that_is_lost_sight_of_is_not_said_to_have_failed(self):
        self.env["REFUSED"] = "later"
        code, _, told = self.remote("sh", "-c", "echo one; sleep 3; exit 7")
        self.assertEqual(code, 75)
        self.assertIn("the last of 60 tries", told)
        self.assertIn("how the command ended isn't known", told)

    def test_a_check_leaves_out_there_what_it_did_here(self):
        code, said, _ = self.remote("mise", "run", "check")
        self.assertEqual(code, 0)
        self.assertEqual([said.splitlines()[at] for at in (0, -1)], ["private here", "ran check without private"])

    def test_the_sound_servers_tests_are_the_checked_commits_or_nothing_is_asked(self):
        # bounded.sh is a stand-in, which says what is checked out as it runs, and changes that if it is told to.
        asked = self.top / "scripts/remote.sh"
        asked.parent.mkdir()
        for name in ("remote.sh", "remote-side.sh"):
            shutil.copy(ASKED.parent / name, asked.parent / name)
        bounded = asked.parent / "bounded.sh"
        bounded.write_text('#!/bin/sh\ngit rev-parse HEAD >>"$TOP/sound"\n$MEANWHILE\n')
        bounded.chmod(0o755)
        self.git(self.work, "switch", "-qc", "one")
        (self.work / "native/native-sound").mkdir(parents=True)
        (self.work / "native/native-sound/new").touch()
        self.git(self.work, "add", "-A")
        self.git(self.work, "commit", "-qm", "y")
        self.git(self.work, "push", "-q", "origin", "one")
        sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=self.work, env=self.env, text=True)

        def check():
            return subprocess.run([asked, "mise", "run", "check"], cwd=self.work, env=self.env, capture_output=True, text=True, timeout=60)

        # Another branch is checked out during the other machine's part.
        (self.far / "home/bin/mise").write_text(MISE.replace("run) ", 'run) git -C "$TOP/work" switch -q main; '))
        ran = check()
        self.assertEqual((ran.returncode, (self.top / "sound").read_text()), (0, sha))
        self.assertNotIn("left out", ran.stderr)
        self.git(self.work, "switch", "-q", "one")
        self.env["MEANWHILE"] = "git switch -q main"
        before = self.calls()
        self.assertEqual((check().returncode, self.calls()), (2, before))
        self.git(self.work, "switch", "-q", "one")
        self.env["MEANWHILE"] = "exit 4"
        self.assertEqual((check().returncode, self.calls()), (4, before))

    def test_what_ssh_says_is_told_on_a_failure_alone(self):
        _, _, told = self.remote("true")
        self.assertNotIn("banner", told)
        (self.top / "bin/docker").write_text("#!/bin/sh\necho no container >&2\nexit 1\n")
        code, _, told = self.remote("true")
        self.assertEqual(code, 75)
        self.assertIn("a banner of that machine at that address and that address\nno container", told)

    def test_the_tries_end_with_all_the_limits_together(self):
        self.env |= {"REFUSED": "later", "REMOTE_AROUND": "0", "REMOTE_PAUSE": "0.3"}
        code, _, told = self.remote("--limit", "1", "sleep", "5")
        self.assertEqual(code, 75)
        self.assertNotIn("the last of 60 tries", told)
        self.assertIn("can't be asked after any more", told)

    def test_what_is_ended_here_ends_there(self):
        run = self.begin("sh", "-c", f"echo $$ >{self.top}/new; mv {self.top}/new {self.top}/pid; exec sleep 300")
        self.wait_for((self.top / "pid").exists)
        there = Path("/proc", (self.top / "pid").read_text().strip())
        self.assertTrue(there.exists())
        run.send_signal(signal.SIGTERM)
        run.communicate(timeout=60)
        self.assertEqual(run.returncode, 143)
        self.wait_for(lambda: not there.exists())

    def test_what_fails_before_the_command_is_no_answer_of_its_own(self):
        broken = self.far / "home/bin/mise"
        for step, what in {"trust": "mise trust", "install": "mise install"}.items():
            with self.subTest(step=step):
                broken.write_text(MISE.replace('case "$1" in', f'case "$1" in\n  {step}) exit 1 ;;'))
                code, said, _ = self.remote("true")
                self.assertEqual((code, said), (75, f"remote: {what} failed there, so the command didn't run\n"))
        broken.write_text(MISE)
        # A file that stands where git keeps its lock.
        for slot in ("w1", "w2"):
            (self.far / "repo.git/worktrees" / slot / "index.lock").touch()
        code, said, _ = self.remote("true")
        self.assertEqual((code, said.splitlines()[-1]), (75, "remote: git checkout failed there, so the command didn't run"))

    def test_one_whose_supervisor_died_ends_and_leaves_nothing_in_its_slot(self):
        run = self.begin("sh", "-c", f"echo $$ >{self.top}/new; mv {self.top}/new {self.top}/pid; exec sleep 300")
        self.wait_for((self.top / "pid").exists)
        left = Path("/proc", (self.top / "pid").read_text().strip())
        held = next((self.far / "runs").glob("*/held"))
        subprocess.run(["pkill", "-KILL", "-f", f"{held.parent}/side.sh"], check=True, timeout=10)
        said, _ = run.communicate(timeout=60)
        self.assertEqual(run.returncode, 75)
        self.assertIn("died", said)
        self.assertTrue(left.exists())
        # One of a slot that is called the same elsewhere isn't this machine's to end.
        others = subprocess.Popen(["sleep", "300"], env=self.env | {"REMOTE_SLOT": "w1"})
        self.addCleanup(others.wait, 10)
        self.addCleanup(others.kill)
        self.assertEqual(self.remote("true")[0], 0)
        self.assertIsNone(others.poll())
        self.wait_for(lambda: not left.exists())

    def test_an_earlier_runs_files_are_gone_and_its_target_stays(self):
        self.remote("sh", "-c", "mkdir -p .agent/state target; touch .agent/state/old target/kept")
        _, said, _ = self.remote("sh", "-c", "ls -A .agent target")
        self.assertIn("kept", said)
        self.assertNotIn("state", said)

    def fill(self, *paths):
        for path in paths:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"x" * (3 << 20))

    def test_a_target_over_its_limit_loses_the_incremental_state_first_and_then_all(self):
        self.env["REMOTE_KEPT_MIB"] = "7"
        (self.far / "slots").mkdir()
        (self.far / "slots/w2.branch").write_text("main\n")
        own, other = self.far / "w2/target", self.far / "w1/target"
        beside = [other / "debug/incremental/a", other / "debug/build/a", other / "debug/build/b", self.far / "target/file",
                  self.far / "home/target/file", self.top / "outside/target/file"]
        self.fill(*beside)
        built, more = own / "debug/build/a", own / "debug/build/b"
        # What a link in the folder leads to isn't the folder's.
        own.mkdir(parents=True)
        (own / "linked").symlink_to(other)
        state = [own / "debug/incremental/a", own / "some-target/debug/incremental/a"]
        for files, stay, says in (
            ([built, state[0]], [built, state[0]], None),
            ([built, *state], [built], "the incremental state is cleared and"),
            ([built, more, own / "debug/build/c"], [], "it is cleared; the next check there is cold"),
        ):
            with self.subTest(says=says):
                self.fill(*files)
                code, said, _ = self.remote("sh", "-c", "find .. -path '../w2/target/*' -type f | sort")
                lines = said.splitlines()
                self.assertEqual(code, 0)
                if says:
                    self.assertIn(says, lines.pop(0))
                self.assertIn(" in w2,", lines.pop(0))
                self.assertEqual(lines, sorted(f"../{path.relative_to(self.far)}" for path in stay))
        self.assertTrue(all(path.exists() for path in beside))

    def test_what_a_run_leaves_over_the_limit_goes_at_its_end_and_its_code_stays(self):
        self.env["REMOTE_KEPT_MIB"] = "4"
        code, said, _ = self.remote("sh", "-c", "mkdir -p target/debug/build; head -c 6M /dev/zero >target/debug/build/a; exit 7")
        self.assertEqual(code, 7)
        self.assertIn("it is cleared", said.splitlines()[-1])
        self.assertEqual([slot for slot in ("w1", "w2") if (self.far / slot / "target").exists()], [])

    def test_the_code_outlives_a_supervisor_that_dies_in_the_last_clearing(self):
        self.env["REMOTE_KEPT_MIB"] = "4"
        slow = self.far / "home/bin/rm"
        slow.write_text(f'#!/bin/sh\ncase "$*" in */target) touch {self.top}/clearing; sleep 3 ;; esac\nexec /bin/rm "$@"\n')
        slow.chmod(0o755)
        run = self.begin("sh", "-c", "mkdir -p target/debug/build; head -c 6M /dev/zero >target/debug/build/a; exit 7")
        self.wait_for((self.top / "clearing").exists)
        held = next((self.far / "runs").glob("*/held"))
        subprocess.run(["pkill", "-KILL", "-f", f"{held.parent}/side.sh"], check=True, timeout=10)
        said, _ = run.communicate(timeout=60)
        self.assertEqual(run.returncode, 7)
        self.assertNotIn("died", said)

    def test_with_too_little_free_disk_nothing_starts(self):
        self.env["REMOTE_FREE_MIB"] = str(1 << 40)
        code, said, _ = self.remote("touch", str(self.top / "made"))
        self.assertEqual(code, 75)
        self.assertIn("are free on the disk there", said)
        self.assertFalse((self.top / "made").exists())

    def test_a_third_waits_for_a_slot(self):
        (self.far / "slots").mkdir()
        held = [open(self.far / f"slots/{slot}.lock", "w") for slot in ("w1", "w2")]
        for one in held:
            self.addCleanup(one.close)
            fcntl.flock(one, fcntl.LOCK_EX)
        run = self.begin("echo", "done")
        self.assertIn("it waits", run.stdout.readline())
        held[1].close()
        said, _ = run.communicate(timeout=60)
        self.assertEqual((run.returncode, said.splitlines()[-1]), (0, "done"))
        self.assertIn(" in w2,", said)

    def wait_for(self, holds):
        end = time.monotonic() + 40
        while not holds():
            self.assertLess(time.monotonic(), end)
            time.sleep(0.1)


if __name__ == "__main__":
    unittest.main()
