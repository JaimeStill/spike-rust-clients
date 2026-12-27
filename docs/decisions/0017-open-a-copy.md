# 0017: Opening a copy in a person's own program

State: Built beneath the screen, 2026-12-26 (m3-open-copy), and proposed until Jaime has read it. The button came with m3-open-button, and isn't there on a phone, which opens nothing yet.
It was run on Linux alone, over a bus with a made-up portal; what stands here of macOS and Windows is compiled and read in
their documentation, and nobody has seen it.

"Open a copy" hands a file that Mikoshi can't show to a program that can. The file comes from anybody who may upload, so
most of this is about what isn't opened.

## Decided

1. **An allowed list, by three that agree.** The name's ending, the media type and what the bytes begin with or hold have to be of
   one kind on the list (`native_open::kind`). All else goes by Download alone, and isn't even fetched for this.
2. **On Linux the desktop's portal, asked by ourselves** (`org.freedesktop.portal.OpenURI`), as the file dialog is
   ([0013](0013-files-in.md)): one owner for both, in `native-open`. On macOS and Windows `opener` 0.9 (MIT or Apache-2.0).
   No `xdg-open`: without a portal the person is told what to install.
3. **The system's mark first:** `com.apple.quarantine` on macOS, `Zone.Identifier` with zone 3 on Windows. A file that can't be
   marked isn't opened. Linux has no such mark.
4. **The copy is private and only to be read,** in `copies/<digest>/<its name made safe>` in the client's state folder: the file 0400, its
   folders 0700. Not in the cache's folder, which any program that frees room may empty.
5. **It is cleared by what lies there,** as the client opens and after each new copy: those handed out more than 7 days ago, and over 2 GB
   those handed out longest ago, but none handed out within a day, since a program may be about to read it. A crash leaves nothing
   that this doesn't clear.
6. **A changed copy is the person's work.** Each is read through before it is handed out and before it is removed. A changed one is
   neither: a fresh one is put beside it ("plan (1).docx"), and the answer names where the changed ones lie. There is no manager of copies.
   One that a program saves in the moment of clearing goes back to its name, or, on a disk without hard links, stays under a numbered one.
7. **It outlives the right to its item, and isn't handed out by itself.** The person was given it, as with Download, so a copy stays its
   7 days though the item is gone or refused since. But it is handed out again only for the item that shows, as the service gave it to
   this person last (`State::check` of `Command::OpenCopy`), and never because its digest is on the disk.
8. **The answer claims no more than is known** (`native_open::opener::Answer`): `Opened` says that the system took the file. `Dismissed` is, on
   Linux, a person who closed the system's question or a kind that no program there opens: the portal answers both alike.

## The list

| Opened | Known by |
|---|---|
| docx, xlsx, pptx | An archive whose `[Content_Types].xml` has the main part's type, and names no macro; no part called `vbaProject` |
| odt, ods, odp, epub | An archive whose first part is `mimetype`, not packed, with that type in it |
| doc, xls, ppt | How a compound file begins |
| rtf, pdf | How they begin |
| png, jpg, gif, webp, tiff, bmp, heic | How they begin |
| mp3, wav, flac, ogg, m4a, aac, mp4, mov, mkv, webm, avi | How they begin |

Not on it, on purpose: documents with macros by name (docm, xlsm), web pages and SVG, which hold scripts; plain text and CSV, since a
script is text and a table's cell may be a formula that starts something; archives, mail and OneNote, which carry other files.

## The macro try

LibreOffice 26.8.3.1 as it comes, with a new profile, without a window, in a sandbox without a network or the person's home. Each
file has a macro that runs as the file opens and writes a file:

| File | As it comes | With macro security at its lowest |
|---|---|---|
| .doc, `AutoOpen` and `Document_Open` | Nothing written | Both written |
| .xls, `Auto_Open` and `Workbook_Open` | Nothing written | Both written |
| .odt and .ods, a Basic macro on opening | Nothing written | Written |
| .docm called .docx, .xlsm called .xlsx | Nothing written | Written |

The right column shows that the macros work, so the left one means something. The last row is what the content types are read for: such a
file is refused whatever it is called, and the person is told that it holds a macro. So .doc and .xls are allowed.

And .ppt: one with six macros by the names that run on opening, on a slide and at the end wrote nothing, opened or shown, at either setting.
LibreOffice makes no macro of a .ppt's project: it carries the bytes along (`SeekOle` in its `svdfppt.cxx`), and they were in the file that it
saved again, so it had found them. What a click on a shape starts wasn't tried, for .ppt, .pptx or .odp.

Whoever has set that security to its lowest runs the macros of a .doc from Mikoshi as they do one from their mail.

Office on Windows, by [its documentation](https://learn.microsoft.com/en-us/microsoft-365-apps/security/internet-macros-blocked) (read
2026-12-26): "macros in files from the internet are blocked" where the file has the Mark of the Web with `ZoneId` 3. That holds for Word, Excel
and PowerPoint among others, by default from version 2206 of the Current Channel and 2208 of the slower ones. Three things pass it: a trusted
location, a publisher that the person trusts, and a policy. The mark is kept only on NTFS. It "doesn't affect Office on a Mac".

## What it doesn't hold back

- **macOS' `open` is found by the `PATH`.** `opener` starts it by its name and takes no path for it. Whoever can set the `PATH` of this program
  runs programs as the person already.
- **Stop, in the moment of asking.** macOS and Windows take nothing back once they are asked, so what is let go of then may open.

- **A document may fetch or embed.** A template by a link, or a file within a document, is up to the program that shows it.
- **A fault in that program.** A picture or a font that breaks its decoder does so as it would from Download.
- **An archive that two programs read differently.** The list is read by the crate `rawzip`. Office reads its own way.

An archive is read by `rawzip`, which walks its directory part by part, in 64 KiB that we give it, and sets nothing aside by what a file declares. It
is under the MIT license, has no dependencies and no unsafe code, is from January 2025, and gitoxide writes its archives by it. The `zip` crate was
tried first: it goes back to an earlier end for reasons of its own, and makes room for as many parts as a file tells of, so each fence around it
had a gap. It makes the archives of our tests now. No more than 5 MiB are read of an archive, about 50,000 parts, which bounds the time.

An archive has one directory: the one that its last end tells of, right before that end. It is refused with something after its end, with a
directory elsewhere, with more or fewer parts than are told, with two lists of what it holds, and with the larger record for more than 65,534 parts
or 4 GB.

A second end by itself is no reason: 5 of 241 archives of Office, LibreOffice and others that were looked at have one in reach,
as a chart has whose table is a workbook within. Of the 166 files among what was found whose kind is on the list, 156 are handed over. The other
ten are four that are empty or cut short, two that are encrypted, one with macros, and three made for a test that don't name their type.

## Refused

- **A shared temporary folder:** others may read or guess a name in it, and the system may empty it while a program reads.
- **Removing the copy once the program ends:** no system says when, and one program often opens many files.
- **Bringing changes back:** another feature. The card says that they don't come back.
- **`ashpd`:** a second major version of zbus, as in 0013.
