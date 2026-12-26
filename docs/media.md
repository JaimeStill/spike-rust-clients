# Showing a file: PDF, audio, video

What the client can show in its own window under [0003](decisions/0003-licenses.md)'s licenses, for parity rows I3 to
I6. Researched on 2026-12-22 by a scout, from registries, sources and licensors' pages; what is proven by a trial says
so. How the screen shows a file that can only be downloaded is worked out with Jaime before it is built
([0009](decisions/0009-tighten-then-screens.md)).

| Kind | In the app | By | Greatest risk |
|---|---|---|---|
| PDF | Shows, by `native-pdf` ([0016](decisions/0016-pdf.md)) | `hayro` 0.10, MIT or Apache-2.0, pure Rust, `unsafe` forbidden in its own crate, not beneath it | A file made to do harm: so each page is drawn in a process of its own |
| MP3, FLAC, WAV, Vorbis | Plays, by `native-sound` ([0012](decisions/0012-media.md)), from its card in an item; nobody has heard it from the app, nor at all on macOS or Windows | `symphonia` 0.6, MPL-2.0, without its `aac` feature; on Linux the messages of `pulseaudio`, MIT, and elsewhere `cpal`, Apache-2.0 | A damaged file on which the decoder panics: caught, which rests on unwinding |
| Opus | The same | `ropus` 0.14, BSD-3, pure Rust, [patched](../native/patched/ropus/PATCHED.md) to hold no unsafe code | It is young, and the patch is ours to keep |
| AAC, M4A | Download; on Linux by the system's GStreamer, as a video is | `native-video` plays a file that has sound alone too; no screen has it yet | A royalty: the licensor asks one of who ships a decoder |
| Video | On Linux plays, by `native-video` ([0012](decisions/0012-media.md)), where the system has GStreamer; no screen has it yet. Elsewhere a download, or the system's own player | The system's GStreamer, in a confined program apart | H.264 and AAC royalties, if we shipped a decoder; on Linux the library may be missing ([0010](decisions/0010-system-libraries.md)) |

**The PDF trial** (2026-12-22, the development laptop, release, one page at a time at 150 dpi). The demo tree's 21 PDFs,
up to 12 pages of each spread over it, 194 in all, each compared with poppler's drawing in blocks of 8 by 8 pixels.

- All 21 open, in 3 ms at most, one of 412 pages among them, and no page panicked; `hayro` reports no error of a page.
- The median page takes 3 to 23 ms, and the slowest of an ordinary size 544 ms, a first page: off the interface's thread,
  and that is quick enough.
- 19 files differ from poppler's plainly in 0.2% of a page at most. Seen side by side, the other two (2.3% and 5.2%)
  hold the same text in another face, where the file embeds none; for one, `hayro` chose a serif, truer to the original,
  and poppler a sans. The Greek page looked at is right, and the
  Bulgarian and Polish ones differ in no block. Such a comparison can't see a wrong glyph of like weight.
- Memory peaks at 28 to 67 MB, but for one scan whose page is 8357 by 5339 pixels at that scale: 705 MB, the trial's own
  copies among them. So the client
  chooses a page's scale by a limit on its pixels, and never by the page alone. `hayro` also cuts a page's sides to
  16 bits, and its cache of a document can't yet be cleared.
- The program is 9.6 MB, fonts and character maps included.
- Untried then, and tried on 2026-12-25 ([0016](decisions/0016-pdf.md)): Chinese, Japanese and Korean without embedded
  fonts, which are left out; encrypted files; and files made to do harm.

**The audio trial** (2026-12-22, the same laptop, release, decoding only: nothing was played). The demo's two Vorbis
files, and one of them made into MP3, FLAC, WAV and Opus, each compared with ffmpeg's samples and again after a seek.

- Vorbis, MP3, FLAC and WAV decode at 1,300 to 3,800 times real time and agree with ffmpeg to 120 dB or better, which is
  past hearing, in the half second compared at the middle of each. A seek takes under 1 ms and lands within 50 ms before the place asked for. After a seek in Vorbis the time told is
  one block, 1,024 frames or 23 ms, behind the sound.
- An MP3 cut short and an Ogg file with noise written into it decode to the end of what is there, with no panic.
- Opus by `libopus`: 680 to 1,030 times real time, and right. By the pure Rust `opus-decoder`, 7 times in mono, and the
  stereo file wasn't done in 20 s: refused. The trial's program was then changed to
  `libopus`, so that figure can't be run again as it stands.
- Playing it was untried then: it is built since ([0012](decisions/0012-media.md)), with `ropus` in the place of `libopus`.

**The demo's audio and video,** by `ffprobe`: both Ogg files are Vorbis, which plays; the MP4 is H.264 with AAC, and the
Matroska file MPEG-4 with MP3. Both play by `native-video` where the system has GStreamer with FFmpeg's plugin.

**What the service stores.** Its reader types WAV, FLAC, MP3, Ogg and MP4 audio, MP4, Matroska, WebM, AVI, MPEG and Ogg
video, and PDF. The web client hands each to the browser, so it plays what the browser can. The demo tree names 21 PDFs,
2 Ogg files, 1 MP4 and 1 Matroska.

**Kept in reserve.** PDFium, through `pdfium-render`, if `hayro` isn't good enough: a prebuilt C++ library of about 4 MB
compressed for each platform, with notices of its own. Video by the system's decoders (Media Foundation, AVFoundation,
MediaCodec) leaves the royalties with the system's maker, as we read it; it is a code path for each platform, and none
on Linux.

**A trap.** `rodio`'s default features turn AAC on. `cargo deny` reads crates' own licenses, and not those of the C
libraries they link or the data they embed. `hayro` embeds the Foxit fonts of PDFium, BSD-3, and a CGATS color
profile: M4's notices name both.
