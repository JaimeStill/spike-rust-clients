# 0013: How files reach the app

State: Proposed, 2026-12-23, from the probe before checkpoint 6 (parity rows U1 to U6, issue 82). Nothing here is built.

The probe ran on Linux with eframe 0.38.1, egui-winit 0.38.1, winit 0.30.13 and smithay-clipboard 0.7.3. A GTK 4 program
of its own was the source, a virtual pointer dragged, and sway 1.12 and Hyprland 0.57.2 were the compositors, each
headless in a sandbox. GNOME and KDE were read in their source, and so were X11, Windows and macOS.

## What is recommended

1. **Take drops on Wayland now, on the clipboard's own data device.** Keep a patched copy of `smithay-clipboard` (MIT,
   856 lines) in this repository, named by `[patch.crates-io]` in both workspaces, until eframe is on winit 0.31.
2. **Pick files on Linux by asking the desktop's portal ourselves,** with `zbus`, which is in the tree already. Use `rfd`
   on Windows and macOS alone.
3. **Say it where neither way is there.** With no portal, picking is off with a note that says what to install, and
   dropping still works ([0010](0010-system-libraries.md)).

## Dropping on Wayland: one data device for each program

A second `wl_data_device` beside the clipboard's isn't safe. Compositors differ in which of a program's devices they tell:

| Compositor | Who is told of a drag | Who is told of the clipboard | How it is known |
|---|---|---|---|
| sway (wlroots) | Every device | Every device | Run, and `wlr_drag.c` |
| Hyprland | The first one made | The first one made | Run, and `dataDeviceForClient` in `DataDevice.cpp` |
| GNOME (Mutter) | One | Every one it still lists; one made while the program has no focus takes the older one's place | `meta-wayland-data-device.c`: `meta_wayland_drag_grab_set_focus`, `get_data_device` |
| KDE (KWin) | Every device | Not read | `seat.cpp`: `setDragTarget` |

On Hyprland, the same program with the two devices made in either order:

- **Ours first:** the drop came. The clipboard's device heard nothing, and pasting worked only because egui falls back to
  the data-control protocol, which GNOME doesn't have.
- **Ours a second later:** pasting worked, and the drop was refused; our device heard nothing.

egui makes the clipboard's device on a thread of its own, so which is first is a race. By its source, GNOME prefers the
later one, so no fixed order suits both. The patch of winit 0.30 in egui's issue 8805 also adds a second device.

**On the clipboard's own device both work,** on sway and on Hyprland: the drop, then a paste from another program, then a
copy to one. The patch is smithay-clipboard's pull request 68, 244 lines, open since 2026-12-19. Its author expects it to
be refused, since that crate takes only fixes. We would change it in four places:

- It ignores a drop unless it was told the action `copy`. Hyprland told the target no such thing, so **as published it
  loses every drop there**. Without that test the drop arrives.
- It reports neither the place nor that files are over the window. Both are in the events it gets.
- It reads up to 16 MiB, and has no limit on the number of files.
- It takes no portal key.

### What a drop does

By a probe device of ours, alone in its program on sway, and made first on Hyprland:

| Case | Result |
|---|---|
| Five entries, one a folder: spaces, `%`, Japanese, accents | All five paths, exact, with the place of the drop |
| An `sftp:` or `https:` address, `file://` with another host, a relative name | Refused one by one; the files beside them arrive |
| `file://localhost/…`, and a name that isn't UTF-8 | The right path |
| A name holding `%00` | **A path with a NUL in it:** our code has to refuse it |
| The pointer leaves, or the app refuses | The source hears that it was cancelled |
| The source dies while over the window | We hear that the drag left |
| The source is killed at the drop | On sway an empty list, which is a failure to tell. On Hyprland it had written the list by then |
| The source writes part and dies | **The part arrives as if whole,** its last name cut: `/tmp/fil`. Nothing in the protocol tells |
| The source writes part and hangs (sway) | Given up after 5 s, and the program goes on |
| A list of 3 MB | Given up at 1 MiB |
| Two drops, one after the other | Both |

GTK and Qt end every line of the list, as RFC 2483 asks (`gdkcontentserializer.c`, `qmimedata.cpp`). So a list whose last
line isn't ended is refused as cut short. Whether every file manager ends it is unknown.

**The portal's key** (`application/vnd.portal.filetransfer`) lets a sandboxed program hand over files. The key was read and
`RetrieveFiles` asked, against a stand-in of ours: paths, a refused key, and no portal each came out right. The real
document portal needs FUSE and didn't start in the sandbox. `text/uri-list` goes first, and the key only where no list is
offered.

### The other ways

| Way | Cost | Why not |
|---|---|---|
| A second device of ours | About 215 lines in the probe | Loses drops or the clipboard, by the compositor |
| One device of ours, and egui's clipboard off | Those, and copy, paste and X11's clipboard: about 200 more, an estimate | egui-winit handles Ctrl+V itself and would find nothing to paste |
| Wait for winit 0.31 | None now | No date: see below |
| No drops on Wayland, and say so | A line of text | U2 fails there |

