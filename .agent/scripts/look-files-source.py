"""A window to drag files from, as from a file manager's, for look-files.sh. GTK 4.

usage: look-files-source.py files PATH... | raw FILE | partial FILE SIGNAL
  files    drags the paths, as GTK writes their list
  raw      drags a list with the bytes of FILE
  partial  writes the bytes of FILE, and then gets the signal itself, such as SIGKILL
"""
import os
import signal
import sys

import gi

gi.require_version("Gdk", "4.0")
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, Gio, GLib, GObject, Gtk  # noqa: E402

mode, args = sys.argv[1], sys.argv[2:]


def say(*words):
    print("source:", *words, flush=True)


class Partial(Gdk.ContentProvider):
    def do_ref_formats(self):
        return Gdk.ContentFormats.new(["text/uri-list"])

    def do_write_mime_type_async(self, _mime, stream, *_):
        with open(args[0], "rb") as file:
            stream.write(file.read(), None)
        stream.flush(None)
        os.kill(os.getpid(), getattr(signal, args[1]))


def content():
    if mode == "files":
        files = Gdk.FileList.new_from_list([Gio.File.new_for_commandline_arg(it) for it in args])
        return Gdk.ContentProvider.new_for_value(GObject.Value(Gdk.FileList, files))
    if mode == "partial":
        return Partial()
    with open(args[0], "rb") as file:
        return Gdk.ContentProvider.new_for_bytes("text/uri-list", GLib.Bytes.new(file.read()))


def begin(_, drag):
    say("drag begins")
    drag.connect("drop-performed", lambda _: say("dropped"))
    drag.connect("dnd-finished", lambda _: say("finished"))
    drag.connect("cancel", lambda _, why: say("cancelled", why.value_nick))


def activate(app):
    label = Gtk.Label(label="drag me", hexpand=True, vexpand=True)
    drag = Gtk.DragSource(actions=Gdk.DragAction.COPY | Gdk.DragAction.MOVE)
    drag.connect("prepare", lambda *_: content())
    drag.connect("drag-begin", begin)
    label.add_controller(drag)
    window = Gtk.ApplicationWindow(application=app, title="source", child=label)
    window.present()
    say("ready")


app = Gtk.Application(flags=Gio.ApplicationFlags.NON_UNIQUE)
app.connect("activate", activate)
app.run([])
