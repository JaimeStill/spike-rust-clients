# 0013: How files reach the app

State: Built for the platform, 2026-12-23 (issue 82), and proposed until Jaime has read it. The client's own dialog and
rows (parity rows U1 to U6) aren't. What was built, and where it departs from the probe, is in
[As built](#as-built); the rest is the probe's own findings, as they were.

The probe ran on Linux with eframe 0.38.1, egui-winit 0.38.1, winit 0.30.13 and smithay-clipboard 0.7.3. A GTK 4 program
of its own was the source, a virtual pointer dragged, and sway 1.12 and Hyprland 0.57.2 were the compositors, each
headless in a sandbox. GNOME and KDE were read in their source, and so were X11, Windows and macOS.

## What was recommended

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

One event and one ask, in `native-toolkit` (layer 5), as plain data (`files.rs`, `backend.rs`):

```rust
enum Files {
    /// Files are over the window, at a place where the system tells one.
    Over(Option<Point>),
    /// They went, and nothing was dropped.
    Left,
    /// Dropped, or picked, with what was refused of them.
    Came { list: FileList, at: Option<Point> },
    /// None came, and why.
    None(NoFiles),
}

/// Asks the person to pick files, by this title; with none, takes the ask back.
fn pick(&mut self, title: Option<&str>);
```

- **`FileList` is the one reader,** whatever brought the list. Its fields are private, so no path passes it by. It takes
  the bytes of a list, addresses, or paths, touches no disk and no system, and runs on every platform.
- **A program says in `Page::files` what files do,** as `Page::write` says of text: a function from what came, and the
  controls beneath its place, to a command. Under a dialog that covers it, no control is told. With no place, it is told
  none.
- **`native-egui` (layer 6) makes the events:** `drops.rs` on Wayland, winit's own elsewhere, `portal.rs` and `pick.rs` for
  the dialog. `files.rs` is the one door they come in by. It asks the disk what each path is, on a thread, and opens no
  file.
- **One dialog at a time.** A second ask does nothing while one is open. Each ask that opened one has one answer, a late
  answer to an ask that was taken back is dropped, and a window with no dialog says so.
- When a second program needs the picker, it moves to layer 2, since of the window it needs only a name.

**Limits:** 1 MiB of list, 1000 entries, 5 s for a source to write it, and 5 s for the disk to say what the files are. Past
any of them the whole drop is refused, and told. What one upload may weigh is for the slice that builds U3.

**Refused one by one,** by name and reason, while those beside them arrive: what is on the web or another machine, a
folder (A20 in [questions](../../context/questions.md)), a pipe or a device, what isn't there, a NUL in a name, a path that
starts nowhere, and an address that the URL standard would mend in silence into another file's: one with a bare `?`, `#`,
`\` or control character, or a space at its end.

## As built

| Part | Where | Lines |
|---|---|---|
| The patch | `native/patched/smithay-clipboard`: `drops.rs`, with 3 lines more in `lib.rs`, and 8 more and 27 fewer in `state.rs` | 245, on 856 that aren't ours |
| The port and the list | `native-toolkit`'s `files.rs` | 264 |
| Drops, the door, the dialog | `native-egui`'s `drops.rs`, `files.rs`, `pick.rs`, `portal.rs` | 839, tests with them |

- **The portal's key isn't taken.** A source that offers only the key hands over nothing. None was found that does, it can't
  be tried without the document portal, and it would be a second way in for a stranger's list.
- **The patch leaves the data device as it was.** Pull request 68 also makes one for a seat with a pointer and no keyboard,
  which would change when the clipboard hears; such a seat gets no drops.
- **`finish` is sent only where the action `copy` was told.** Without one it is an error of the protocol, which ends the
  program. Hyprland tells none, and its source heard that it was finished all the same.
- **The program closes the dialog by leaving the bus:** the portal closes the dialogs of a peer that goes, which also holds
  where the program dies. Each ask has a connection of its own.
- **The dialog stands over the window,** by `xdg-foreign` on Wayland, tried, and by the window's number on X11, not tried.
  Where the name can't be had it stands by itself.
- **`rfd` can't close its dialog** on Windows and macOS. Taking the ask back answers at once, and what is picked there
  still is dropped.
- **A window tells its source that it takes files anywhere,** also where nothing beneath the pointer does: the compositor
  is answered before the program has seen the place.
- **A list cut exactly at a line's end can't be told** from a whole one.
- **A bus that never authenticates, or a disk that never answers, keeps a thread** until the program ends. The person can
  cancel the first, and the second is given up after 5 s.

**What was run,** by `mise run look:files`, in sway and in Hyprland, each headless with a bus of its own:

| | sway | Hyprland |
|---|---|---|
| A drop, a paste, a copy out, and a drop again | Kept | Kept |
| Three files from Thunar 4.20.10, a real file manager | Kept | Kept |
| Lists cut short, hung, of 3 MB, of 1001 files, with a NUL and a device; a drag that leaves; then a good drop | Kept | Kept |
| No portal: it says so. Three files picked at once. Cancelled by the person | Kept | Kept |
| The program takes its ask back, or ends: the dialog closes | Kept | Kept |
| The portal is killed, or what draws its dialog is: the ask ends | Kept | Kept |

## What remains unknown

- GNOME and KDE were never run, nor touch, a real screen, or a source in a real sandbox.
- X11, Windows and macOS were never run with a real drop or dialog. `native-egui` passes clippy for the last two, and a test
  gives it files as winit does.
- A folder: refuse it with a note, or add what is in it? It is refused.
- Whether every file manager ends the last line of its list. GTK, Qt and Thunar do.
