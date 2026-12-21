#!/usr/bin/env python3
"""Prints the accessibility tree of every program on this session's bus: role, name, states, the place attributes, and the description.

A program that exposes none is reported as "no accessibility tree", which is not an error.
"""

import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib  # noqa: E402 - require_version must come first

PATIENCE = 5.0


def describe(node: Atspi.Accessible) -> str:
    states = sorted(s.value_nick for s in node.get_state_set().get_states())
    text = f'{node.get_role_name()} "{node.get_name() or ""}" [{" ".join(states)}]'
    # The attributes a reader says a place by, as AT-SPI gives them: posinset, setsize, level.
    attributes = node.get_attributes() or {}
    said = [f"{key}={attributes[key]}" for key in ("level", "posinset", "setsize") if key in attributes]
    if said:
        text += " " + " ".join(said)
    if node.get_description():
        text += f" description={node.get_description()!r}"
    if node.is_text():
        content = Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node))
        if content and content != node.get_name():
            text += f" text={content!r}"
    return text


def walk(node: Atspi.Accessible, depth: int) -> None:
    try:
        line = describe(node)
        children = [node.get_child_at_index(i) for i in range(node.get_child_count())]
    except GLib.Error as error:
        line, children = f"(unreadable: {error.message})", []
    print("  " * depth + line)
    for child in children:
        if child is not None:
            walk(child, depth + 1)


def programs(desktop: Atspi.Accessible) -> list[Atspi.Accessible]:
    found = (desktop.get_child_at_index(i) for i in range(desktop.get_child_count()))
    return [p for p in found if p is not None and p.get_child_count() > 0]


def main() -> int:
    if Atspi.init() not in (0, 1):
        return 1
    desktop = Atspi.get_desktop(0)
    deadline = time.monotonic() + PATIENCE
    while not (found := programs(desktop)) and time.monotonic() < deadline:
        desktop.clear_cache()
        time.sleep(0.1)
    if not found:
        print(f"no accessibility tree: no program exposed one within {PATIENCE:.0f}s")
    for program in found:
        walk(program, 0)
    return 0


if __name__ == "__main__":
    sys.exit(main())
