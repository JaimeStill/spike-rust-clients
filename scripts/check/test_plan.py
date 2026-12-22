"""The plan's table: diffs, each against the lines touched.py must print for it and the outputs plan.sh must write.

usage: python3 -I -m unittest discover -s scripts/check -p 'test_*.py'

Each row runs on a fixture repository, a small copy of this one's shape: two workspaces whose crates depend on each
other across them, samples in bakeoff/, a file outside any package that packages include_str!, and the files the
check reads. A row applies its diff to the fixture's base commit; touched.py is run on the work as it stands, then on
the commit, as CI's plan job runs it, and plan.sh on that commit as a pull request's. The fixture lives under TMPDIR.
"""

import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOUCHED = os.path.join(HERE, "touched.py")
PLAN = os.path.join(HERE, "plan.sh")


def manifest(name, deps="", rest=""):
    return f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n{deps}\n{rest}'


ANSWER = 'pub const ANSWER: &str = include_str!("{}");\n'
FILES = {
    "native/Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["native-*"]\n',
    "native/native-tokens/Cargo.toml": manifest("native-tokens"),
    "native/native-tokens/src/lib.rs": "mod editor;\n",
    "native/native-tokens/src/editor.rs": "",
    "native/native-tokens/sets/zen.toml": "",
    "native/native-egui/Cargo.toml": manifest(
        "native-egui",
        'native-tokens = { path = "../native-tokens" }',
        '[features]\ntesting = []\n\n[[test]]\nname = "frame"\nrequired-features = ["testing"]\n',
    ),
    "native/native-egui/src/lib.rs": "",
    "native/native-egui/tests/frame.rs": "",
    "native/native-egui/tests/plain.rs": "",
    "native/native-components/Cargo.toml": manifest(
        "native-components",
        'native-egui = { path = "../native-egui" }',
        '[dev-dependencies]\nnative-egui = { path = "../native-egui", features = ["testing"] }\n',
    ),
    "native/native-components/src/lib.rs": "",
    "native/native-components/tests/touch.rs": "",
    "native/native-components/tests/reading/mod.rs": ANSWER.format("../../../../bakeoff/fixture/answer.md"),
    "native/native-router/Cargo.toml": manifest("native-router"),
    "native/native-router/src/lib.rs": "",
    "mikoshi/Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["mikoshi-app"]\n',
    "mikoshi/mikoshi-app/Cargo.toml": manifest(
        "mikoshi-app", 'native-components = { path = "../../native/native-components" }'
    ),
    "mikoshi/mikoshi-app/src/lib.rs": "",
    "bakeoff/fixture/answer.md": "An answer.\n",
    "bakeoff/egui/Cargo.toml": "[workspace]\n\n" + manifest("bakeoff-egui"),
    "bakeoff/egui/src/lib.rs": ANSWER.format("../../fixture/answer.md"),
    "bakeoff/egui-android/Cargo.toml": "[workspace]\n\n" + manifest("bakeoff-egui-android"),
    "bakeoff/egui-android/src/lib.rs": ANSWER.format("../../fixture/answer.md"),
    "bakeoff/egui-ios/Cargo.toml": "[workspace]\n\n"
    + manifest("bakeoff-egui-ios", 'native-egui = { path = "../../native/native-egui" }'),
    "bakeoff/egui-ios/src/lib.rs": "",
    "bakeoff/gpui/Cargo.toml": "[workspace]\n\n" + manifest("bakeoff-gpui"),
    "bakeoff/gpui/src/lib.rs": "",
    ".github/workflows/ci.yml": "",
    ".github/workflows/bakeoff.yml": "",
    ".github/workflows/android.yml": "",
    ".github/workflows/ios.yml": "",
    "scripts/check/lint.sh": "",
    "clippy.toml": "",
    "rustfmt.toml": "",
    "mise.toml": "",
    ".cargo/config.toml": "",
    ".config/nextest.toml": "",
    "docs/notes.md": "",
}

EVERY_CRATE = [
    "crate native native-components",
    "crate native native-egui",
    "crate native native-router",
    "crate native native-tokens",
    "crate mikoshi mikoshi-app",
]
ABOVE_TOKENS = [
    "crate native native-tokens",
    "dependent native native-components",
    "dependent native native-egui",
    "dependent mikoshi mikoshi-app",
    "build bakeoff egui-ios",
    "build ios egui-ios",
    "policy",
    "wasm",
]


def git(repo, *args):
    subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True)


