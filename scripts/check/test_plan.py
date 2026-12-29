"""The plan's table: diffs, each against the lines touched.py must print for it and the outputs plan.sh must write.

usage: python3 -I -m unittest discover -s scripts/check -p 'test_*.py'

Each row runs on a fixture repository, a small copy of this one's shape: a low, a middle and a top crate, one alone, and
the samples. A row applies its diff to the fixture's base commit; touched.py is run on the work as it stands, then
plan.sh on the commit, as CI runs it on a pull request's. The fixture lives under TMPDIR.
"""

import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOUCHED = os.path.join(HERE, "touched.py")
PLAN = os.path.join(HERE, "plan.sh")


def manifest(name, *paths, dev=""):
    deps = "".join(f'{os.path.basename(path)} = {{ path = "{path}" }}\n' for path in paths)
    return f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\n{deps}[dev-dependencies]\n{dev}'


FILES = {
    "native/Cargo.toml": '[workspace]\nresolver = "3"\n'
    'members = ["native-*", "../bakeoff/egui-android", "../bakeoff/egui-ios"]\n',
    "native/native-tokens/Cargo.toml": manifest("native-tokens"),
    "native/native-tokens/src/lib.rs": "",
    "native/native-tokens/sets/zen.toml": "",
    "native/native-egui/Cargo.toml": manifest("native-egui", dev='native-tokens = { path = "../native-tokens" }\n'),
    "native/native-egui/src/lib.rs": "",
    "native/native-egui/tests/it/main.rs": "",
    "native/native-alone/Cargo.toml": manifest("native-alone"),
    "native/native-alone/src/lib.rs": 'const A: &str = include_str!(\n    "../../../docs/shown.md"\n);\n',
    "native/native-alone/src/caf\u00e9.rs": "",
    "mikoshi/Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["mikoshi-app"]\n',
    "mikoshi/mikoshi-app/Cargo.toml": manifest("mikoshi-app", "../../native/native-egui"),
    "mikoshi/mikoshi-app/src/lib.rs": "",
    "bakeoff/README.md": "",
    "bakeoff/fixture/answer.md": "",
    "bakeoff/egui/Cargo.toml": "[workspace]\n" + manifest("bakeoff-egui"),
    "bakeoff/egui/src/lib.rs": "",
    "bakeoff/egui-android/Cargo.toml": manifest("bakeoff-egui-android", "../egui", "../../native/native-egui")
    .replace("[dependencies]", 'workspace = "../../native"\n[dependencies]'),
    "bakeoff/egui-android/src/lib.rs": "",
    "bakeoff/egui-ios/Cargo.toml": manifest("bakeoff-egui-ios", "../../native/native-egui")
    .replace("[dependencies]", 'workspace = "../../native"\n[dependencies]'),
    "bakeoff/egui-ios/src/lib.rs": "",
    "docs/notes.md": "",
    "docs/shown.md": "",
}

PHONES = ["dependent native bakeoff-egui-android", "dependent native bakeoff-egui-ios"]
APP = "dependent mikoshi mikoshi-app"
TOKENS = ["policy", "crate native native-tokens", "dependent native native-egui", APP, *PHONES]
EGUI = ["policy", "crate native native-egui", APP, *PHONES]
ALONE = ["policy", "crate native native-alone"]
NIGHT = ["all", "build android", "build bakeoff", "build ios"]


def git(repo, *args):
    subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True)


def append(path, text="\n"):
    """A change that adds `text` to the file at `path`, making it where it isn't there."""

    def change(repo):
        full = os.path.join(repo, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "a", encoding="utf-8") as f:
            f.write(text)

    return change


