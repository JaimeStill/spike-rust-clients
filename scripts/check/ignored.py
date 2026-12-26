"""Holds that each `#[ignore]` stands in a module `stress`, or that its reason names something that is there to run it.
That it does run the test, and that anybody starts it, isn't seen.

usage: python3 -I scripts/check/ignored.py, part of the check's format step

What a reason may name:
- `mise run live`, for a test of an app's own service. It stands in a file live.rs or live_*.rs, where the task looks;
- `look:places` or `look:frames`, whose script holds the test's name;
- a step, `scripts/check/NAME.sh`, that holds the test's name, and that ci.yml or the check runs;
- a function of the same file, in backticks, that starts the test in a process of its own.

It reads text, by git's list of files: modules by their braces, and a file stress.rs or a folder stress as one. An
`ignore` that a macro is handed counts where it is written.
"""

import re
import subprocess
import sys
from pathlib import Path

LOOKS = ".agent/scripts/look-places.sh"
CI, CHECK = ".github/workflows/ci.yml", "mise-tasks/check"
# What braces and words may stand in without being code: comments, strings, and characters.
OPAQUE = re.compile(r"""//[^\n]*|/\*.*?\*/|\bb?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|'(?:\\[^']+|[^\\'])'""", re.S)
TOKENS = re.compile(r"\bmod\s+(\w+)\s*\{|([{}])|#\s*\[([^\]]*\bignore\b[^\]]*)\]")
REASON = re.compile(r'\bignore\s*=\s*"((?:\\.|[^"\\])*)"')
NAME = re.compile(r"(?:\s|#\s*\[[^\]]*\]|\bpub\b|\basync\b|\bfn\b)*(\w+)")


def names_its_runner(reason, test, path, text, looks, steps):
    """Whether what a reason names is there, and runs the test."""
    if "mise run live" in reason:
        return re.fullmatch(r"live(_\w+)?\.rs", Path(path).name) is not None
    if re.search(r"\blook:(places|frames)\b", reason):
        return re.search(rf"\b{test}\b", looks) is not None
    if step := re.search(r"\bscripts/check/(\w+\.sh)\b", reason):
        return re.search(rf"\b{test}\b", steps.get(step[1], "")) is not None
    return any(re.search(rf"\bfn {name}\b", text) for name in re.findall(r"`(\w+)`", reason) if name != test)


def started(ci, check):
    """The steps that a `run:` of CI's workflow, or the list in the check's task, names."""
    lists = " ".join(re.findall(r"(?m)^for step in ([\w ]+); do$", check)).split()
    return {*re.findall(r"(?m)^\s*(?:- )?run: scripts/check/(\w+\.sh)\b", ci), *(f"{it}.sh" for it in lists)}


def forgotten(path, text, looks="", steps=None):
    """The lines whose `ignore` nothing is said to run."""
    code = OPAQUE.sub(lambda found: re.sub(r"[^\n]", " ", found[0]), text)
    outer = "stress" in (*Path(path).parts[:-1], Path(path).stem)
    modules, lines = [], []
    for token in TOKENS.finditer(code):
        name, brace, ignore = token.groups()
        if brace == "}":
            del modules[-1:]
        elif not ignore:
            modules.append(name)
        elif not outer and "stress" not in modules:
            reason, test = REASON.search(text[token.start() : token.end()]), NAME.match(code, token.end())
            if not (reason and test and names_its_runner(reason[1], test[1], path, text, looks, steps or {})):
                lines.append(text.count("\n", 0, token.start()) + 1)
    return lines


def main():
    listed = ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "*.rs"]
    paths = subprocess.run(listed, check=True, capture_output=True, text=True).stdout.split("\0")
    looks, failed = Path(LOOKS).read_text(encoding="utf-8"), False
    runs = started(*(Path(it).read_text(encoding="utf-8") for it in (CI, CHECK)))
    steps = {it.name: it.read_text(encoding="utf-8") for it in Path("scripts/check").glob("*.sh") if it.name in runs}
    for path in filter(None, paths):
        if Path(path).exists():
            for line in forgotten(path, Path(path).read_text(encoding="utf-8"), looks, steps):
                print(f"ignored: {path}:{line}: nothing is said to run it; see scripts/check/ignored.py", file=sys.stderr)
                failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
