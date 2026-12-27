"""Holds that the rules of a window, the crate native-interaction, name nothing of what drives or shows them.

usage: python3 -I rules_names.py FOLDER, which holds the sources

By its manifest the crate reaches native-interface and native-surface alone, which deps.sh holds. The first is the document,
and may be named whole. Of the second it names what is in NAMED below, what a person did and where, so no `Backend` and no
adapter; and `DOUBLE_CLICK`, which is a number of seconds, and no clock. Once that is the person's own setting (issue 306) it is no
constant any longer: then whoever drives the rules hands it in, and the name leaves the list again. Every place where `native_surface` stands is read, one in a comment too, and must be written as
`native_surface::Name` or as `native_surface::{Name, Name}`. A glob, a rename by `as`, and whatever this doesn't foresee are
refused. So are the standard library's clocks, files, network and threads, with any list of its modules, which could hold
them. It reads text: a value of another type that is used without being named isn't seen.
"""

import pathlib
import re
import sys

NAMED = {
    "DOUBLE_CLICK", "Doing", "Drag", "Edited", "Event", "Files", "Input", "Point", "Rect", "Wheel",
}  # fmt: skip
PLACES = re.compile(
    r"\bnative_surface\b|\b(?:Instant|SystemTime)\b|\bstd\s*::\s*(?:(?:fs|net|thread)\b|\{)"
)
LIST = r"\{(?P<list>[\w\s,]*)\}"
ALLOWED = re.compile(rf"native_surface::(?:(?P<name>\w+)\b|{LIST})(?!\s+as\b)")


def is_allowed(text, place):
    """Whether what is named at a place is the rules' to name."""
    found = ALLOWED.match(text, place)
    if not found:
        return False
    names = [found["name"]] if found["name"] else re.split(r"[\s,]+", found["list"] or "")
    return all(name in NAMED for name in names if name)


def refused(text):
    """The lines that name something else, each with its number."""
    lines = text.splitlines()
    places = [found.start() for found in PLACES.finditer(text) if not is_allowed(text, found.start())]
    numbers = sorted({text.count("\n", 0, place) + 1 for place in places})
    return [(number, lines[number - 1].strip()) for number in numbers]


def main(folder):
    folder = pathlib.Path(folder)
    files = sorted(folder.rglob("*.rs"))
    if not files:
        print(f"deps: no source in {folder}", file=sys.stderr)
        return 1
    failed = False
    for file in files:
        for number, line in refused(file.read_text(encoding="utf-8")):
            print(f"deps: {file}:{number} names what isn't for the rules of a window: {line}", file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
