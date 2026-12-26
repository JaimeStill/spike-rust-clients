"""The table of what .agent/scripts/guard_heavy.py refuses and lets through."""

import importlib.util
import json
import pathlib
import re
import subprocess
import unittest

SOURCE = pathlib.Path(__file__).parents[2] / ".agent/scripts/guard_heavy.py"
SPEC = importlib.util.spec_from_file_location("guard_heavy", SOURCE)
GUARD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(GUARD)

REFUSED = {
    "cargo test": "cargo test",
    "cd native && cargo build -j 8 --locked": "cargo build",
    "cd native; CARGO_TARGET_DIR=x timeout -k 5 60 cargo nextest run": "cargo nextest",
    "(cd mikoshi\ncargo clippy) 2>&1 | tail": "cargo clippy",
    "cargo +nightly --locked check": "cargo check",
    "flock lock ~/.cargo/bin/cargo mutants": "cargo mutants",
    "bash -c 'cd x && cargo run'": "cargo run",
    "timeout -s KILL 60 nice -n 10 cargo test": "cargo test",
    "time env RUST_LOG=x cargo test": "cargo test",
    "taskset -c 0-3 cargo bench": "cargo bench",
    "find . -name x | xargs -I {} cargo build": "cargo build",
    "cargo run -- --help": "cargo run",
    "cargo -C native test": "cargo test",
    "bash -lc 'cargo doc'": "cargo doc",
    "out=$(cargo test 2>&1)": "cargo test",
    'echo "$(cargo bench)"': "cargo bench",
    "for i in 1 2; do cargo test; done": "cargo test",
    "if ! cargo test; then echo no; fi": "cargo test",
    "(time timeout 3000 mise run check) > log 2>&1": "mise run check",
    "mise run live --agent": "mise run live",
    "mise run build --release": "mise run build",
    "bash scripts/live.sh": "scripts/live.sh",
    "mise exec -- cargo build": "cargo build",
    "scripts/check/lint.sh": "scripts/check/lint.sh",
    "bash scripts/check/test.sh": "scripts/check/test.sh",
    ".agent/scripts/bounded.sh cargo build && cargo test": "cargo test",
    "cargo build \\\n  --release": "cargo build",
    "cat <<'E' >note\nwords\nE\ncargo test": "cargo test",
    "# it's a note\ncargo test": "cargo test",
    ".agent/scripts/bounded.sh cargo test": "cargo test",
    "timeout 170 ../.agent/scripts/bounded.sh --light --limit 60 cargo test -q -p x --test it one:: 2>&1 | tail": "cargo test",
    ".agent/scripts/bounded.sh --alone env A=1 cargo t": "cargo test",
    ".agent/scripts/bounded.sh bash -c 'cd native && cargo clippy && cargo test -- --doc'": "cargo test",
    "bash .agent/scripts/bounded.sh cargo test": "cargo test",
    "cargo test --doc": "cargo test --doc",
    ".agent/scripts/remote.sh --limit 900 cargo test -p x": "cargo test",
}
ALLOWED = [
    ".agent/scripts/bounded.sh cargo test --doc -p x",
    ".agent/scripts/bounded.sh --limit 900 cargo test --no-run",
    ".agent/scripts/bounded.sh --light mise run check",
    ".agent/scripts/remote.sh mise run check",
    ".agent/scripts/bounded.sh scripts/check/test.sh",
    "cd native && timeout 900 ../.agent/scripts/bounded.sh --limit 600 cargo nextest run",
    ".agent/scripts/bounded.sh bash -c 'cd native && cargo nextest run'",
    "MISE_ENV=agent mise run check:fast",
    "mise run mutants",
    "cargo fmt --all && cargo metadata --format-version 1",
    "cargo --version",
    "git commit -m 'cargo test passes; cargo build too'",
    "grep -rn 'cargo build' scripts",
    "echo cargo test",
    "timeout 20 grep -rn cargo docs",
    "timeout 10 cat scripts/check/lint.sh",
    "timeout 30 wc -l scripts/check/test.sh x",
    "env FOO=1 git log --grep cargo build",
    "nice -n 10 rg 'mise run check' cargo",
    "mise run check:lint",
    "bash -n scripts/check/test.sh",
    "cargo -C native metadata",
    "cargo mutants --list",
    "cargo test --help",
    "cat <<'EOF' >note\ncargo test\nEOF",
    "cat .agent/scripts/fast.sh",
    "",
]


class Guard(unittest.TestCase):
    def test_a_heavy_command_outside_the_runner_is_refused(self):
        for line, found in REFUSED.items():
            with self.subTest(line=line):
                self.assertEqual(GUARD.heavy(line), found)

    def test_one_by_the_runner_a_light_one_or_a_mention_is_let_through(self):
        for line in ALLOWED:
            with self.subTest(line=line):
                self.assertIsNone(GUARD.heavy(line))

    def test_the_refusal_says_the_command_that_ends_a_test_that_hangs(self):
        call = json.dumps({"tool_input": {"command": ".agent/scripts/bounded.sh --light cargo test -p x"}})
        ran = subprocess.run(["python3", "-I", str(SOURCE)], input=call, capture_output=True, text=True, timeout=10, check=True)
        said = json.loads(ran.stdout)["hookSpecificOutput"]["permissionDecisionReason"]
        config = re.search(r"cargo nextest run --config-file (\S+) ", said)[1]
        self.assertIn("terminate-after", pathlib.Path(config).read_text())

    def test_the_hook_refuses_and_lets_all_through_where_its_script_is_missing(self):
        top = SOURCE.parents[2]
        settings = json.loads((top / ".claude/settings.json").read_text())
        hook = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        call = json.dumps({"tool_input": {"command": "cargo test"}})
        for project, refused in ((top, True), (top / "docs", False)):
            with self.subTest(project=project):
                ran = subprocess.run(["bash", "-c", hook], input=call, capture_output=True, text=True, timeout=10,
                                     check=True, env={"PATH": "/usr/bin:/bin", "CLAUDE_PROJECT_DIR": str(project)})
                self.assertEqual('"deny"' in ran.stdout, refused)


if __name__ == "__main__":
    unittest.main()
