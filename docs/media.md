# Showing a file: PDF, audio, video

What the client can show in its own window under [0003](decisions/0003-licenses.md)'s licenses, for parity rows I3 to
I6. Researched on 2026-12-22 by a scout, from registries, sources and licensors' pages; what is proven by a trial says
so. How the screen shows a file that can only be downloaded is worked out with Jaime before it is built
([0009](decisions/0009-tighten-then-screens.md)).

| Kind | In the app | By | Greatest risk |
|---|---|---|---|
| PDF | Yes | `hayro` 0.10, MIT or Apache-2.0, pure Rust | How true, fast and safe it is on real files: a trial decides |
| MP3, FLAC, WAV, Vorbis | Yes | `symphonia` 0.6, MPL-2.0, without its `aac` feature; `cpal`, Apache-2.0 | Little |
| Opus | Yes | `opus-decoder` 0.1, MIT or Apache-2.0; else C's `libopus`, BSD-3 | A young decoder |
| AAC, M4A | Download | | A royalty: the licensor asks one of who ships a decoder |
| Video | Download, or the system's own player | | H.264 and AAC royalties; GStreamer and FFmpeg are LGPL or GPL; Linux has no decoder of its own |

**What the service stores.** Its reader types WAV, FLAC, MP3, Ogg and MP4 audio, MP4, Matroska, WebM, AVI, MPEG and Ogg
video, and PDF. The web client hands each to the browser, so it plays what the browser can. The demo tree names 21 PDFs,
2 Ogg files, 1 MP4 and 1 Matroska.

**Kept in reserve.** PDFium, through `pdfium-render`, if `hayro` isn't good enough: a prebuilt C++ library of about 4 MB
compressed for each platform, with notices of its own. Video by the system's decoders (Media Foundation, AVFoundation,
MediaCodec) leaves the royalties with the system's maker, as we read it; it is a code path for each platform, and none
on Linux.

**A trap.** `rodio`'s default features turn AAC on. `cargo deny` reads crates' own licenses, and not those of the C
libraries they link or the data they embed.
