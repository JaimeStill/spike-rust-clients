#!/usr/bin/env python3
"""Writes src/glyph/octicons.rs from the web client's own icons (web-icons' Octicons, MIT, 16-unit boxes).

usage: glyphs.py WEB_ICONS_DIST > src/glyph/octicons.rs

Each icon's outlines are written as absolute moves, lines, and cubic curves, SVG's other commands turned into those,
since a toolkit path has no arcs. An arc becomes a cubic for each quarter turn or less, within 0.0003 of its radius.
"""
import math
import re
import sys

ICONS = [
    ("SIDEBAR", "sidebar-expand", "Shows and hides the side pane."),
    ("UPLOAD", "upload", "Uploads."),
    ("SEARCH", "search", "Opens the search."),
    ("BELL", "bell", "The notices."),
    ("PULSE", "pulse", "The signal flow."),
    ("QUESTION", "question", "The help."),
    ("GEAR", "gear", "The settings."),
    ("X", "x", "Closes."),
    ("QUOTE", "quote", "What an answer cites."),
    ("NOTE", "note", "The answers that can be saved."),
    ("BOOKMARK", "bookmark", "Keeps something."),
    ("BOOKMARK_FILL", "bookmark-fill", "It is kept."),
    ("ARROW_LEFT", "arrow-left", "Goes back."),
    ("ARROW_RIGHT", "arrow-right", "Goes forward."),
    ("CHEVRON_LEFT", "chevron-left", "The page before."),
    ("CHEVRON_RIGHT", "chevron-right", "The page after."),
    ("CHEVRON_DOWN", "chevron-down", "Opens a list."),
    ("KEBAB", "kebab-horizontal", "Opens a menu of more actions."),
    ("CHECK", "check", "It is chosen."),
    ("PLUS", "plus", "Makes a new one, or shows it larger."),
    ("DASH", "dash", "Shows it smaller."),
    ("PENCIL", "pencil", "Renames."),
    ("MOVE", "file-moved", "Moves it elsewhere."),
    ("TRASH", "trash", "Deletes."),
    ("SHIELD", "shield", "What tools may do."),
    ("FILE", "file", "A file."),
    ("VIDEO", "video", "A video."),
    ("PLAY", "play", "Plays."),
    ("PAUSE", "pause", "Pauses."),
    ("SOUND", "unmute", "There is sound, and it can be turned off."),
    ("MUTED", "mute", "There is none, and it can be turned on."),
    ("DOWNLOAD", "download", "Saves to this computer."),
    ("OPEN", "link-external", "Opens it in another program."),
    ("INFO", "info", "What else there is to know of it."),
    ("STOP", "x-circle", "Stops what goes on."),
    ("DOCUMENT", "file", "A document, or a text to read: the page of a file, with two lines of ours on it."),
    ("TABLE", "table", "A table."),
    ("IMAGE", "image", "A picture."),
    ("ANALYSIS", "sparkle", "What the chat made."),
    ("DATA", "file-code", "What programs read."),
    ("ARCHIVE", "file-zip", "Files in one."),
    ("MAIL", "mail", "A message."),
    ("FOLDER", "file-directory", "The files."),
    ("CHATS", "comment-discussion", "The chats."),
]
# What we add to an icon of the set, which has no page with words on it: two lines within the page of FILE, as thick and as round
# at their ends as its edge.
WORDS = [f"M5.25 {y}h5.5a.75.75 0 0 1 0 1.5h-5.5a.75.75 0 0 1 0-1.5Z" for y in (7.5, 10.75)]
ADDED = {"DOCUMENT": WORDS}
COUNT = {"m": 2, "l": 2, "h": 1, "v": 1, "c": 6, "s": 4, "q": 4, "t": 2, "a": 7, "z": 0}


def tokens(d):
    """Yields each command with its numbers, a repeated one again; an arc's two flags are one digit each."""
    number = re.compile(r"[\s,]*([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)")
    flag = re.compile(r"[\s,]*([01])")
    at, command = 0, None
    while at < len(d):
        if d[at] in " ,\n":
            at += 1
            continue
        if d[at].isalpha():
            command, at = d[at], at + 1
        count, args = COUNT[command.lower()], []
        for i in range(count):
            found = (flag if command in "aA" and i in (3, 4) else number).match(d, at)
            args.append(float(found[1]))
            at = found.end()
        yield command, args
        command = {"m": "l", "M": "L"}.get(command, command)