class Plan(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.mkdtemp(prefix="plan-")
        cls.addClassCleanup(shutil.rmtree, cls.dir)
        cls.base = os.path.join(cls.dir, "base")
        for path, text in FILES.items():
            append(path, text)(cls.base)
        git(cls.base, "init", "-q", "-b", "main")
        git(cls.base, "config", "user.name", "fixture")
        git(cls.base, "config", "user.email", "fixture@example.invalid")
        git(cls.base, "add", "-A")
        git(cls.base, "commit", "-qm", "base")

    def repo(self):
        repo = tempfile.mkdtemp(dir=self.dir)
        shutil.copytree(self.base, repo, dirs_exist_ok=True)
        return repo

    def plan(self, repo, event="pull_request", script=PLAN, **said):
        """What plan.sh writes, by name, or None where it fails."""
        env = dict(os.environ, GITHUB_EVENT_NAME=event) | said
        run = subprocess.run(["bash", script], cwd=repo, env=env, capture_output=True, text=True, check=False)
        if run.returncode != 0:
            return None
        head, plan, rest = run.stdout.partition("PLAN\n")[0], *run.stdout.partition("PLAN\n")[2].split("PLAN\n")
        self.assertEqual(head, "plan<<")
        return {"plan": sorted(plan.split("\n")[:-1])} | dict(line.split("=") for line in rest.splitlines())

    def check(self, change, lines):
        """Applies `change` to the fixture, and holds touched.py's lines and plan.sh's outputs to `lines`."""
        repo = self.repo()
        change(repo)
        found = subprocess.run(["python3", "-I", TOUCHED, "HEAD"], cwd=repo, capture_output=True, text=True, check=True)
        self.assertEqual(sorted(found.stdout.splitlines()), sorted(lines), "touched.py on the work as it stands")
        git(repo, "add", "-A")
        git(repo, "commit", "-qm", "change")
        outputs = self.plan(repo)
        yes = {True: "true", False: "false"}
        self.assertEqual([line for line in outputs.pop("plan") if line], sorted(lines), "plan.sh on the commit")
        self.assertEqual(outputs, {
            "rust": yes[any(line.startswith(("all", "crate ", "dependent ")) for line in lines)],
            "policy": yes["all" in lines or "policy" in lines],
            **{name: yes[f"build {name}" in lines] for name in ("bakeoff", "android", "ios")},
        })

    def rows(self, lines, *paths):
        for path in paths:
            with self.subTest(path=path):
                self.check(append(path), lines)

    def test_a_crate_and_those_that_depend_on_it(self):
        self.rows(TOKENS, "native/native-tokens/src/lib.rs", "native/native-tokens/sets/zen.toml")
        self.rows(EGUI, "native/native-egui/src/lib.rs", "native/native-egui/tests/it/main.rs")
        self.rows(["policy", "crate mikoshi mikoshi-app"], "mikoshi/mikoshi-app/src/lib.rs")

    def test_a_new_file_and_a_name_outside_ascii(self):
        self.rows(ALONE, "native/native-alone/src/new.rs", "native/native-alone/src/caf\u00e9.rs")

    def test_a_file_moved_or_deleted_changes_the_crate_it_left(self):
        self.check(lambda repo: git(repo, "mv", "native/native-tokens/sets/zen.toml", "docs/zen.toml"), TOKENS)
        self.check(lambda repo: git(repo, "rm", "-q", "native/native-alone/src/caf\u00e9.rs"), ALONE)

    def test_a_workspace_manifest_or_lock_is_every_crate_of_it(self):
        crates = ["bakeoff-egui-android", "bakeoff-egui-ios", "native-alone", "native-egui", "native-tokens"]
        self.rows(["policy", APP, *(f"crate native {name}" for name in crates)],
                  "native/Cargo.toml", "native/Cargo.lock")
        self.rows(["policy", "crate mikoshi mikoshi-app"], "mikoshi/Cargo.lock")

    def test_a_sample_is_built_by_its_workflow(self):
        self.rows(["policy", "build bakeoff", "dependent native bakeoff-egui-android"],
                  "bakeoff/egui/src/lib.rs", "bakeoff/egui/Cargo.lock", "bakeoff/egui/steps/keys.txt")
        self.rows(["policy", "build ios", "crate native bakeoff-egui-ios"], "bakeoff/egui-ios/ci/build.sh")
        for name in ("bakeoff", "android", "ios"):
            self.rows(["policy", f"build {name}"], f".github/workflows/{name}.yml")

    def test_scripts_and_bans_are_the_policy_steps_alone(self):
        self.rows(["policy"], ".agent/scripts/look.sh", ".agent/mise-tasks/pr", "scripts/lint-private.sh",
                  "scripts/hooks/pre-push", "mise-tasks/crate/new", "native/deny.toml")
        self.rows(["policy"], "scripts/check/test_plan.py", "scripts/check/rules_names.py", "scripts/check/ignored.py",
                  "scripts/check/deps.sh", "scripts/check/names.sh", "scripts/check/sound.sh", "scripts/check/targets.sh")

    def test_a_document_is_nothing_unless_a_source_includes_it(self):
        self.rows([], "docs/notes.md", "README.md", "bakeoff/README.md", ".claude/agents/scout.md")
        self.rows(["all"], "docs/shown.md")

    def test_what_it_does_not_know_is_everything(self):
        self.rows(["all"], "scripts/check/lint.sh", "scripts/check/touched.py", "scripts/check/workspaces.sh",
                  "scripts/check/plan.sh", ".github/workflows/ci.yml", ".github/workflows/new.yml",
                  "mise.toml", ".cargo/config.toml", ".config/nextest.toml", "clippy.toml", ".gitattributes",
                  "bakeoff/fixture/answer.md", "native/stray.rs", "new/thing.txt")
        self.check(lambda repo: git(repo, "rm", "-rq", "native/native-alone"), ["all"])

    def test_a_night_checks_everything_unless_this_commit_passed(self):
        gh = tempfile.mkdtemp(dir=self.dir)
        # Finds a run that passed for the commit `old` alone. For `lost` GitHub doesn't answer.
        append("gh", '#!/usr/bin/env bash\ncase "$*" in *"--workflow ios --branch main --commit old --status success"*) echo a-run ;;'
                     ' *"--commit lost"*) echo a-run; exit 1 ;; esac\n')(gh)
        os.chmod(os.path.join(gh, "gh"), 0o755)
        path = f"{gh}:{os.environ['PATH']}"
        for event, commit, runs in (("schedule", "new", True), ("schedule", "lost", True), ("schedule", "old", False),
                                    ("workflow_dispatch", "old", True)):
            with self.subTest(event=event, commit=commit):
                outputs = self.plan(self.repo(), event=event, GITHUB_SHA=commit, PATH=path, GITHUB_WORKFLOW="ios")
                self.assertEqual([line for line in outputs.pop("plan") if line], NIGHT if runs else [])
                self.assertEqual(set(outputs.values()), {"true" if runs else "false"})

    def test_a_plan_that_fails_or_cant_be_read_fails_the_step(self):
        for text in ("import sys; sys.exit(1)", "print('sample egui')"):
            with self.subTest(touched=text):
                scripts = tempfile.mkdtemp(dir=self.dir)
                shutil.copy(PLAN, scripts)
                append("touched.py", text)(scripts)
                self.assertIsNone(self.plan(self.repo(), script=os.path.join(scripts, "plan.sh")))


if __name__ == "__main__":
    unittest.main()
