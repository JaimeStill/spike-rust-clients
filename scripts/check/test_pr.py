"""pr.sh says when a branch can't merge with main: `ready` marks nothing then, and a push warns. `ready` says when main's own
run failed, and marks all the same. GitHub is a stand-in, but for what gh does with `-q`, which jq does here."""

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parents[2] / ".agent/scripts/pr.sh"
# Notes what it is asked, and answers what pr.sh reads.
GH = r"""#!/usr/bin/env bash
echo "$*" >>"$SAID"
case "$*" in
  "run list"*) [ -f "$RUNS" ] || exit 1; jq -r "${*: -1}" "$RUNS" ;;
  "run view"*) [ "$3" != "${LOST:-}" ] || exit 1; jq -r --arg id "$3" ".[] | select(.databaseId == (\$id | tonumber)) | ${*: -1}" "$RUNS" ;;
  *nameWithOwner*) echo one/two ;;
  *"--json number"*) echo 7 ;;
  *rules/branches*) echo '["reviewed"]' ;;
  *headRefOid*) git rev-parse HEAD ;;
  *isDraft*) echo true ;;
  *"--json url"*) echo https://example.test/7 ;;
esac
"""


class Pr(unittest.TestCase):
    def setUp(self):
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        self.top = Path(kept.name).resolve()
        self.said, self.work = self.top / "said", self.top / "work"
        self.said.touch()
        (self.top / "gh").write_text(GH)
        (self.top / "gh").chmod(0o755)
        # As the real one, but that it writes down the time that was asked for, and for what.
        (self.top / "timeout").write_text('#!/usr/bin/env bash\necho "$1 ${*:2:3}" >>"$HELD"\nexec /usr/bin/timeout "$@"\n')
        (self.top / "timeout").chmod(0o755)
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        self.env |= {"PATH": f"{self.top}:{os.environ['PATH']}", "SAID": str(self.said), "RUNS": str(self.top / "runs"), "HELD": str(self.top / "held"),
                     "GIT_CONFIG_GLOBAL": "/dev/null",
                     "GIT_CONFIG_SYSTEM": "/dev/null"}
        for who in ("AUTHOR", "COMMITTER"):
            self.env |= {f"GIT_{who}_NAME": "a", f"GIT_{who}_EMAIL": "a@example.test"}
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", str(self.top / "hub")], check=True, env=self.env, timeout=20)
        subprocess.run(["git", "clone", "-q", str(self.top / "hub"), str(self.work)], check=True, env=self.env,
                       capture_output=True, timeout=20)
        self.git("switch", "-qc", "main")
        self.write("told", "first")
        self.git("push", "-q", "origin", "main")
        self.git("switch", "-qc", "slice")

    def git(self, *words):
        return subprocess.run(["git", *words], cwd=self.work, env=self.env, check=True, capture_output=True, text=True,
                              timeout=20).stdout.strip()

    def write(self, name, text):
        (self.work / name).write_text(text + "\n")
        self.git("add", name)
        self.git("commit", "-qm", text)

    def main_moves(self, name):
        """Main on the hub gets another text in `name`, which this clone hasn't fetched."""
        self.git("switch", "-q", "main")
        self.write(name, "theirs")
        self.git("push", "-q", "origin", "main")
        self.git("update-ref", "refs/remotes/origin/main", "main~1")
        self.git("switch", "-q", "slice")

    def pr(self, *words):
        ran = subprocess.run([str(ASKED), *words], cwd=self.work, env=self.env, capture_output=True, text=True, timeout=30)
        return ran.returncode, ran.stderr, self.said.read_text()

    def test_ready_names_the_files_in_conflict_and_marks_nothing(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        self.main_moves("told")
        code, told, asked = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 1, told)
        self.assertIn("pr:   told\n", told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertNotIn(marks, asked)

    def test_ready_marks_one_that_merges_though_main_moved(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        self.main_moves("other")
        code, told, asked = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 0, told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertIn(marks, asked)

    def test_ready_marks_nothing_when_main_cannot_be_fetched(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        # The branch is still fetched, and its commit is what git fetched last.
        self.git("-C", str(self.top / "hub"), "update-ref", "-d", "refs/heads/main")
        code, told, asked = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 1, told)
        self.assertIn("main couldn't be fetched", told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertNotIn(marks, asked)

    def ready(self, *runs):
        """What `ready` says when main's completed runs, the newest first, are these: a conclusion, and each job's."""
        said = [{"databaseId": at, "conclusion": conclusion, "headSha": f"{at}" * 40, "url": f"https://example.test/run/{at}",
                 "jobs": [{"name": name, "conclusion": how, "url": f"https://example.test/run/{at}/{name}"}
                          for name, how in jobs.items()]} for at, (conclusion, jobs) in enumerate(runs, 1)]
        (self.top / "runs").write_text(json.dumps(said))
        return self.marked()

    def marked(self):
        self.git("push", "-q", "origin", "slice")
        code, told, asked = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 0, told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertIn(marks, asked)
        if "run list" in asked:
            self.assertLess(asked.index("run list"), asked.index("statuses"))
            self.assertIn("--branch main --event push --workflow ci --status completed", asked)
        return told

    def test_ready_names_the_job_that_failed_on_main_and_marks_all_the_same(self):
        told = self.ready(("cancelled", {}), ("cancelled", {}), ("failure", {"test": "success", "stress (mikoshi)": "failure"}),
                          ("success", {"test": "success"}))
        self.assertIn("MAIN IS RED: its newest finished run, at 33333333, failed", told)
        self.assertIn("pr:   stress (mikoshi) (failure): https://example.test/run/3/stress (mikoshi)\n", told)
        self.assertNotIn("run/3/test", told)

    def test_ready_is_silent_when_main_s_newest_finished_run_passed(self):
        self.assertEqual(self.ready(("cancelled", {}), ("success", {"test": "success"}), ("failure", {"test": "failure"})), "")

    def test_a_run_that_ran_out_of_its_time_failed(self):
        told = self.ready(("cancelled", {"test": "success", "stress": "cancelled"}), ("success", {"test": "success"}))
        self.assertIn("pr:   stress (cancelled): https://example.test/run/1/stress\n", told)

    def test_a_run_that_failed_before_any_job_failed(self):
        told = self.ready(("startup_failure", {}), ("success", {"test": "success"}))
        self.assertIn("pr:   the run itself (startup_failure): https://example.test/run/1\n", told)

    def test_a_run_that_failed_though_no_job_did_is_named_itself(self):
        told = self.ready(("failure", {"test": "success", "stress": "skipped"}))
        self.assertIn("pr:   the run itself (failure): https://example.test/run/1\n", told)

    def test_ready_says_when_it_does_not_know_how_main_is(self):
        self.assertIn("isn't known: none of its last 40 had finished", self.ready(("cancelled", {})))
        (self.top / "runs").unlink()
        self.assertIn("isn't known: GitHub didn't name its runs", self.marked())

    def test_no_older_run_is_asked_when_the_newest_one_s_jobs_do_not_come(self):
        self.env["LOST"] = "2"
        told = self.ready(("cancelled", {}), ("failure", {"stress": "failure"}), ("failure", {"test": "failure"}))
        self.assertEqual(told, "pr: whether main's newest finished run passed isn't known: the jobs of "
                               "https://example.test/run/2 (failure) didn't come\n")

    def test_each_question_about_main_is_held_to_a_time(self):
        self.ready(("failure", {"stress": "failure"}))
        held = (self.top / "held").read_text().splitlines()
        self.assertEqual([it for it in held if " gh " in it], ["30 gh run list", "30 gh run view"])

    def test_a_push_warns_of_a_conflict_and_is_made(self):
        self.write("told", "ours")
        self.main_moves("told")
        code, told, _ = self.pr()
        self.assertEqual(code, 0, told)
        self.assertIn("pr:   told\n", told)
        self.assertEqual(self.git("ls-remote", "origin", "slice").split()[0], self.git("rev-parse", "HEAD"))


if __name__ == "__main__":
    unittest.main()
