"""What ignored.py takes for a test that something runs, and what it refuses."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ignored import forgotten, started  # noqa: E402

LOOKS = "run where_everything_stands"
STEPS = {"trust.sh": "nextest run -E 'test(=trust::one)'"}


def test(reason, name="one"):
    return f'#[test]\n#[ignore{reason}]\nfn {name}() {{}}\n'


ALLOWED = [
    ("tests/it/a.rs", "mod stress {\n    mod inner {}\n" + test(' = "a measure"') + "}\n"),
    ("tests/it/a.rs", "mod stress {\n    mod inner {\n" + test("") + "}\n}\n"),
    ("tests/it/stress.rs", test("")),
    ("tests/it/stress/a.rs", test("")),
    ("src/a.rs", "mod stress {\n    on_each!(\n        #[ignore = \"a measure\"]\n        one,\n    );\n}\n"),
    ("tests/it/live.rs", test(' = "mise run live runs it"')),
    ("tests/it/live_ask.rs", test(' = "mise run live runs it"')),
    ("src/places.rs", test(' = "it writes what look:places compares"', "where_everything_stands")),
    ("tests/it/a.rs", test(' = "scripts/check/trust.sh runs it"')),
    ("tests/it/zone.rs", "fn opened_with() {}\n" + test(' = "`opened_with` runs it"')),
    ("tests/it/a.rs", "//! #[ignore]\nconst A: &str = \"#[ignore]\";\n"),
]
REFUSED = [
    ("tests/it/a.rs", test("")),
    ("tests/it/a.rs", test(' = "a measurement, for a release build"', "stress_one")),
    ("tests/it/a.rs", "mod stress {\n    const A: char = '{';\n    const B: &str = \"{\"; // {\n}\n" + test("")),
    ("tests/it/a.rs", "mod stress {\n    fn a() { if true { b::<'a'>() } }\n}\nmod other {\n" + test("") + "}\n"),
    ("tests/it/a.rs", "#[cfg_attr(windows, ignore)]\nfn one() {}\n"),
    ("tests/it/a.rs", test(' = "mise run live runs it"')),
    ("src/places.rs", test(' = "it writes what look:places compares"', "another")),
    ("tests/it/a.rs", test(' = "scripts/check/trust.sh runs it"', "another")),
    ("tests/it/a.rs", test(' = "scripts/check/gone.sh runs it"')),
    ("tests/it/zone.rs", test(' = "`opened_with` runs it"')),
    ("tests/it/zone.rs", test(' = "`one` runs it"')),
]


class Ignored(unittest.TestCase):
    def test_what_something_runs_is_let_by(self):
        for path, text in ALLOWED:
            with self.subTest(path=path, text=text):
                self.assertEqual(forgotten(path, text, LOOKS, STEPS), [])

    def test_whatever_else_is_refused_by_its_line(self):
        for path, text in REFUSED:
            with self.subTest(path=path, text=text):
                line = next(n for n, it in enumerate(text.splitlines(), 1) if it.startswith("#[") and "ignore" in it)
                self.assertEqual(forgotten(path, text, LOOKS, STEPS), [line])

    def test_a_step_counts_where_ci_or_the_check_runs_it(self):
        ci = """
      - run: scripts/check/one.sh
        run: scripts/check/two.sh "$PLAN"
      # run: scripts/check/three.sh
      # as scripts/check/four.sh does
"""
        check = "# for step in seven; do\nfor step in five six; do\n"
        self.assertEqual(started(ci, check), {"one.sh", "two.sh", "five.sh", "six.sh"})


if __name__ == "__main__":
    unittest.main()
