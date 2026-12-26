"""pr.sh says when a branch can't merge with main: `ready` marks nothing then, and a push warns. GitHub is a stand-in."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parents[2] / ".agent/scripts/pr.sh"
# Notes what it is asked, and answers what pr.sh reads.
GH = """#!/usr/bin/env bash
echo "$*" >>"$SAID"
case "$*" in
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
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        self.env |= {"PATH": f"{self.top}:{os.environ['PATH']}", "SAID": str(self.said), "GIT_CONFIG_GLOBAL": "/dev/null",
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

    def test_a_push_warns_of_a_conflict_and_is_made(self):
        self.write("told", "ours")
        self.main_moves("told")
        code, told, _ = self.pr()
        self.assertEqual(code, 0, told)
        self.assertIn("pr:   told\n", told)
        self.assertEqual(self.git("ls-remote", "origin", "slice").split()[0], self.git("rev-parse", "HEAD"))


if __name__ == "__main__":
    unittest.main()
