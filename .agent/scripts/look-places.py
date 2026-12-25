"""Says how two sets of what mikoshi-preview's `places` wrote differ. Called by look-places.sh.

usage: look-places.py places|frames FOLDER

What moved is for a person to judge. It ends with 1 where nobody can: nothing was compared, or the two sides hold different
windows.
"""

import collections
import pathlib
import re
import statistics
import sys

KINDS = ["same", "within 2", "within 8", "more", "with other parts"]


def read(path):
    """Which state it is, and the parts of each window by what they are, each with its places."""
    first, *lines = path.read_text().splitlines()
    windows = collections.defaultdict(lambda: collections.defaultdict(list))
    for line in lines:
        window, what, *place = line.split("\t")
        windows[window][what].append([float(it) for it in place])
    return first, windows


def by_name(own, beside):
    """The parts of a window, those by their role and name alone whose id the one beside it doesn't have as often."""
    parts = collections.defaultdict(list)
    for part, places in own.items():
        is_known = len(beside.get(part, [])) == len(places)
        parts[part if is_known else re.sub(r"^NodeId\(\d+\) ", "", part)].extend(places)
    return parts


def compare(one, other):
    """The most that a part has moved by between two windows, which that is, and what is there oftener or less often.

    A part that only one of them has by its id is looked for by its role and name, so that a new id hides no move. Several
    by one name are taken in the order of their places: nobody can tell which is which."""
    far, what, gone = 0.0, "", []
    one, other = by_name(one, other), by_name(other, one)
    for part in one.keys() | other.keys():
        before, after = one.get(part, []), other.get(part, [])
        if len(before) != len(after):
            gone.append(f"{len(after) - len(before):+} {part}")
        else:
            for was, now in zip(sorted(before), sorted(after)):
                by = max(abs(a - b) for a, b in zip(was, now))
                if by > far:
                    far, what = by, f"{part[:90]}: {[round(it) for it in was]} -> {[round(it) for it in now]}"
    return far, what, sorted(gone)


def kind(far, gone):
    if gone:
        return "with other parts"
    return "same" if far < 0.01 else "within 2" if far <= 2 else "within 8" if far <= 8 else "more"


def places(folder):
    kinds, faults = collections.Counter(), []
    sides = [{it.stem: it for it in (folder / side).glob("*.tsv")} for side in ("base", "here")]
    for name in sorted(sides[0].keys() | sides[1].keys()):
        if name not in sides[1]:
            faults.append(f"{name}: only the base has it")
            continue
        if name not in sides[0]:
            print(f"{name}: only here")
            continue
        (was, before), (now, after) = (read(side[name]) for side in sides)
        if was != now:
            print(f"{name}: not the same state, so it isn't compared: {was} in the base, {now} here")
            continue
        if other := sorted(before.keys() ^ after.keys()):
            faults.append(f"{name}: only one side has the windows {', '.join(other)}")
        found = []
        for window in sorted(before.keys() & after.keys()):
            far, what, gone = compare(before[window], after[window])
            kinds[kind(far, gone)] += 1
            if far > 2 or gone:
                found.append((far, window, what, gone))
        found.sort(key=lambda it: -it[0])
        for far, window, what, gone in found[:3]:
            print(f"{name} {window}: {far:.0f} {what}")
            for part in gone[:4]:
                print(f"    {part[:160]}")
        if len(found) > 3:
            print(f"{name}: {len(found)} windows in all")
    print("windows:", ", ".join(f"{kinds[it]} {it}" for it in KINDS))
    return faults if kinds.total() else [*faults, "no window was compared"]


def frames(folder):
    """The median of the runs' medians, in microseconds, with the least and the most of them."""
    runs, states = collections.defaultdict(list), collections.defaultdict(set)
    told = folder / "all"
    for line in told.read_text().splitlines() if told.exists() else []:
        times, state = line.split("\t")
        side, screen, width, median, _ = times.split()
        runs[screen, width, side].append(int(median))
        states[screen, side].add(state)
    compared = 0
    print(f"{'screen':30} {'width':>6} {'base':>18} {'here':>18}")
    for screen, width in dict.fromkeys(it[:2] for it in runs):
        is_same = states[screen, "base"] == states[screen, "here"]
        own = [runs[screen, width, side] for side in ("base", "here")]
        said = [f"{statistics.median(it):.0f} ({min(it)} to {max(it)})" if it else "none" for it in own]
        if is_same:
            compared += 1
        else:
            said[0] = "no such state"
        print(f"{screen:30} {width:>6} {said[0]:>18} {said[1]:>18}")
    for (screen, side), opened in states.items():
        print(f"{side:5} {screen}: {' and '.join(sorted(opened))}")
    return [] if compared else ["no frame was timed beside the base's"]


if __name__ == "__main__":
    wrong = {"places": places, "frames": frames}[sys.argv[1]](pathlib.Path(sys.argv[2]))
    for fault in wrong:
        print(f"look-places: {fault}", file=sys.stderr)
    sys.exit(1 if wrong else 0)
