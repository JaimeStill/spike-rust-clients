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
line isn't ended is refused as cut short. Whether every file manager ends it is unknown. (That was wrong: see
[As built](#as-built).)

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

One event and one ask, in `native-toolkit` (layer 5), as plain data (`files.rs`, `picking.rs`, `backend.rs`):

```rust
enum Files {
    /// Files are over the window, at a place where the system tells one.
    Over(Option<Point>),
    /// They went, and nothing was dropped.
    Left,
    /// They were dropped: which, and what was refused of them, or why none came.
    Dropped { files: Result<FileList, NoFiles>, at: Option<Point> },
    /// The answer to an ask for them, which each has once.
    Picked(Result<FileList, NoFiles>),
}

/// Asks the person to pick files, by this title; with none, takes the ask back.
fn pick(&mut self, title: Option<&str>);
/// Whether such an ask waits, until the frame that hears its answer.
fn is_picking(&self) -> bool;
```

- **`FileList` keeps what is true on every system:** each path is whole and has no NUL, what isn't taken is refused by name
  with its reason, and the limits on count and weight. Its one constructor takes entries as they are read and stops at the
  first over a limit, so a hostile list is given up before it is all read, and what reads it knows no limit. Its fields are
  private, so no path passes it by.
- **Each technology is a provider, in one place: `native-egui`'s `files/providers/`.** `uri_list.rs` reads the freedesktop
  desktops' list and is built for Linux alone; `wayland.rs` and `portal.rs` bring one; `winit.rs` and `rfd.rs` hand on
  paths as they come. A phone's goes beside them; `phone.rs` says today that there is none. `files/mod.rs` above them is the
  one door to the window. It asks the disk what each path is, on a thread, and opens no file.
- **A program says in `Page::files` what files do,** as `Page::write` says of text: a function from what came, and the
  controls beneath its place, to a command. Under a dialog that covers it, no control is told. With no place, it is told
  none.
- **`Picking` owns the ask, for every backend:** one dialog at a time, one answer to each ask, a late answer dropped, and
  what was opened closed. A backend holds one and does as it says. A program needs no note of its own that a dialog is
  open, and a drop that fails meanwhile isn't taken for its answer.
- When a second program needs the picker, it moves to layer 2, since of the window it needs only a name.

**Limits:** 1 MiB of list, 1000 entries, 5 s for a source to write it, and 5 s for the disk to say what the files are. Past
any of them the whole drop is refused, and told. What one upload may weigh is for the slice that builds U3.

**Refused one by one,** by name and reason, while those beside them arrive: what is on the web or another machine, a
folder (A20 in [questions](../../context/questions.md)), a pipe or a device, what isn't there, a NUL in a name, and a path
that starts nowhere. Of an address, also what leads elsewhere than it says, or what the URL standard would mend in silence:
a step (`.` or `..`), plain or escaped, an escaped `/` in a name, a bare `?`, `#`, `\` or control character, and a space at
its end. So a path that comes is the one that was written, letter for letter.

### What a phone would change

Android gives a `content://` address and iOS one that is open only while the program holds its scope. Neither is a path that
any code may open later, so M4 may need `Files` to give files that can be opened. Nothing is built for it. It would change:

- **An entry of `FileList`:** from a `PathBuf` to a name, a size, and a way to open it that its provider makes: a file of
  the disk's, a descriptor from Android's `ContentResolver`, or a scoped address that is held until the file is dropped.
- **The rule that a path is whole,** which would be the desktop's kind of entry's own, and not the list's.
- **The look at the disk** (`refuse`, `looked_at`), which asks by path. A provider would say what its entry is.
- **Whoever reads the files,** which must open them by the entry and not by its path. It is worth having U3's upload take
  something to read from the start.

The events, `Picking`, the limits, and the refusals would stay.

## As built

| Part | Where | Lines |
|---|---|---|
| The patch | `native/patched/smithay-clipboard`: `drops.rs`, with 3 lines more in `lib.rs`, and 8 more and 27 fewer in `state.rs` | 245, on 856 that aren't ours |
| The port, the list, the ask | `native-toolkit`'s `files.rs` and `picking.rs` | 271 |
| The door and the providers | `native-egui`'s `files/` | 1307, tests with them |

- **The portal is known by its owner on the bus.** Any program can send a signal straight to ours, and at first one that
  guessed the request's name could have picked files for the person. An answer is taken from the portal's owner alone, its
  end from the bus alone, the call goes to that owner, and each request's name is random. A portal that names a request by
  itself, as before 0.9, is told as failed.
- **The portal's key isn't taken.** A source that offers only the key hands over nothing. None was found that does, it can't
  be tried without the document portal, and it would be a second way in for a stranger's list.
- **The patch leaves the data device as it was.** Pull request 68 also makes one for a seat with a pointer and no keyboard,
  which would change when the clipboard hears; such a seat gets no drops.
- **`finish` is sent only where the action `copy` was told.** Without one it is an error of the protocol, which ends the
  program. Hyprland tells none, and its source heard that it was finished all the same.
- **The program closes the dialog by leaving the bus:** the portal closes the dialogs of a peer that goes, which also holds
  where the program dies. Each ask has a connection of its own, which is closed however the ask ends.
- **The dialog stands over the window,** by `xdg-foreign` on Wayland, tried, and by the window's number on X11, not tried.
  Where the name can't be had it stands by itself.
- **Why there is no dialog is said in the dialog that asks,** by its button: what to install, and that dropping still
  works. The bus's own words go to the log. At first they were shown to the person, in a note that covered what sends files.
- **`rfd` can't close its dialog** on Windows and macOS. Taking the ask back answers at once, and what is picked there
  still is dropped.
- **A window tells its source that it takes files anywhere,** also where nothing beneath the pointer does: the compositor
  is answered before the program has seen the place.
- **A last line with no end is taken,** where its source closed the list. At first the whole list was refused, by RFC 2483,
  and so was every download dragged from Chrome: Chromium joins the addresses and ends none, by its source, and so do
  Electron's programs and Yazi. GLib, Qt and Chromium take such a line too. A list over a limit or out of time is still
  refused whole.
- **So a source that dies as it writes can name a file that wasn't meant.** What comes is the start of a name, and most
  often no such file is there, which the disk says, and it is refused by itself. A line cut within an escape is refused as
  well. What remains is a start that is another real file, `report.pdf` of `report.pdf.bak`. Nothing tells it from the one
  that was meant, so **in the upload dialog every name can be seen before anything is sent, and the last always is,**
  since that is the one that was cut. Of a long list the names between show when asked for, and beside the button stands
  how many don't. A list cut at a line's end lacks the files after it, which can't be told either.
- **A bus that never authenticates, or a disk that never answers, keeps a thread** until the program ends. The person can
  cancel the first, and the second is given up after 5 s.

**What was run,** by `mise run look:files`, in sway and in Hyprland, each headless with a bus of its own:

| | sway | Hyprland |
|---|---|---|
| A drop, a paste, a copy out, and a drop again | Kept | Kept |
| Three files from Thunar 4.20.10, a real file manager | Kept | Kept |
| Two files as Chromium writes them, with no end, and `\n` or `\r\n` between | Kept | Kept |
| A download dragged from Chrome's own list of downloads | Kept | Kept |
| Lists cut short, hung, of 3 MB, of 1001 files, with a NUL and a device; a drag that leaves; then a good drop | Kept | Kept |
| No portal: it says so. Three files picked at once. Cancelled by the person | Kept | Kept |
| The program takes its ask back, or ends: the dialog closes | Kept | Kept |
| The portal is killed, or what draws its dialog is: the ask ends | Kept | Kept |
| Another program on the bus, told the request's name, forges the answer and the portal's end: nothing happens | Kept | Kept |

## What remains unknown

- GNOME and KDE were never run, nor touch, a real screen, or a source in a real sandbox.
- X11, Windows and macOS were never run with a real drop or dialog. `native-egui` passes clippy for the last two, and a test
  gives it files as winit does.
- A folder: refuse it with a note, or add what is in it? It is refused.
