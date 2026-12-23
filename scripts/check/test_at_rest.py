"""at-rest.sh refuses while a heavy job is on the same work, and only then."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parent.parent / "at-rest.sh"


class AtRest(unittest.TestCase):
    def setUp(self):
        # A repository of its own, whatever git's variables say of the one a hook runs in.
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        self.main = Path(kept.name).resolve() / "main"
        self.tree = self.main / "trees" / "one"
        self.git("init", "-q", str(self.main))
        self.git("-C", str(self.main), "-c", "user.name=t", "-c", "user.email=t@example.invalid",
                 "-c", "core.hooksPath=/dev/null", "commit", "-q", "--allow-empty", "-m", "first")
        self.git("-C", str(self.main), "worktree", "add", "-q", str(self.tree))
        (self.tree / "deep").mkdir()
        self.job = Path(kept.name) / "bounded.sh"
        self.job.write_text("echo on\nread -r _\n")

    def git(self, *words):
        subprocess.run(["git", *words], check=True, env=self.env, timeout=20)

    def start(self, folder):
        job = subprocess.Popen(["bash", str(self.job), "work"], cwd=folder, env=self.env,
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.addCleanup(job.stdout.close)
        self.addCleanup(job.communicate, b"\n", 10)
        self.assertEqual(job.stdout.readline(), b"on\n")

    def is_at_rest(self, folder, **more):
        asked = subprocess.run([str(ASKED), str(folder)], env=self.env | more, capture_output=True, timeout=20)
        return asked.returncode == 0

    def test_nothing_runs(self):
        self.assertTrue(self.is_at_rest(self.main))
        self.assertTrue(self.is_at_rest(self.tree))

    def test_a_job_in_a_worktree_holds_that_one_alone(self):
        self.start(self.tree / "deep")
        self.assertFalse(self.is_at_rest(self.tree))
        self.assertTrue(self.is_at_rest(self.main), "the worktree stands beneath the main folder")

    def test_a_job_in_the_main_folder_holds_that_one_alone(self):
        self.start(self.main)
        self.assertFalse(self.is_at_rest(self.main))
        self.assertTrue(self.is_at_rest(self.tree))

    def test_a_hook_is_answered_the_same(self):
        self.start(self.tree / "deep")
        self.assertFalse(self.is_at_rest(self.tree, GIT_DIR=str(self.main / ".git" / "worktrees" / "one")))
        self.assertTrue(self.is_at_rest(self.main, GIT_DIR=str(self.main / ".git")))


if __name__ == "__main__":
    unittest.main()
