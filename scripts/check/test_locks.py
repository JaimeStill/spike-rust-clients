"""locks.sh refuses a commit with a stale lock file, and doesn't take a crate that this machine lacks for one."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parent.parent / "locks.sh"
MANIFEST = '[package]\nname = "one"\nversion = "0.1.0"\nedition = "2024"\n'


class Locks(unittest.TestCase):
    def setUp(self):
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        self.top = Path(kept.name).resolve() / "work"
        # A home of its own for Cargo, with no crate in it.
        self.env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        self.env |= {"CARGO_HOME": f"{kept.name}/cargo", "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null"}
        for who in ("AUTHOR", "COMMITTER"):
            self.env |= {f"GIT_{who}_NAME": "a", f"GIT_{who}_EMAIL": "a@example.test"}
        for workspace in ("native", "mikoshi"):
            self.write(f"{workspace}/src/lib.rs", "")
            self.write(f"{workspace}/Cargo.toml", MANIFEST)
        self.write("scripts/locks.sh", ASKED.read_text())
        (self.top / "scripts/locks.sh").chmod(0o755)
        self.run_in("git", "init", "-q")
        for workspace in ("native", "mikoshi"):
            self.run_in("cargo", "generate-lockfile", "--offline", "--manifest-path", f"{workspace}/Cargo.toml")

    def write(self, path, text):
        (self.top / path).parent.mkdir(parents=True, exist_ok=True)
        (self.top / path).write_text(text)

    def run_in(self, *words):
        subprocess.run(words, cwd=self.top, env=self.env, check=True, capture_output=True, timeout=30)

    def ask(self, *paths):
        self.run_in("git", "add", *(paths or ["."]))
        self.run_in("git", "commit", "-qm", "x")
        asked = subprocess.run(["scripts/locks.sh", "HEAD"], cwd=self.top, env=self.env, capture_output=True, text=True, timeout=60)
        self.assertEqual(list((self.top / ".agent/tmp").iterdir()), [])
        return asked.returncode, asked.stderr

    def test_one_that_is_up_to_date_passes(self):
        self.assertEqual(self.ask(), (0, ""))

    def test_a_stale_one_is_refused_though_the_folder_holds_its_update(self):
        self.write("mikoshi/two/src/lib.rs", "")
        self.write("mikoshi/two/Cargo.toml", MANIFEST.replace("one", "two"))
        self.write("mikoshi/Cargo.toml", MANIFEST + '[dependencies]\ntwo = { path = "two" }\n')
        self.run_in("cargo", "metadata", "--offline", "--format-version", "1", "--manifest-path", "mikoshi/Cargo.toml")
        code, told = self.ask("native", "scripts", "mikoshi/src", "mikoshi/two", "mikoshi/Cargo.toml")
        self.assertEqual(code, 1)
        self.assertIn("mikoshi/Cargo.lock", told)
        self.assertNotIn("native/Cargo.lock", told)
        self.assertEqual(self.ask("mikoshi/Cargo.lock"), (0, ""))

    def test_a_crate_that_was_never_fetched_is_no_stale_lock(self):
        self.write("native/Cargo.toml", MANIFEST + '[dependencies]\nnot-fetched = "1"\n')
        code, told = self.ask()
        self.assertEqual(code, 0)
        self.assertIn("isn't known", told)
        self.assertNotIn("isn't up to date", told)

    def test_no_answer_in_time_is_no_stale_lock_and_no_bad_manifest(self):
        slow = self.top.parent / "bin/timeout"
        slow.parent.mkdir()
        slow.write_text("#!/bin/sh\nexit 124\n")
        slow.chmod(0o755)
        self.env["PATH"] = f"{slow.parent}:{self.env['PATH']}"
        code, told = self.ask()
        self.assertEqual(code, 0)
        self.assertIn("isn't known", told)
        self.assertNotIn("can't read", told)

    def test_a_manifest_that_cargo_cannot_read_is_refused(self):
        self.write("native/Cargo.toml", "[package\n")
        code, told = self.ask()
        self.assertEqual(code, 1)
        self.assertIn("can't read native/", told)


if __name__ == "__main__":
    unittest.main()
