"""Selects the fixture's answer by touch on an emulator, copies, and reads the clipboard back: select.py OUT

A long press selects a word, each handle moves one end, and the menu's Copy copies. The clipboard is read by the
test input method's package, which Android lets read it while that input method is the default. The script
exits with 1 when what was copied isn't exactly what was selected, and keeps a picture of each step.
See ../README.md
"""

import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ElementTree
from pathlib import Path

OUT = Path(sys.argv[1])
APP = "dev.bakeoff.egui"
ACTIVITY = f"{APP}/com.google.androidgamesdk.GameActivity"
TEST_IME = "dev.bakeoff.ime/.TestIme"
HEADING = "Retention of shipment records"
PARAGRAPH = ("The three contracts agree on the minimum period but differ on when it starts. The short version: "
             "keep every record for seven years, counted from the date of delivery.")
failures = []


def adb(*words):
    done = subprocess.run(["adb", *words], capture_output=True, timeout=90, check=False)
    return done.stdout.decode(errors="replace") + done.stderr.decode(errors="replace")


def shell(line):
    return adb("shell", line).strip()


def note(*words):
    line = " ".join(str(word) for word in words)
    print(f"[select] {line}", flush=True)
    with open(OUT / "select.txt", "a", encoding="utf-8") as notes:
        notes.write(line + "\n")


def shot(name):
    picture = subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=60, check=False)
    (OUT / f"select-{name}.png").write_bytes(picture.stdout)
    note("shot", name)


def boxes(keep):
    """Each named node of the app, with its box, from the accessibility tree. The first dump turns accessibility
    on, and the app has the tree only from the next frame, so it tries again."""
    for _ in range(4):
        found = dump(keep)
        if found:
            return found
        time.sleep(2)
    return []


def dump(keep):
    shell("rm -f /sdcard/tree.xml; uiautomator dump --windows /sdcard/tree.xml")
    tree = adb("exec-out", "cat", "/sdcard/tree.xml")
    (OUT / f"select-{keep}.xml").write_text(tree, encoding="utf-8")
    try:
        root = ElementTree.fromstring(tree)
    except ElementTree.ParseError:
        return []
    found = []
    for node in root.iter("node"):
        box = [int(n) for n in re.findall(r"-?\d+", node.get("bounds", ""))]
        name = (node.get("text") or "") + "|" + (node.get("content-desc") or "")
        if node.get("package") == APP and len(box) == 4 and name != "|":
            found.append((name, box))
    return found


def box(found, words):
    for name, it in found:
        if words in name:
            return it
    raise LookupError(f"nothing names {words!r}; named: {[name[:40] for name, _ in found]}")


def middle(it):
    return (it[0] + it[2]) // 2, (it[1] + it[3]) // 2


def swipe(start, end, millis):
    shell(f"input swipe {start[0]} {start[1]} {end[0]} {end[1]} {millis}")
    time.sleep(2.5)


def long_press(at, keep):
    """Holds a finger still at a place, and returns the tree once the selection's menu is named in it. The toolkit
    knows a press is long only by a frame drawn while the finger is still down, and a frame of the emulator's
    software renderer can take longer than a press of 1.2 seconds (logcat's Davey lines say 1.2 to 1.4), most after
    a dump of the tree, which makes the app send all of it. So it lets the app settle, holds for two seconds, and
    presses once more where that made no selection, saying so in the notes."""
    for attempt in range(2):
        time.sleep(2)
        swipe(at, at, 2000)
        shot(keep if attempt == 0 else f"{keep}-retried")
        found = boxes(f"{keep}-selected")
        if any("Copy" in name for name, _ in found):
            return found
        note("RETRY the long press made no selection:", keep)
    return found


def clipboard():
    shell("logcat -c")
    shell("am broadcast -n dev.bakeoff.ime/.ClipReader")
    time.sleep(1.5)
    said = shell("logcat -d -s ClipReader:I")
    found = re.findall(r"clip '(.*)'", said)
    if not found:
        note("the clipboard wasn't read:", said[-300:])
        return None
    return found[-1].replace("\\n", "\n").replace("\\\\", "\\")


def expect(what, value, wanted):
    if value == wanted:
        note("PASS", what, repr(value))
    else:
        note("FAIL", what, repr(value), "wanted", repr(wanted))
        failures.append(what)


def copy(name, wanted, found):
    note(f"{name}: the clipboard before", repr(clipboard()))
    tap = middle(box(found, "Copy"))
    shell(f"input tap {tap[0]} {tap[1]}")
    time.sleep(2.5)
    shot(f"{name}-copied")
    expect(f"{name}: what was copied", clipboard(), wanted)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    # A freshly installed input method is known to the system only some seconds later.
    for _ in range(60):
        if TEST_IME in shell("ime list -a -s"):
            break
        time.sleep(1)
    shell(f"ime enable {TEST_IME}")
    note(shell(f"ime set {TEST_IME}"))
    shell(f"am force-stop {APP}")
    shell("setprop debug.bakeoff.app transcript")
    shell("setprop debug.bakeoff.theme light")
    note("launch:", re.sub(r"\s+", " ", shell(f"am start -W -n {ACTIVITY}")))
    time.sleep(8)
    shot("opened")
    found = boxes("opened")
    heading, paragraph = box(found, HEADING), box(found, "The three contracts")
    # A text's box reaches down to the window's bottom, so the paragraph ends where the next heading starts.
    after = box(found, "What each contract says")
    note("heading", heading, "paragraph", paragraph, "next", after)
    # The first word of the paragraph: a little inside its first line.
    word = (paragraph[0] + 20, paragraph[1] + 25)

    # A long press selects a word, and the menu copies it.
    copy("word", "The", long_press(word, "word"))

    # Again, and each handle moves its end: the end past the paragraph's last letter, the start to the heading's
    # first.
    found = boxes("again")
    expect("the view after copying: the heading's box", box(found, HEADING), heading)
    found = long_press(word, "again")
    handle = box(found, "Selection end")
    # A handle hangs below the line it points at, and points there wherever it's dragged: its middle is below
    # its top by half of it, and that is below the middle of the line by about half a line.
    below = middle(handle)[1] - handle[1] + 25
    # To the right of the paragraph's last line, which is about 90 pixels above the next heading's box.
    swipe(middle(handle), (heading[2] - 4, after[1] - 90 + below), 1500)
    shot("end-moved")
    found = boxes("end-moved")
    start = middle(box(found, "Selection start"))
    # Above the heading's line: the start of the answer.
    swipe(start, (heading[0] + 2, heading[1] - 10 + below), 1500)
    shot("start-moved")
    copy("both", HEADING + "\n\n" + PARAGRAPH, boxes("both-menu"))
    note(shell("logcat -d -s bakeoff | tail -5"))


try:
    main()
except Exception as error:  # noqa: BLE001 - a step that can't be done fails the check
    note("ERROR", repr(error))
    shot("error")
    failures.append(repr(error))
# The older steps start the sample, not this.
shell("setprop debug.bakeoff.app ''")
if failures:
    note("failed:", failures)
    sys.exit(1)