def arc(x0, y0, rx, ry, turn, large, sweep, x, y):
    """SVG 2's endpoint to centre conversion (B.2.4), then a cubic for each quarter turn or less."""
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    dx, dy = (x0 - x) / 2, (y0 - y) / 2
    px, py = c * dx + s * dy, -s * dx + c * dy
    over = (px / rx) ** 2 + (py / ry) ** 2
    if over > 1:
        rx, ry = rx * math.sqrt(over), ry * math.sqrt(over)
    rest = rx * rx * ry * ry - rx * rx * py * py - ry * ry * px * px
    k = math.sqrt(max(0, rest / (rx * rx * py * py + ry * ry * px * px)))
    k = -k if large == sweep else k
    qx, qy = k * rx * py / ry, -k * ry * px / rx
    cx, cy = c * qx - s * qy + (x0 + x) / 2, s * qx + c * qy + (y0 + y) / 2
    a = math.atan2((py - qy) / ry, (px - qx) / rx)
    b = math.atan2((-py - qy) / ry, (-px - qx) / rx) - a
    b += 2 * math.pi if sweep and b < 0 else -2 * math.pi if not sweep and b > 0 else 0
    steps = max(1, math.ceil(abs(b) / (math.pi / 2) - 1e-9))
    t = b / steps
    reach = 4 / 3 * math.tan(t / 4)
    place = lambda u, v: (cx + c * rx * u - s * ry * v, cy + s * rx * u + c * ry * v)
    for i in range(steps):
        p, q = a + i * t, a + (i + 1) * t
        one = place(math.cos(p) - reach * math.sin(p), math.sin(p) + reach * math.cos(p))
        two = place(math.cos(q) + reach * math.sin(q), math.sin(q) - reach * math.cos(q))
        yield one, two, (x, y) if i == steps - 1 else place(math.cos(q), math.sin(q))


def segments(d):
    x = y = sx = sy = 0.0
    before, control = "", (0.0, 0.0)
    for command, a in tokens(d):
        low = command.lower()
        ox, oy = (x, y) if command.islower() else (0.0, 0.0)
        if low == "z":
            yield "Close", []
            x, y = sx, sy
        elif low in "ml":
            x, y = ox + a[0], oy + a[1]
            if low == "m":
                sx, sy = x, y
            yield "Move" if low == "m" else "Line", [(x, y)]
        elif low == "h":
            x = ox + a[0]
            yield "Line", [(x, y)]
        elif low == "v":
            y = oy + a[0]
            yield "Line", [(x, y)]
        elif low == "a":
            to = (ox + a[5], oy + a[6])
            for cubic in arc(x, y, a[0], a[1], a[2], a[3], a[4], *to):
                yield "Cubic", cubic
            x, y = to
        else:
            points = [(ox + a[i], oy + a[i + 1]) for i in range(0, len(a), 2)]
            alike = "cs" if low in "cs" else "qt"
            mirrored = (2 * x - control[0], 2 * y - control[1]) if before and before in alike else (x, y)
            if low in "st":
                points.insert(0, mirrored)
            to = points[-1]
            control = points[-2]
            if low in "qt":
                q = points[0]
                third = lambda p: (p[0] + 2 / 3 * (q[0] - p[0]), p[1] + 2 / 3 * (q[1] - p[1]))
                points = [third((x, y)), third(to), to]
            yield "Cubic", points
            x, y = to
        before = low


def main(dist):
    print("//! The web client's icons as paths in a 16-unit box: GitHub's Octicons, MIT. Written by `tools/glyphs.py`.\n")
    print('#![allow(clippy::approx_constant, reason = "a coordinate that comes near a constant is not that")]\n')
    print("use native_surface::Segment::{self, Close, Cubic, Line, Move};")
    print("use native_surface::Point;\n")
    print("const fn p(x: f32, y: f32) -> Point {\n    Point { x, y }\n}\n")
    for name, icon, about in ICONS:
        source = open(f"{dist}/octicon/{icon}-16.js", encoding="utf-8").read()
        print(f"/// {about}\n#[rustfmt::skip]\npub const {name}: &[Segment] = &[")
        for d in re.findall(r' d=\\"([^"\\]*)\\"', source) + ADDED.get(name, []):
            for kind, points in segments(d):
                said = ", ".join(f"p({px:.4f}, {py:.4f})" for px, py in points)
                print(f"    {kind}({said})," if points else f"    {kind},")
        print("];\n" if name != ICONS[-1][0] else "];")


main(sys.argv[1])
