"""Holds that native-surface knows no page: of native-interface its sources name `aria` and `Press`, and nothing else.

usage: python3 -I surface_names.py FOLDER, which holds the sources

Every place where the crate's name stands is read, one in a comment too, and must be written as `native_interface::Press`
or as `native_interface::aria` with a name or a list of names after it. So a glob, a rename by `as`, a list that begins at
the crate, and whatever this doesn't foresee are refused. It reads text: a value of another type that is used without
being named isn't seen.
"""

import pathlib
import re
import sys

NAMED = re.compile(r"\bnative_interface\b")
LIST = r"\{(?:(?!\bas\b)[\w\s,])*\}"
ALLOWED = re.compile(rf"native_interface::(?:Press\b|aria::\w+\b|aria::{LIST}|aria\b(?!\s*::))(?!\s+as\b)")


def refused(text):
    """The lines on which the crate is named otherwise, each with its number."""
    lines = text.splitlines()
    places = (found.start() for found in NAMED.finditer(text) if not ALLOWED.match(text, found.start()))
    numbers = (text.count("\n", 0, place) + 1 for place in places)
    return [(number, lines[number - 1].strip()) for number in numbers]


def main(folder):
    files = sorted(pathlib.Path(folder).rglob("*.rs"))
    if not files:
        print(f"deps: no source in {folder}", file=sys.stderr)
        return 1
    failed = False
    for file in files:
        for number, line in refused(file.read_text(encoding="utf-8")):
            print(f"deps: {file}:{number} names more of native-interface than aria and Press: {line}", file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
