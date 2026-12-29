"""targets.sh with crates named lints each in the workspace that has it, and refuses a name that none has.

Cargo is a stand-in here, that says where it was called and with what.
"""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


class Targets(unittest.TestCase):
    def setUp(self):
        kept = tempfile.TemporaryDirectory()
        self.addCleanup(kept.cleanup)
        self.top = Path(kept.name).resolve()
        for crate in ("native/a", "native/b", "mikoshi/c", "bakeoff/d"):
            (self.top / crate).mkdir(parents=True)
            (self.top / crate / "Cargo.toml").touch()
        (self.top / "scripts/check").mkdir(parents=True)
        for script in ("targets.sh", "workspaces.sh"):
            shutil.copy(HERE / script, self.top / "scripts/check")
        cargo = self.top / "bin/cargo"
        cargo.parent.mkdir()
        cargo.write_text('#!/usr/bin/env bash\necho "${PWD##*/} $*"\n')
        cargo.chmod(0o755)

    def linted(self, *crates):
        env = {name: value for name, value in os.environ.items() if name not in ("CI", "CHECK_WORKSPACE")}
        run = subprocess.run(["bash", self.top / "scripts/check/targets.sh", *crates], capture_output=True, text=True,
                             env=env | {"PATH": f"{self.top}/bin:{os.environ['PATH']}"}, timeout=20, check=False)
        return run.returncode, run.stdout.splitlines(), run.stderr

    def test_each_crate_is_linted_in_its_workspace_for_both_systems(self):
        code, ran, _ = self.linted("a", "c", "b")
        self.assertEqual(code, 0)
        self.assertEqual(ran, [
            f"{workspace} clippy --all-targets --locked --target {target} {crates} -- -D warnings"
            for target in ("aarch64-apple-darwin", "x86_64-pc-windows-msvc")
            for workspace, crates in (("native", "-p a -p b"), ("mikoshi", "-p c"))])

    def test_a_name_that_no_workspace_has_is_refused_before_anything_runs(self):
        for crates in (["check"], ["d"], ["a", "check"]):
            with self.subTest(crates=crates):
                code, ran, why = self.linted(*crates)
                self.assertEqual((code, ran), (2, []))
                self.assertIn(f"no workspace has a crate {crates[-1]}", why)


if __name__ == "__main__":
    unittest.main()