### winit 0.31

Beta 5 (2026-12-08) has `DragEntered`, `DragMoved`, `DragDropped` and `DragLeft`, with places, reads by type, and has the
clipboard on the same interface, so one owner can hold both. Its milestone has 25 issues open and no date. eframe names no
version for the move: its draft (pull request 7731) is open, a fuller one (8767) was closed on 2026-10-22, and a
maintainer wrote in July that they need a proper winit release first. We own the patch until then, and it goes in the
change that brings that eframe.

## Picking

`rfd` 0.18.0 and about 40 lines of ours were each run against the real portal, with its GTK dialog:

| | `rfd` | Ours, by `zbus` |
|---|---|---|
| Frames go on while the dialog is open | Yes, on a thread | Yes, on a thread |
| A file named `100%.txt` | The right path | The right path |
| The person cancels | `None` | Cancelled |
| No portal | `None`, the same, after trying `zenity` | Says so, with the bus's words |
| The app closes the dialog | It has no way | `Request.Close`, tried |
| The portal dies meanwhile | No answer in 5 s; it waits with no limit | No answer in 5 s either: ours must watch the portal's name |
| Brings, on Linux | Itself, and loads `libdbus` when used | Nothing |

- **Several files are unproven.** Both asked for several (`multiple`) and read a list, but the run chose one file.
- **`rfd` breaks our ban on `pollster`** on Linux, which `deny.toml` allows to eframe alone. On Windows it adds itself
  (MIT), on macOS also `dispatch2` and `objc2-uniform-type-identifiers` (Zlib, Apache-2.0 or MIT). Licenses, sources and
  advisories pass `native/deny.toml`, whose lists `mikoshi/deny.toml` shares.
- **`ashpd` 0.14.3** brings a second major version of `zbus`.
- The dialog had no parent window. To stand over ours it needs the window's name by `xdg-foreign`; not tried.

## X11, Windows and macOS

Read in winit 0.30.13 and egui-winit 0.38.1; nothing was run.

| | X11 | Windows | macOS |
|---|---|---|---|
| Several files | One event each | One event each | One event each |
| Files over the window | Told once, by path | Told once, by path | Told once, by path |
| **Place, over or dropped** | Never: it is in the message, and left out | Never | Never |
| What isn't a file | One such entry loses the whole drop, silently | Refused | Refused |

A folder comes as a path like any other. On these three the place is unknown. egui's last pointer place may be old, so it
isn't used as one.

## The port

One event and one ask, in `native-toolkit` (layer 5), beside `Event::Text` and `Backend::copy`, as plain data:

```rust
/// Files from outside the app.
enum Files {
    /// Files are over the window, at a place where the system tells one.
    Over(Option<Point>),
    /// They went, and nothing was dropped.
    Left,
    /// Dropped, or picked. What was refused is told, not hidden.
    Came { paths: Vec<PathBuf>, refused: Vec<Refused>, at: Option<Point> },
    /// None came: cancelled, no picker here, too many, cut short, or too slow.
    None(Why),
}

/// Asks the person to pick files. The answer is a [`Files`]. A second ask while one is open does nothing.
fn pick(&mut self, title: &str);
```

- **`native-egui` (layer 6) makes them,** in one module: the patched clipboard's drops on Wayland, winit's `DroppedFile`
  elsewhere, the portal, and `rfd`. One function reads a list, whatever brought it. The toolkit finds what is under the
  place, as for the pointer. Where there is no place, the files go to the one part of the screen that takes them.
- **The app decides what becomes of them.** `mikoshi-state` holds the rows. Nothing opens a file on the window's thread.
- When a second program needs the picker, it moves to layer 2, since of the window it needs only a name.

**Limits, all proposed:** 1 MiB of list, 1000 files, and 5 s for a source to write it. Over any of them the whole drop is
refused, and said. No byte of a file is read when it arrives: each path is looked at for its kind and size, off the
window's thread. Its bytes are read in chunks as they are sent, so memory holds one chunk for each upload that runs. So
there is no limit on the bytes of a drop; what one upload may weigh is for the slice that builds U3 to find in the service.

## The cost

About a slice, estimated from the probe's sizes: the patch, some 300 lines with our changes, on top of 856 that aren't
ours; the portal, about 120 with its limits; the port, the list and `rfd`, about 150; and tests beside them.

## What remains unknown

- GNOME and KDE were never run, nor a real file manager, touch, or Hyprland on a real screen.
- The failures above were tried with the probe's own reader, not with the patch's.
- A folder: refuse it with a note, or add what is in it? The default is to refuse it.
- A real sandboxed source, with the document portal; and X11, Windows and macOS on a machine.
- Whether the phone samples, members of `native/`, still build with the patch.
