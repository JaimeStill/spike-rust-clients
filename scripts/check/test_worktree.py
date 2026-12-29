"""worktree.sh, on a repository and folders that each test makes: when it makes a folder, and when it removes one."""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOP = Path(__file__).resolve().parents[2]
SCRIPT = ".agent/scripts/worktree.sh"


@unittest.skipUnless(sys.platform == "linux", "worktree.sh is for Linux")
class Worktree(unittest.TestCase):
    def setUp(self):
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        top = Path(kept.name).resolve()
        self.origin, self.main = top / "origin", top / "main"
        (top / "mise").write_text(f'#!/usr/bin/env bash\necho "$*" >>"{top}/trusted"\n')
        (top / "mise").chmod(0o755)
        self.trusted = top / "trusted"
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        self.env |= {"PATH": f"{top}:{os.environ['PATH']}", "GIT_CONFIG_GLOBAL": os.devnull}
        for name in ("AUTHOR", "COMMITTER"):
            self.env |= {f"GIT_{name}_NAME": "fixture", f"GIT_{name}_EMAIL": "fixture@example.invalid"}
        self.git(top, "init", "-q", "-b", "main", str(self.main))
        for path in (SCRIPT, "scripts/at-rest.sh"):
            (self.main / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(TOP / path, self.main / path)
        (self.main / ".gitignore").write_text("/target/\n/.state/\n/.agent/*\n!/.agent/scripts/\n")
        for name in ("private-patterns.txt", "private-allowed.txt"):
            (self.main / ".agent" / name).write_text(name)
        self.git(self.main, "add", "-A")
        self.git(self.main, "commit", "-qm", "base")
        self.git(top, "clone", "-q", "--bare", str(self.main), str(self.origin))
        self.git(self.main, "remote", "add", "origin", str(self.origin))
        self.git(self.main, "fetch", "-q", "origin")
        self.git(self.main, "checkout", "-q", "--detach")

    def git(self, at, *args):
        return subprocess.run(["git", "-C", str(at), *args], check=True, env=self.env, capture_output=True, text=True,
                              timeout=20).stdout.strip()

    def ask(self, *words):
        run = subprocess.run([str(self.main / SCRIPT), *words], cwd=self.main, env=self.env, capture_output=True,
                             text=True, timeout=30, check=False)
        return run.returncode, run.stdout + run.stderr

    def folder(self, name):
        return self.main / ".agent/worktrees" / name

    def made(self, branch):
        code, out = self.ask("new", branch)
        self.assertEqual(code, 0, out)
        return self.folder(branch)

    def commit(self, branch):
        (self.folder(branch) / f"{branch}.txt").write_text(branch)
        self.git(self.folder(branch), "add", "-A")
        self.git(self.folder(branch), "commit", "-qm", branch)

    def merge(self, branch):
        """Merges a branch as GitHub does, by a commit of its own on origin's main."""
        self.git(self.main, "fetch", "-q", "origin")
        self.git(self.main, "checkout", "-q", "--detach", "origin/main")
        self.git(self.main, "merge", "-q", "--no-ff", "-m", "merge", branch)
        self.git(self.main, "push", "-q", "origin", "HEAD:main")

    def refuses(self, said, *words):
        code, out = self.ask(*words)
        self.assertEqual((code, said in out), (1, True), out)
        return out

    def test_a_new_folder_has_what_an_agent_needs(self):
        folder = self.made("one")
        self.assertEqual(self.git(folder, "rev-parse", "HEAD"), self.git(self.main, "rev-parse", "origin/main"))
        self.assertEqual(self.git(folder, "branch", "--show-current"), "one")
        for name in ("private-patterns.txt", "private-allowed.txt"):
            self.assertEqual((folder / ".agent" / name).read_text(), name)
        self.assertTrue((folder / ".agent/tmp").is_dir())
        self.assertEqual(self.trusted.read_text().splitlines(),
                         [f"trust --quiet {folder}/{name}" for name in ("mise.toml", "mise.agent.toml")])
        self.refuses("a branch one already", "new", "one")

    def as_many_as_build(self):
        """A branch for each that may build at once, as the script has it."""
        most = re.search(r"^MOST=(\d+)$", (TOP / SCRIPT).read_text(), re.MULTILINE)
        return [f"work-{n}" for n in range(int(most[1]))]

    def test_one_too_many_is_refused_whether_the_others_have_commits_or_not(self):
        others = self.as_many_as_build()
        for branch in others:
            self.made(branch)
        self.refuses(f"at most {len(others)}", "new", "more")
        for branch in others:
            self.commit(branch)
        self.refuses(f"at most {len(others)}", "new", "more")
        self.assertFalse(self.folder("more").exists())
        self.assertEqual(self.git(self.main, "branch", "--list", "more"), "")

    def test_one_that_was_merged_or_is_kept_isn_t_counted(self):
        others = self.as_many_as_build()
        for branch in others:
            self.made(branch)
            self.commit(branch)
        merged, kept = others[:2]
        self.merge(merged)
        self.made("for-merged")
        self.refuses(f"at most {len(others)}", "new", "more")
        self.assertEqual(self.ask("keep", kept, "a trial")[0], 0)
        self.made("for-kept")
        self.refuses("is kept: a trial", "done", kept)
        self.assertEqual(self.ask("keep", kept, "")[0], 0)
        self.refuses(f"at most {len(others)}", "new", "more")

    def test_done_removes_a_merged_folder_and_not_its_branch(self):
        folder = self.made("one")
        self.commit("one")
        self.merge("one")
        for path in ("target/debug/a", ".state/plan/b"):
            (folder / path).parent.mkdir(parents=True)
            (folder / path).touch()
        (folder / "target/CACHEDIR.TAG").touch()
        code, out = self.ask("done", "one")
        self.assertEqual(code, 0, out)
        self.assertFalse(folder.exists())
        self.assertTrue(self.git(self.main, "rev-parse", "--verify", "one"))

    def test_done_keeps_what_main_does_not_hold(self):
        folder = self.made("one")
        self.commit("one")
        self.refuses("doesn't hold one, 1 commits", "done", "one")
        self.merge("one")
        for path in ("new.txt", "one.txt"):
            before = (folder / path).read_text() if (folder / path).exists() else None
            (folder / path).write_text("changed")
            self.assertIn(path, self.refuses("isn't committed", "done", "one"))
            (folder / path).unlink() if before is None else (folder / path).write_text(before)
        self.assertTrue(folder.exists())

    def test_done_lists_what_git_ignores_and_waits_for_leave_to_remove_it(self):
        folder = self.made("one")
        paths = [".agent/scratch/notes.md", ".agent/private-allowed.txt", ".state/shots/a b.png"]
        for path in paths:
            (folder / path).parent.mkdir(parents=True, exist_ok=True)
            (folder / path).write_text("mine")
        out = self.refuses("nothing is removed", "done", "one")
        cited, rest = out.split("the rest, by folder:")
        self.assertIn("     1  .state/shots/\n", cited)
        for folder_of in (".agent/scratch/", ".agent/"):
            self.assertIn(f"     1  {folder_of}\n", rest)
        self.assertIn("holds 3 files", out)
        self.assertTrue((folder / paths[0]).exists())
        code, out = self.ask("done", "--with-files", "one")
        self.assertEqual((code, ".agent/scratch/" in out, folder.exists()), (0, True, False), out)

    def test_done_names_every_folder_however_many_files_there_are(self):
        folder = self.made("one")
        for path in [*(f".agent/scratch/a/{n}/x" for n in range(50)), *(f".state/look/b/c/{n}" for n in range(45)),
                     *(f".agent/tmp/{n}/x" for n in range(30))]:
            (folder / path).parent.mkdir(parents=True, exist_ok=True)
            (folder / path).touch()
        out = self.refuses("holds 125 files", "done", "one")
        cited, rest = out.split("the rest, by folder:")
        self.assertIn("    45  .state/look/b/\n", cited)
        self.assertIn("    50  .agent/scratch/a/\n", rest)
        self.assertIn("     1  .agent/tmp/29/\n", rest)
        for n in range(30, 60):
            (folder / f".agent/tmp/{n}").mkdir()
            (folder / f".agent/tmp/{n}/x").touch()
        self.assertIn("    60  .agent/tmp/\n", self.refuses("holds 155 files", "done", "one"))

    def test_a_folder_is_one_name(self):
        for folder in ("../two", "..", "a/../../two", "/two", "-two"):
            with self.subTest(folder=folder):
                self.refuses("isn't one folder's name", "new", "two", folder)
        self.assertEqual(self.git(self.main, "branch", "--list", "two"), "")

    def test_the_main_folder_is_never_removed(self):
        self.git(self.main, "checkout", "-q", "main")
        self.refuses("in the main folder", "done", "main")


if __name__ == "__main__":
    unittest.main()
