"""Holds that the rules of a window, native-toolkit's `interaction`, name nothing of what drives or shows them.

usage: python3 -I rules_names.py FOLDER, which holds the sources

Of their crate they name what is in NAMED below: the page, and the surface's plain data. So no `Backend`, no `Ui` and no
adapter. Every place where `crate` stands is read, one in a comment too, and must be written as `crate::interaction`, as
`crate::Name`, or as `crate::{Name, Name}`. A glob, a rename by `as`, and whatever this doesn't foresee are refused. So are
`native_surface`, which the crate lets through by those names; `super` in the folder's own `mod.rs`, which is the crate too;
and of the standard library its clocks, files, network and threads, with any list of its modules, which could hold them.
native-interface is the document, and may be named whole. It reads text: a value of another type that is used without
being named isn't seen.
"""

import pathlib
import re
import sys

NAMED = {
    # The document's, by the crate's own names for them.
    "Control", "Page", "Stop", "Used", "node_id",
    # What the surface says of a person, and where.
    "Doing", "Drag", "Edited", "Event", "Input", "Point", "Rect", "Wheel",
}  # fmt: skip
PLACES = re.compile(
    r"\bcrate\b(?!\))|\bnative_surface\b|\b(?:Instant|SystemTime)\b|\bstd\s*::\s*(?:(?:fs|net|thread)\b|\{)"
)
LIST = r"\{(?P<list>[\w\s,]*)\}"
ALLOWED = re.compile(rf"crate::(?:interaction\b|(?P<name>\w+)\b|{LIST})(?!\s+as\b)")


def is_allowed(text, place):
    """Whether what is named at a place is the rules' to name."""
    found = ALLOWED.match(text, place)
    if not found:
        return False
    names = [found["name"]] if found["name"] else re.split(r"[\s,]+", found["list"] or "")
    return all(name in NAMED for name in names if name)


def refused(text, is_top=False):
    """The lines that name something else, each with its number. `is_top` is for the folder's own `mod.rs`."""
    lines = text.splitlines()
    places = [found.start() for found in PLACES.finditer(text) if not is_allowed(text, found.start())]
    if is_top:
        places += [found.start() for found in re.finditer(r"\bsuper\s*::", text)]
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
        for number, line in refused(file.read_text(encoding="utf-8"), file == folder / "mod.rs"):
            print(f"deps: {file}:{number} names what isn't for the rules of a window: {line}", file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
