"""pr.sh says when a branch can't merge with main: `ready` marks nothing then, and a push warns. `ready` says when main's own
run failed, and marks all the same. GitHub is a stand-in, but for what gh does with `-q`, which jq does here."""

import json
import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parents[2] / ".agent/scripts/pr.sh"
# Notes what it is asked, and answers what pr.sh reads.
GH = r"""#!/usr/bin/env bash
echo "$*" >>"$SAID"
case "$*" in
  "run list"*) [ -f "$RUNS" ] || exit 1; jq -r "${*: -1}" "$RUNS" ;;
  "run view"*) jq -r --arg id "$3" ".[] | select(.databaseId == (\$id | tonumber)) | ${*: -1}" "$RUNS" ;;
  *nameWithOwner*) echo one/two ;;
  *statusCheckRollup*) [ -f "$OPEN" ] || exit 1; jq -r "${*: -1}" "$OPEN"; [ ! -f "$OPEN.next" ] || mv "$OPEN.next" "$OPEN" ;;
  *headRefName*) for number in ${HEADS:-7}; do printf '%s\t%s\tslice\n' "$number" "$(git rev-parse slice)"; done ;;
  *autoMergeRequest*) echo "${AUTO:-on}" ;;
  *"--json state"*) echo MERGED ;;
  *"--json number"*) echo 7 ;;
  *rules/branches*) echo '["reviewed"]' ;;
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
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        self.env |= {"PATH": f"{self.top}:{os.environ['PATH']}", "SAID": str(self.said), "RUNS": str(self.top / "runs"),
                     "OPEN": str(self.top / "open"), "PR_WATCH_EVERY": "0",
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
        return ran.returncode, ran.stderr, self.said.read_text(), ran.stdout

    def test_ready_names_the_files_in_conflict_and_marks_nothing(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        self.main_moves("told")
        code, told, asked, _ = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 1, told)
        self.assertIn("pr:   told\n", told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertNotIn(marks, asked)

    def test_ready_marks_one_that_merges_though_main_moved(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        self.main_moves("other")
        code, told, asked, _ = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 0, told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertIn(marks, asked)

    def test_ready_marks_nothing_when_main_cannot_be_fetched(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        # The branch is still fetched, and its commit is what git fetched last.
        self.git("-C", str(self.top / "hub"), "update-ref", "-d", "refs/heads/main")
        code, told, asked, _ = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 1, told)
        self.assertIn("main couldn't be fetched", told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertNotIn(marks, asked)

    def ready(self, *runs, hours=1):
        """What `ready` says when main's completed runs, the newest first, are these: a conclusion, and each job's. They ended so
        many hours ago."""
        ended = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - hours * 3600 - 60))
        said = [{"databaseId": at, "conclusion": conclusion, "headSha": f"{at}" * 40, "url": f"https://example.test/run/{at}",
                 "updatedAt": ended,
                 "jobs": [{"name": name, "conclusion": how, "url": f"https://example.test/run/{at}/{name}"}
                          for name, how in jobs.items()]} for at, (conclusion, jobs) in enumerate(runs, 1)]
        (self.top / "runs").write_text(json.dumps(said))
        return self.marked()

    def marked(self):
        self.git("push", "-q", "origin", "slice")
        code, told, asked, _ = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 0, told)
        for marks in ("statuses", "pr ready", "pr merge"):
            self.assertIn(marks, asked)
        if "run list" in asked:
            self.assertLess(asked.index("run list"), asked.index("statuses"))
            self.assertIn("--branch main --workflow ci --status completed", asked)
        return told

    def test_ready_names_the_job_that_failed_on_main_and_marks_all_the_same(self):
        told = self.ready(("cancelled", {}), ("cancelled", {}), ("failure", {"test": "success", "stress (mikoshi)": "failure"}),
                          ("success", {"test": "success"}))
        self.assertIn("MAIN IS RED: its newest finished run of ios, at 33333333, failed", told)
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

    def test_ready_says_when_no_night_came(self):
        for conclusion, jobs in (("success", {"test": "success"}), ("failure", {"test": "failure"})):
            with self.subTest(conclusion=conclusion):
                self.assertIn("ended 27 hours ago, https://example.test/run/1;", self.ready((conclusion, jobs), hours=27))
                self.assertNotIn("NO NIGHT", self.ready((conclusion, jobs), hours=26))

    def test_ready_says_when_it_does_not_know_how_main_is(self):
        self.assertIn("isn't known", self.ready(("cancelled", {})))
        (self.top / "runs").unlink()
        self.assertIn("isn't known", self.marked())

    def test_ready_finds_the_pull_request_by_its_commit_from_any_folder(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        reviewed = self.git("rev-parse", "HEAD")
        self.git("switch", "-q", "--detach", "main")
        code, told, asked, _ = self.pr("ready", reviewed)
        self.assertEqual(code, 0, told)
        self.assertIn(f"pr merge 7 --auto --merge --match-head-commit {reviewed}", asked)

    def test_ready_marks_nothing_for_a_commit_that_is_not_the_head_of_one_pull_request(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        for heads, commit in (("7", self.git("rev-parse", "main")), ("7", self.git("rev-parse", "--short", "slice")),
                              ("7 8", self.git("rev-parse", "slice"))):
            with self.subTest(heads=heads, commit=commit):
                self.env["HEADS"] = heads
                code, told, asked, _ = self.pr("ready", commit)
                self.assertEqual(code, 2, told)
                for marks in ("statuses", "pr ready", "pr merge"):
                    self.assertNotIn(marks, asked)

    def test_ready_says_when_it_will_not_merge_by_itself(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice")
        self.env["AUTO"] = "off"
        code, told, _, _ = self.pr("ready", self.git("rev-parse", "HEAD"))
        self.assertEqual(code, 1, told)
        self.assertIn("auto-merge isn't on", told)

    def open(self, *turns):
        """What GitHub has open, at one look and at the next: a number, whether it conflicts, and each check's runs in order."""
        for at, ones in zip(("open", "open.next"), turns, strict=False):
            (self.top / at).write_text(json.dumps([
                {"number": number, "isDraft": draft, "mergeable": mergeable, "statusCheckRollup": [
                    {"workflowName": "ci", "name": name, "conclusion": how, "startedAt": str(run)}
                    for name, runs in checks.items() for run, how in enumerate(runs)]}
                for number, draft, mergeable, checks in ones]))

    def test_watch_ends_at_a_merge_and_moves_the_main_folder(self):
        self.main_moves("other")
        self.git("switch", "-q", "--detach", "slice")
        waits = (8, False, "MERGEABLE", {"test": [""]})
        self.open([(7, False, "MERGEABLE", {"test": ["CANCELLED", "SUCCESS"]}), waits], [waits])
        self.assertEqual(self.pr("watch")[0], 0)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.git("rev-parse", "main"))

    def test_watch_leaves_a_main_folder_that_holds_work(self):
        self.main_moves("other")
        self.git("switch", "-q", "--detach", "slice")
        (self.work / "told").write_text("not committed\n")
        self.open([(7, False, "MERGEABLE", {})], [])
        code, told, _, _ = self.pr("watch")
        self.assertEqual(code, 0, told)
        self.assertIn("stays where it is", told)
        self.assertEqual((self.work / "told").read_text(), "not committed\n")

    def test_watch_leaves_a_main_folder_where_a_heavy_job_runs(self):
        self.main_moves("other")
        self.git("switch", "-q", "--detach", "slice")
        (self.top / "bounded.sh").write_text("read -r _\n")
        job = subprocess.Popen(["bash", str(self.top / "bounded.sh")], cwd=self.work, stdin=subprocess.PIPE)
        self.addCleanup(job.wait, 20)
        self.addCleanup(job.stdin.close)
        self.open([(7, False, "MERGEABLE", {})], [])
        self.assertIn("stays where it is", self.pr("watch")[1])
        self.assertEqual(self.git("rev-parse", "HEAD"), self.git("rev-parse", "slice"))

    def test_watch_says_when_git_sees_no_conflict_where_github_does(self):
        self.write("told", "ours")
        self.git("push", "-q", "origin", "slice:refs/pull/7/head")
        self.open([(7, False, "CONFLICTING", {})])
        self.assertIn("git sees no conflict there", self.pr("watch")[3])
        self.main_moves("told")
        self.assertNotIn("git sees no conflict", self.pr("watch")[3])

    def test_watch_tells_a_merge_beside_a_failure(self):
        self.main_moves("other")
        self.git("switch", "-q", "--detach", "slice")
        self.open([(7, False, "MERGEABLE", {}), (8, False, "MERGEABLE", {})], [(8, False, "MERGEABLE", {"test": ["FAILURE"]})])
        self.assertEqual(self.pr("watch")[0], 1)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.git("rev-parse", "main"))

    def test_watch_ends_at_a_failure_or_a_conflict_and_passes_over_a_draft(self):
        draft = (6, True, "CONFLICTING", {"test": ["FAILURE"]})
        for one, code in (((7, False, "MERGEABLE", {"test": ["SUCCESS", "FAILURE"]}), 1), ((7, False, "CONFLICTING", {}), 1),
                          (draft, 2)):
            with self.subTest(one=one):
                self.open([draft, one])
                self.assertEqual(self.pr("watch")[0], code)

    def test_a_push_warns_of_a_conflict_and_is_made(self):
        self.write("told", "ours")
        self.main_moves("told")
        code, told, _, _ = self.pr()
        self.assertEqual(code, 0, told)
        self.assertIn("pr:   told\n", told)
        self.assertEqual(self.git("ls-remote", "origin", "slice").split()[0], self.git("rev-parse", "HEAD"))


if __name__ == "__main__":
    unittest.main()
