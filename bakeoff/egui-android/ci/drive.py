"""Drives the sample on an emulator with real input, and keeps what it shows: drive.py OUT

Each step is tried on its own, so one that fails doesn't hide the rest. See ../README.md
"""

import re
import subprocess
import sys
import time
import traceback
import xml.etree.ElementTree as ElementTree
from pathlib import Path

OUT = Path(sys.argv[1])
APP = "dev.bakeoff.egui"
ACTIVITY = f"{APP}/com.google.androidgamesdk.GameActivity"
LAUNCHER = f"-a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n {ACTIVITY}"
GBOARD = "com.google.android.inputmethod.latin"
# Where things are on this screen, for when the accessibility tree is missing.
PLACES = {"Contexts": (135, 152), "Documents": (385, 152), "Answer": (622, 152), "Context 1": (222, 354)}
TEST_IME = "dev.bakeoff.ime/.TestIme"
mode = ""


def adb(*words, check=False):
    done = subprocess.run(["adb", *words], capture_output=True, timeout=90, check=check)
    return done.stdout.decode(errors="replace") + done.stderr.decode(errors="replace")


def shell(line):
    return adb("shell", line).strip()


def note(*words):
    line = " ".join(str(word) for word in words)
    print(f"[{mode}] {line}", flush=True)
    with open(OUT / "notes.txt", "a", encoding="utf-8") as notes:
        notes.write(f"[{mode}] {line}\n")


def shot(name):
    picture = subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=60)
    (OUT / f"{mode}-{name}.png").write_bytes(picture.stdout)
    note("shot", name)


def nodes(keep=None):
    """What every window shows, from its accessibility tree: the text, the package, and the box."""
    said = shell("rm -f /sdcard/tree.xml; uiautomator dump --windows /sdcard/tree.xml")
    tree = adb("exec-out", "cat", "/sdcard/tree.xml")
    if keep:
        (OUT / f"{mode}-{keep}.xml").write_text(tree, encoding="utf-8")
    try:
        root = ElementTree.fromstring(tree)
    except ElementTree.ParseError:
        note("no tree:", said[:200])
        return []
    found = []
    for node in root.iter("node"):
        box = [int(n) for n in re.findall(r"-?\d+", node.get("bounds", ""))]
        if len(box) == 4:
            found.append((node.get("text") or "", node.get("content-desc") or "", node.get("package"),
                          node.get("class"), box))
    return found


