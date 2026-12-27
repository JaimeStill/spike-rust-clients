"""Each step runs in both workspaces and fails when either did, by the steps' own scripts and a cargo that is a stand-in."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
# Notes each run by its workspace, and fails in those that $FAILS names, each with a code of its own. Its metadata has one crate in each.
CARGO = """#!/usr/bin/env bash
workspace=${PWD##*/}
if [ "$1" = metadata ]; then
  printf '{"workspace_members":["id"],"packages":[{"id":"id","name":"%s-one"}],"resolve":{"nodes":[{"id":"id","features":[]}]}}' "$workspace"
  exit
fi
echo "$workspace $1" >>"$SAID"
[[ "$FAILS" != *"$workspace"* ]] || { [ "$workspace" = native ] && exit 137 || exit 100; }
"""


class Workspaces(unittest.TestCase):
    def run_step(self, fails, *step, only=None):
        """The step's exit, and the runs of cargo it made."""
        with tempfile.TemporaryDirectory() as top:
            said, plan = Path(top, "said"), Path(top, "plan")
            Path(top, "cargo").write_text(CARGO)
            Path(top, "cargo").chmod(0o755)
            plan.write_text("crate native native-one\ncrate mikoshi mikoshi-one\n")
            said.touch()
            env = os.environ | {"PATH": f"{top}:{os.environ['PATH']}", "SAID": str(said), "FAILS": fails}
            env.pop("CHECK_WORKSPACE", None)
            env |= {"CHECK_WORKSPACE": only} if only else {}
            command = [str(plan) if word == "PLAN" else word for word in step]
            ran = subprocess.run([HERE / command[0], *command[1:]], env=env, capture_output=True, timeout=30, check=False)
            return ran.returncode, said.read_text().splitlines()

    def test_a_job_for_one_workspace_runs_that_one_alone_and_a_wrong_name_fails(self):
        self.assertEqual(self.run_step("", "stress.sh", only="native"), (0, ["native nextest"]))
        self.assertEqual(self.run_step("mikoshi", "stress.sh", only="mikoshi"), (100, ["mikoshi nextest"]))
        code, runs = self.run_step("", "stress.sh", only="nativ")
        self.assertEqual((code != 0, runs), (True, []))

    def test_a_failure_in_one_workspace_neither_stops_the_other_nor_is_lost(self):
        for step, run in ((["stress.sh"], "nextest"), (["test.sh"], "nextest"), (["layered.sh", "test", "PLAN"], "nextest"),
                          (["layered.sh", "lint", "PLAN"], "clippy"), (["layered.sh", "docs", "PLAN"], "doc")):
            for fails, code in (("native", 137), ("mikoshi", 100), ("native mikoshi", 137), ("", 0)):
                with self.subTest(step=step, fails=fails):
                    self.assertEqual(self.run_step(fails, *step), (code, [f"native {run}", f"mikoshi {run}"]))
