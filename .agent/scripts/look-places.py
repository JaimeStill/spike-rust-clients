"""Says how two sets of what mikoshi-preview's `places` wrote differ. Called by look-places.sh.

usage: look-places.py places|frames FOLDER
"""

import collections
import pathlib
import statistics
import sys


def read(path):
    """The parts of each window of a file by what they are, each with its places. Of what is there twice nobody can tell
    which is which, so that is only counted."""
    windows = collections.defaultdict(lambda: collections.defaultdict(list))
    for line in path.read_text().splitlines():
        window, what, *place = line.split("\t")
        windows[window][what].append([float(it) for it in place])
    return windows


def compare(one, other):
    """The most that a part has moved by between two windows, which that is, and what is there oftener or less often."""
    far, what, gone = 0.0, "", []
    for part in one.keys() | other.keys():
        before, after = one.get(part, []), other.get(part, [])
        if len(before) != len(after):
            gone.append(f"{len(after) - len(before):+} {part}")
        elif len(before) == 1:
            by = max(abs(a - b) for a, b in zip(before[0], after[0]))
            if by > far:
                far, what = by, f"{part[:90]}: {[round(it) for it in before[0]]} -> {[round(it) for it in after[0]]}"
    return far, what, sorted(gone)


def places(folder):
    kinds = collections.Counter()
    for now in sorted((folder / "here").glob("*.tsv")):
        name, was = now.stem, folder / "base" / now.name
        if not was.exists():
            print(f"{name}: only here")
            continue
        found, (before, after) = [], (read(was), read(now))
        for window in after:
            far, what, gone = compare(before[window], after[window])
            kinds["same" if far < 0.01 else "within 2" if far <= 2 else "within 8" if far <= 8 else "more"] += 1
            if far > 2 or gone:
                found.append((far, window, what, gone))
        found.sort(key=lambda it: -it[0])
        for far, window, what, gone in found[:3]:
            print(f"{name} {window}: {far:.0f} {what}")
            for part in gone[:4]:
                print(f"    {part[:160]}")
        if len(found) > 3:
            print(f"{name}: {len(found)} windows in all")
    print("windows:", ", ".join(f"{kinds[it]} {it}" for it in ["same", "within 2", "within 8", "more"]))


def frames(folder):
    """The median of the runs' medians, in microseconds, with the least and the most of them."""
    runs = collections.defaultdict(list)
    for line in (folder / "all").read_text().splitlines():
        side, screen, width, median, _ = line.split()
        runs[screen, width, side].append(int(median))
    print(f"{'screen':30} {'width':>6} {'base':>18} {'here':>18}")
    for screen, width in dict.fromkeys(it[:2] for it in runs):
        own = [runs[screen, width, side] for side in ("base", "here")]
        said = [f"{statistics.median(it):.0f} ({min(it)} to {max(it)})" if it else "none" for it in own]
        print(f"{screen:30} {width:>6} {said[0]:>18} {said[1]:>18}")


{"places": places, "frames": frames}[sys.argv[1]](pathlib.Path(sys.argv[2]))
