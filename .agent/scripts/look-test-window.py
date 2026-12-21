#!/usr/bin/env python3
"""The window `.agent/scripts/look-test.sh` opens: a button that counts, and faults chosen by LOOK_SCREEN.

`deaf` ignores LOOK_THEME, `panic` logs a Rust panic from a thread while its window stays up, `spin`
never comes to rest, and `exit` ends once its window is up. Any other screen is well behaved.
"""

import os
import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk  # noqa: E402 - require_version must come first

SCREEN = os.environ["LOOK_SCREEN"]
DARK = os.environ["LOOK_THEME"] == "dark" and SCREEN != "deaf"


def later(milliseconds: int, action) -> None:
    GLib.timeout_add(milliseconds, lambda: bool(action()))


def activate(app: Gtk.Application) -> None:
    settings = Gtk.Settings.get_default()
    settings.props.gtk_application_prefer_dark_theme = DARK
    count = 0
    button = Gtk.Button(label="clicks 0")

    def click(*_: object) -> bool:
        nonlocal count
        count += 1
        button.set_label(f"clicks {count}")
        return True

    button.connect("clicked", click)
    window = Gtk.ApplicationWindow(application=app, child=button)
    window.set_decorated(False)
    window.present()
    if SCREEN == "spin":
        later(50, click)
    if SCREEN == "panic":
        later(500, lambda: print("thread 'worker' panicked at src/main.rs:1:1:", flush=True))
    if SCREEN == "exit":
        later(500, app.quit)


def main() -> int:
    app = Gtk.Application(application_id="dev.look.Test")
    app.connect("activate", activate)
    return app.run([])


if __name__ == "__main__":
    sys.exit(main())