def find(label, package=APP):
    for text, described, owner, _, box in nodes():
        if owner == package and label in (text, described):
            return (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
    if label in PLACES:
        x, y = PLACES[label]
        return x, y + 126 * (mode == "shell")
    raise LookupError(f"nothing is called {label!r}")


def field():
    """The message field's text and box."""
    for text, _, owner, kind, box in nodes():
        if owner == APP and kind == "android.widget.EditText":
            return text, box
    if mode != "shell":
        return None, [32, 2160, 1048, 2272]
    shown = re.findall(r'shows "(.*)"', shell("logcat -d -v raw -s bakeoff"))
    return shown[-1] if shown else "", [32, 2097, 1048, 2209]


def tap(where, wait=1.0):
    x, y = find(where) if isinstance(where, str) else where
    shell(f"input tap {x} {y}")
    time.sleep(wait)


def tap_field(wait=3.0):
    _, box = field()
    tap(((box[0] + box[2]) // 2, (box[1] + box[3]) // 2), wait)


def keyboard():
    said = shell("dumpsys input_method | grep -m3 -E 'mInputShown|mImeWindowVis|mCurMethodId'")
    frame = shell("dumpsys window InputMethod | grep -m1 -E 'mGivenContentInsets|touchable region|frame='")
    return re.sub(r"\s+", " ", f"{said} {frame}")


def expect(what, value, wanted):
    if value is None:
        note("SEE the next picture for", what, "wanted", wanted)
        return
    note("PASS" if value == wanted else "FAIL", f"{what}: {value!r}", "" if value == wanted else f"wanted {wanted!r}")


def launch(screen="", shell_on=False, theme="light", opened=LAUNCHER):
    shell(f"am force-stop {APP}")
    shell(f"setprop debug.bakeoff.screen '{screen}'")
    shell(f"setprop debug.bakeoff.theme '{theme}'")
    shell(f"setprop debug.bakeoff.shell {int(shell_on)}")
    note("launch:", re.sub(r"\s+", " ", shell(f"am start -W {opened}")))
    time.sleep(3)


def uids():
    listed = shell("cmd package list packages -U dev.bakeoff")
    return ",".join(re.findall(r"uid:(\d+)", listed))


def pid():
    return shell(f"pidof {APP}")


def top():
    return shell("dumpsys activity activities | grep topResumedActivity=")


def rotate(quarter):
    shell("settings put system accelerometer_rotation 0")
    shell(f"settings put system user_rotation {quarter}")
    time.sleep(3)


def use(ime):
    if ime == GBOARD:
        ime = next(line for line in shell("ime list -a -s").splitlines() if line.startswith(GBOARD))
    shell(f"ime enable {ime}")
    note(shell(f"ime set {ime}"))
    time.sleep(2)


def ime(op, text=None, a=0, b=0, wait=0.7):
    words = f"am broadcast -a dev.bakeoff.ime.DO --es op {op} --ei a {a} --ei b {b}"
    if text is not None:
        words += f" --es text '{text}'"
    shell(words)
    time.sleep(wait)


def type_keys(letters):
    """Taps the keys of Gboard itself."""
    keys = {}
    for text, described, owner, _, box in nodes("gboard"):
        if owner == GBOARD:
            keys[(described or text).lower()] = ((box[0] + box[2]) // 2, (box[1] + box[3]) // 2)
    if not keys:
        note("Gboard shows no keys")
    for letter in letters:
        name = {" ": "space", "\b": "delete"}.get(letter, letter)
        if name not in keys:
            note(f"no key {name!r} among", sorted(keys))
            return
        tap(keys[name], 0.25)
    time.sleep(1)


def step(work):
    note("---", work.__name__)
    try:
        work()
    except Exception:  # a failed step is a finding
        note("ERROR", traceback.format_exc(limit=3))
        shot(f"{work.__name__}-error")


# Steps


def opens():
    launch(shell_on=mode == "shell")
    shot("tree")
    for attempt in ["tree", "tree-2", "tree-3"]:
        note("named nodes:", len([node for node in nodes(attempt) if node[2] == APP and (node[0] or node[1])]))
        time.sleep(1)
    note(shell("logcat -d -s bakeoff | grep adapter"))


def touch():
    tap("Context 1")
    shot("tree-opened")
    tap("Documents")
    shot("list")
    shell("input swipe 540 1600 540 1000 900")
    time.sleep(1)
    shot("list-dragged")
    shell("input swipe 540 1600 540 1000 900")
    time.sleep(1)
    shot("list-dragged-again")
    for length in [80, 160, 300, 600]:
        shell(f"input swipe 540 1700 540 700 {length}")
        shot(f"list-flung-{length}")
        time.sleep(3)
        shot(f"list-flung-{length}-rest")
    tap("Answer")
    shot("answer")
    shell("input swipe 400 700 400 700 1500")
    time.sleep(1)
    shot("answer-long-press")
    shell("input swipe 200 700 900 700 900")
    time.sleep(1)
    shot("answer-dragged-sideways")
    shell("input swipe 500 1300 500 700 900")
    time.sleep(1)
    shot("answer-dragged-up")


def opens_keyboard():
    use(GBOARD)
    launch("answer", mode == "shell")
    tap_field()
    shot("keyboard")
    note(keyboard())
    note("field", field())


def closes_keyboard():
    shell("input keyevent KEYCODE_BACK")
    time.sleep(2)
    shot("keyboard-closed")
    note(keyboard())
    tap_field()
    shot("keyboard-again")
    note(keyboard())


def input_text():
    shell("input text hello")
    time.sleep(1)
    expect("adb input text, keyboard open", field()[0], "hello")
    shot("input-text")


def gboard_keys():
    launch("answer", mode == "shell")
    tap_field()
    type_keys("hi")
    expect("Gboard keys h, i", (field()[0] or "").lower(), "hi")
    shot("gboard-hi")


def input_text_closed():
    launch("answer", mode == "shell")
    tap_field()
    shell("input keyevent KEYCODE_BACK")
    time.sleep(2)
    shell("input text closed")
    time.sleep(1)
    expect("adb input text, keyboard closed", field()[0], "closed")
    shot("input-text-closed")
    if "mInputShown=true" in keyboard():
        note("typing opened the keyboard again")
        shell("input keyevent KEYCODE_BACK")
        time.sleep(2)
        shot("input-text-closed-again")


def gboard_corrects():
    launch("answer", mode == "shell")
    tap_field()
    type_keys("i saw teh ")
    note("Gboard autocorrect, i saw teh:", field()[0])
    shot("gboard-corrected")
    type_keys("tomorr")
    shot("gboard-suggests")
    nodes("gboard-suggestions")
    tap((540, 1566))
    note("Gboard suggestion, the middle one after tomorr:", field()[0])
    shot("gboard-suggestion")
    type_keys("\b\b\b")
    note("Gboard backspace, three times:", field()[0])
    shot("gboard-backspace")
    shell("input swipe 270 1724 270 1724 1200")
    time.sleep(1)
    note("Gboard long press on e:", field()[0])
    shot("gboard-long-press")


def gboard_accent():
    launch("answer", mode == "shell")
    tap_field()
    shell("input motionevent DOWN 270 1724")
    time.sleep(1)
    shot("gboard-accents")
    shell("input motionevent MOVE 320 1600; input motionevent MOVE 380 1590")
    time.sleep(1)
    shot("gboard-accent-chosen")
    shell("input motionevent UP 380 1590")
    time.sleep(1)
    note("Gboard, an accent from the popup of e:", field()[0])
    shot("gboard-accent")


def flings():
    """On a smaller screen: this emulator draws about two large frames a second."""
    shell("wm size 360x800; wm density 140")
    time.sleep(4)
    launch("main", mode == "shell")
    try:
        x, y = find("Documents")
    except LookupError:
        x, y = 385, 152
    if y > 120:
        x, y = x // 3, y // 3
    tap((x, y))
    shot("small-list")
    for length in [100, 200, 300]:
        shell(f"input swipe 180 600 180 250 {length}")
        shot(f"small-flung-{length}")
        time.sleep(3)
        shot(f"small-flung-{length}-rest")
    shell("wm size reset; wm density reset")
    time.sleep(3)


def selects():
    launch("answer", mode == "shell")
    tap_field()
    type_keys("hello there")
    _, box = field()
    if mode == "plain":  # the keyboard covers it
        shell("input keyevent KEYCODE_BACK")
        time.sleep(2)
        shot("field-typed")
        return
    y = box[1] - (820 if box[1] > 1400 else 0) + 40
    shell(f"input swipe {box[0] + 30} {y} {box[0] + 30} {y} 1200")
    time.sleep(1)
    shot("field-long-press")
    shell(f"input tap {box[0] + 60} {y}; input tap {box[0] + 60} {y}")
    time.sleep(1)
    shot("field-double-tap")
    tap((box[0] + 600, y))
    shell(f"input swipe {box[0] + 190} {y} {box[0] + 70} {y} 1500")  # not from the edge: that is Back
    time.sleep(1)
    shot("field-drag")


def rotates():
    rotate(1)
    shot("rotated")
    note("pid", pid())
    rotate(0)
    shot("rotated-back")
    expect("field after rotating", (field()[0] or "").lower(), "hi")


def background():
    before = pid()
    shell("input keyevent KEYCODE_HOME")
    time.sleep(3)
    shell(f"am start {LAUNCHER}")
    time.sleep(3)
    shot("foreground")
    expect("same process after the background", pid(), before)


def back_button():
    goes_back(LAUNCHER, "back")


def back_button_finishes():
    """Opened by something else than the launcher, Back destroys the activity."""
    goes_back(f"-n {ACTIVITY}", "back-finished")


def goes_back(opened, name):
    launch("main", mode == "shell", opened=opened)
    before = pid()
    shell("input keyevent KEYCODE_BACK")
    time.sleep(2)
    shot(name)
    note("after back:", top(), "pid", pid(), "was", before)
    note(re.sub(r"\s+", " ", shell(f"am start -W {opened}")))
    time.sleep(4)
    shot(f"{name}-reopened")
    note("reopened:", top(), "pid", pid())


def everything():
    for work in [opens, touch, opens_keyboard, closes_keyboard, input_text, input_text_closed, gboard_corrects, gboard_accent,
                 selects, gboard_keys, rotates, background, back_button, back_button_finishes]:
        step(work)


def composes():
    use(TEST_IME)
    launch("answer", mode == "shell")
    tap_field()
    shot("test-ime")
    for text in ["n", "ni", "ni hao"]:
        ime("compose", text)
    shot("composing")
    expect("composing", field()[0], "ni hao")
    ime("commit", "你好")
    expect("committed Chinese", field()[0], "你好")
    for text in ["に", "にほ", "にほん", "日本"]:
        ime("compose", text)
    ime("commit", "日本")
    ime("commit", "é")
    ime("commit", "👍")
    expect("then Japanese, an accent, an emoji", field()[0], "你好日本é👍")
    shot("committed")
    ime("delete", a=2)
    expect("the emoji deleted", field()[0], "你好日本é")
    ime("commit", " ")
    for text in ["t", "te", "teh"]:
        ime("compose", text)
    ime("commit", "the ")
    expect("autocorrected", field()[0], "你好日本é the ")
    ime("region", a=6, b=9)
    expect("a word taken back into composing", field()[0], "你好日本é the ")
    ime("compose", "then")
    expect("and changed", field()[0], "你好日本é then ")
    ime("finish")
    shot("edited")
    ime("select", a=2, b=2)
    ime("commit", "!")
    expect("the cursor moved by the keyboard", field()[0], "你好!日本é then ")
    ime("commit", "\n")
    time.sleep(1)
    expect("Enter sends, and empties the field", field()[0], "")
    ime("commit", "next")
    expect("the keyboard forgot the sent text", field()[0], "next")
    shot("sent")


def finish():
    (OUT / f"{mode}-logcat.txt").write_text(adb("logcat", "-d", "-v", "time", f"--uid={uids()}"), encoding="utf-8")
    (OUT / f"{mode}-dumper.txt").write_text(adb("logcat", "-d", "-s", "AccessibilityNodeInfoDumper"), encoding="utf-8")
    adb("logcat", "-c")


shell("cmd overlay enable com.android.internal.display.cutout.emulation.tall")
shell("settings put global window_animation_scale 0; settings put global transition_animation_scale 0")
shell("settings put secure show_ime_with_hard_keyboard 1")
time.sleep(3)
adb("logcat", "-G", "16M")
for mode in ["plain", "shell"]:
    everything()
    step(composes)
    step(flings)
    finish()