def write(repo, path, text):
    full = os.path.join(repo, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w") as f:
        f.write(text)


def append(repo, path, text):
    with open(os.path.join(repo, path), "a") as f:
        f.write(text)


class Plan(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.mkdtemp(prefix="plan-")
        cls.base = os.path.join(cls.dir, "base")
        for path, text in FILES.items():
            write(cls.base, path, text)
        git(cls.base, "init", "-q", "-b", "main")
        git(cls.base, "add", "-A")
        git(cls.base, "-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid", "commit", "-qm", "base")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.dir)

    def repo(self):
        repo = tempfile.mkdtemp(prefix=self.id().rsplit(".", 1)[-1] + "-", dir=self.dir)
        subprocess.run(["git", "clone", "-q", self.base, repo], check=True, capture_output=True)
        git(repo, "config", "user.name", "fixture")
        git(repo, "config", "user.email", "fixture@example.invalid")
        return repo

    def touched(self, repo, base):
        out = subprocess.run(
            ["python3", "-I", TOUCHED, base], cwd=repo, check=True, capture_output=True, text=True
        ).stdout
        return sorted(out.splitlines())

    def plan(self, repo, event="pull_request"):
        env = dict(os.environ, GITHUB_EVENT_NAME=event)
        out = subprocess.run(["bash", PLAN], cwd=repo, env=env, check=True, capture_output=True, text=True).stdout
        outputs, lines = {}, iter(out.splitlines())
        for line in lines:
            if line == "plan<<PLAN":
                outputs["plan"] = "\n".join(iter(lambda: next(lines), "PLAN"))
            else:
                key, value = line.split("=", 1)
                outputs[key] = value
        return outputs

    def check(self, change, lines, rust, policy, samples="[]", android="false", ios="false"):
        """Applies `change` to a fresh clone, and holds touched.py's lines and plan.sh's outputs to those given."""
        repo = self.repo()
        change(repo)
        self.assertEqual(self.touched(repo, "HEAD"), sorted(lines), "touched.py on the work as it stands")
        git(repo, "add", "-A")
        git(repo, "commit", "-qm", "change")
        self.assertEqual(self.touched(repo, "HEAD^1"), sorted(lines), "touched.py on the commit")
        outputs = self.plan(repo)
        self.assertEqual(sorted(outputs["plan"].splitlines()) if outputs["plan"] else [], sorted(lines))
        self.assertEqual(
            {k: outputs[k] for k in ("rust", "policy", "samples", "android", "ios")},
            {"rust": rust, "policy": policy, "samples": samples, "android": android, "ios": ios},
        )

    # Finding 1: a rename is the deletion of its old path, whose package changed, and the addition of its new one.

    def test_moving_the_fixture_out_reaches_its_readers(self):
        self.check(
            lambda r: git(r, "mv", "bakeoff/fixture/answer.md", "docs/answer.md"),
            [
                "crate native native-components",
                "dependent mikoshi mikoshi-app",
                "build bakeoff egui",
                "build android egui-android",
            ],
            rust="true",
            policy="false",
            samples='["egui"]',
            android="true",
        )

    def test_moving_a_source_out_of_its_crate_changes_the_crate(self):
        self.check(lambda r: git(r, "mv", "native/native-tokens/src/editor.rs", "docs/moved.rs"), ABOVE_TOKENS,
                   rust="true", policy="true", samples='["egui-ios"]', ios="true")

    def test_deleting_a_file_and_adding_it_elsewhere_changes_its_crate(self):
        def change(r):
            git(r, "rm", "-q", "native/native-tokens/sets/zen.toml")
            write(r, "docs/zen.toml", "")

        self.check(change, ABOVE_TOKENS, rust="true", policy="true", samples='["egui-ios"]', ios="true")

    # Finding 2: what every crate is built or checked with.

    def test_the_top_clippy_settings_check_every_crate(self):
        self.check(lambda r: append(r, "clippy.toml", "x = 1\n"),
                   [*EVERY_CRATE, "policy", "build bakeoff egui-ios", "build ios egui-ios", "wasm"],
                   rust="true", policy="true", samples='["egui-ios"]', ios="true")

    def test_the_top_format_settings_check_every_crate(self):
        self.check(lambda r: append(r, "rustfmt.toml", "x = 1\n"),
                   [*EVERY_CRATE, "policy", "build bakeoff egui-ios", "build ios egui-ios", "wasm"],
                   rust="true", policy="true", samples='["egui-ios"]', ios="true")

    def test_the_toolchain_and_cargo_settings_reach_the_policy(self):
        for path in ("mise.toml", ".cargo/config.toml", ".config/nextest.toml"):
            with self.subTest(path=path):
                self.check(lambda r: append(r, path, "# x\n"),
                           [*EVERY_CRATE, "policy", "build bakeoff egui-ios", "build ios egui-ios", "wasm"],
                           rust="true", policy="true", samples='["egui-ios"]', ios="true")

    # Finding 3: a test file of a crate that is checked only as a dependent is still linted, by its own line.

    def test_a_dependents_test_file_keeps_its_line(self):
        def change(r):
            append(r, "native/native-egui/src/lib.rs", "// x\n")
            append(r, "native/native-components/tests/touch.rs", "// x\n")

        self.check(
            change,
            [
                "crate native native-egui",
                "dependent native native-components",
                "testfile native native-components touch",
                "dependent mikoshi mikoshi-app",
                "build bakeoff egui-ios",
                "build ios egui-ios",
                "policy",
            ],
            rust="true",
            policy="true",
            samples='["egui-ios"]',
            ios="true",
        )

    # Finding 4: a test file cargo can't name alone is a change to its crate.

    def test_deleting_a_test_file_changes_its_crate(self):
        self.check(
            lambda r: git(r, "rm", "-q", "native/native-components/tests/touch.rs"),
            ["crate native native-components", "dependent mikoshi mikoshi-app", "policy"],
            rust="true",
            policy="true",
        )

    def test_a_test_with_required_features_changes_its_crate(self):
        self.check(
            lambda r: append(r, "native/native-egui/tests/frame.rs", "// x\n"),
            [
                "crate native native-egui",
                "dependent native native-components",
                "dependent mikoshi mikoshi-app",
                "build bakeoff egui-ios",
                "build ios egui-ios",
                "policy",
            ],
            rust="true",
            policy="true",
            samples='["egui-ios"]',
            ios="true",
        )

    def test_a_plain_test_file_is_its_binary_alone(self):
        self.check(
            lambda r: append(r, "native/native-egui/tests/plain.rs", "// x\n"),
            ["testfile native native-egui plain", "policy"],
            rust="true",
            policy="true",
        )

    # Finding 7: who reads a file outside its package, and which workflow builds which sample, each have one owner.

    def test_a_new_reader_of_the_fixture_is_found_in_its_source(self):
        def change(r):
            write(r, "native/native-router/src/lib.rs", ANSWER.format("../../../bakeoff/fixture/answer.md"))
            git(r, "add", "-A")
            git(r, "commit", "-qm", "a reader")
            append(r, "bakeoff/fixture/answer.md", "More.\n")

        repo = self.repo()
        change(repo)
        self.assertIn("crate native native-router", self.touched(repo, "HEAD"))

    def test_an_include_the_scan_cant_read_fails_the_plan(self):
        repo = self.repo()
        write(repo, "native/native-router/src/lib.rs", 'const A: &str = include_str!(concat!("a", ".md"));\n')
        run = subprocess.run(["python3", "-I", TOUCHED, "HEAD"], cwd=repo, capture_output=True, text=True)
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("native/native-router/src/lib.rs", run.stderr)

    def test_the_bakeoff_workflow_builds_every_desktop_sample(self):
        self.check(
            lambda r: append(r, ".github/workflows/bakeoff.yml", "# x\n"),
            ["build bakeoff egui", "build bakeoff egui-ios", "build bakeoff gpui", "policy"],
            rust="false",
            policy="true",
            samples='["egui","egui-ios","gpui"]',
        )

    def test_the_phone_workflows_build_their_own_sample(self):
        self.check(lambda r: append(r, ".github/workflows/android.yml", "# x\n"), ["build android egui-android", "policy"],
                   rust="false", policy="true", android="true")
        self.check(lambda r: append(r, ".github/workflows/ios.yml", "# x\n"), ["build ios egui-ios", "policy"],
                   rust="false", policy="true", ios="true")

    # Finding 5: a plan that failed, or that says what no job reads, fails plan.sh, and so the gates.

    def test_a_plan_that_fails_or_cant_be_read_fails_the_plan_step(self):
        repo = self.repo()
        for name, script in (("failed", "import sys; sys.exit(1)"), ("unread", "print('sample egui')")):
            with self.subTest(touched=name):
                scripts = tempfile.mkdtemp(dir=self.dir)
                shutil.copy(PLAN, scripts)
                write(scripts, "touched.py", script)
                env = dict(os.environ, GITHUB_EVENT_NAME="pull_request")
                run = subprocess.run(["bash", os.path.join(scripts, "plan.sh")], cwd=repo, env=env,
                                     capture_output=True, text=True)
                self.assertNotEqual(run.returncode, 0)
                self.assertNotIn("samples=", run.stdout)

    # What stays as it was.

    def test_a_change_to_the_check_checks_everything(self):
        builds = ["build android egui-android", "build bakeoff egui", "build bakeoff egui-ios", "build bakeoff gpui",
                  "build ios egui-ios"]
        self.check(lambda r: append(r, "scripts/check/lint.sh", "# x\n"), ["all", "policy", *builds], rust="true",
                   policy="true", samples='["egui","egui-ios","gpui"]', android="true", ios="true")

    def test_a_document_alone_checks_nothing(self):
        self.check(lambda r: append(r, "docs/notes.md", "x\n"), [], rust="false", policy="false")

    def test_a_push_checks_everything(self):
        outputs = self.plan(self.repo(), event="push")
        self.assertEqual(outputs["plan"].splitlines()[0], "all")
        self.assertEqual(
            (outputs["rust"], outputs["policy"], outputs["samples"], outputs["android"], outputs["ios"]),
            ("true", "true", '["egui","egui-ios","gpui"]', "true", "true"),
        )


if __name__ == "__main__":
    unittest.main()
