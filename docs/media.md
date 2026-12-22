# Showing a file: PDF, audio, video

What the client can show in its own window under [0003](decisions/0003-licenses.md)'s licenses, for parity rows I3 to
I6. Researched on 2026-12-22 by a scout, from registries, sources and licensors' pages; what is proven by a trial says
so. How the screen shows a file that can only be downloaded is worked out with Jaime before it is built
([0009](decisions/0009-tighten-then-screens.md)).

| Kind | In the app | By | Greatest risk |
|---|---|---|---|
| PDF | Yes, by a trial | `hayro` 0.10, MIT or Apache-2.0, pure Rust, `unsafe` forbidden | Memory on a very large page: the client bounds what it asks for |
| MP3, FLAC, WAV, Vorbis | Yes | `symphonia` 0.6, MPL-2.0, without its `aac` feature; `cpal`, Apache-2.0 | Little |
| Opus | Yes | `opus-decoder` 0.1, MIT or Apache-2.0; else C's `libopus`, BSD-3 | A young decoder |
| AAC, M4A | Download | | A royalty: the licensor asks one of who ships a decoder |
| Video | Download, or the system's own player | | H.264 and AAC royalties; GStreamer and FFmpeg are LGPL or GPL; Linux has no decoder of its own |

**The PDF trial** (2026-12-22, the development laptop, release, one page at a time at 150 dpi). The demo tree's 21 PDFs,
up to 12 pages of each spread over it, 194 in all, each compared with poppler's drawing in blocks of 8 by 8 pixels.

- All 21 open, in 3 ms at most, one of 412 pages among them, and no page failed.
- The median page takes 3 to 23 ms, and the slowest of an ordinary size 544 ms, a first page: off the interface's thread,
  and that is quick enough.
- 19 files differ from poppler's plainly in 0.2% of a page at most. Seen side by side, the other two (2.3% and 5.2%)
  hold the same text in another face, where the file embeds none; for one, `hayro` chose a serif, truer to the original,
  and poppler a sans. Bulgarian, Greek and Polish are right.
- Memory peaks at 28 to 67 MB, but for one scan whose page is 8357 by 5339 pixels at that scale: 705 MB. So the client
  chooses a page's scale by a limit on its pixels, and never by the page alone. `hayro` also cuts a page's sides to
  16 bits, and its cache of a document can't yet be cleared.
- The program is 9.6 MB, fonts and character maps included.
- Untried: Chinese, Japanese and Korean without embedded fonts, encrypted files, and files made to do harm.

**The demo's audio and video,** by `ffprobe`: both Ogg files are Vorbis, which plays; the MP4 is H.264 with AAC, and the
Matroska file MPEG-4 with MP3, which don't.

**What the service stores.** Its reader types WAV, FLAC, MP3, Ogg and MP4 audio, MP4, Matroska, WebM, AVI, MPEG and Ogg
video, and PDF. The web client hands each to the browser, so it plays what the browser can. The demo tree names 21 PDFs,
2 Ogg files, 1 MP4 and 1 Matroska.

**Kept in reserve.** PDFium, through `pdfium-render`, if `hayro` isn't good enough: a prebuilt C++ library of about 4 MB
compressed for each platform, with notices of its own. Video by the system's decoders (Media Foundation, AVFoundation,
MediaCodec) leaves the royalties with the system's maker, as we read it; it is a code path for each platform, and none
on Linux.

**A trap.** `rodio`'s default features turn AAC on. `cargo deny` reads crates' own licenses, and not those of the C
libraries they link or the data they embed.
