# 0012: How sound and video are played

A draft of 2026-12-23, from the media probe before parity row I5. Nothing here is built. Jaime decides the questions
at the end, and works through how a file that can only be downloaded looks before that screen is made.

Measured on the development laptop, in release, with samples made by `ffmpeg`, 20 s each; the video is 1080p, a test
picture with noise. No sound left the machine: it was played to a null sink, in a sandbox without a sound device.

## The choice

1. **Sound is decoded and played by the app itself,** with no helper and no library that a system may lack.
2. **Video on Linux is decoded by a small helper program of ours,** which links the system's GStreamer. It turns one
   file into frames and samples, and does nothing else: the app plays the samples and shows the frames.
3. **On macOS and Windows the system's own player does video.** This is from its documentation, and untried.

So one helper isn't right for both. What needs a helper is C code that reads a stranger's file, and a library that may
be missing. Sound has neither.

## The service gives no ranges

`GET /api/items/{id}/content` always answers 200 with the whole body (`WriteObject`, go-web-sdk 0.22.0). A seek into
what hasn't come isn't possible, so a file is had whole, its digest checked, and then played. The web client does the
same, from a Blob. The app keeps the file in a private place and gives the helper its open descriptor, read only, as
standard input. No key, address or name goes to the helper.

## Sound

| Part | By | License |
|---|---|---|
| MP3, FLAC, WAV, Vorbis, and the containers | `symphonia` 0.6.1 with `mp3`, `flac`, `vorbis`, `pcm`, `wav`, `ogg`, `mkv`, `isomp4` | MPL-2.0 |
| Opus | `ropus` 0.14.0, a port of `libopus` to Rust | BSD-3 |
| To the sound server, on Linux | `pulseaudio` 0.3.2, which speaks its protocol over a socket | MIT |
| To the system, on macOS and Windows | `cpal` 0.18.2, untried here | Apache-2.0 |

- **It links nothing.** The probe's player needs the C library and its companions, and no other. PipeWire and
  PulseAudio both speak this protocol; only PipeWire's was tried. A system with ALSA alone has no sound from us, and
  is told so.
- **The samples arrive.** What a recorder heard at the null sink was compared with a WAV file, sample by sample: equal
  from start to end, through a pause of 1 s, a volume of a half, and two seeks. The blocks of 21 ms in which one of
  those happened couldn't be compared.
- **Speed:** 1,180 to 4,860 times real time, and Opus 350, 75 dB from `ffmpeg`'s, in one file of each. `ropus`
  replaces the C `libopus` that [media](../media.md) names, so no CMake. It is young, and has some 28 lines of unsafe
  code by a search; the parts of `symphonia` we use have none.
- **AAC is left out:** `symphonia`'s feature `aac`, off by default. A royalty is asked of who ships a decoder.
- **A trap:** PipeWire refuses a client that sends an empty cookie, which `Client::from_env` does where there is no
  cookie file. Sending 256 zero bytes works.

## Video on Linux

**The helper's life,** in milliseconds from its start: confined at 0.3, GStreamer ready at 0.9, our plugins loaded at
5 to 9, the first frame at 34 to 92 for VP8, VP9 and AV1, and at 105 to 160 for H.264 and HEVC by FFmpeg. So each file
gets a new helper.

| 1080p, played at its own speed | Helper, of one core | Its most memory | A seek, to the exact frame |
|---|---|---|---|
| VP9, 30 frames a second | 20% | 65 MB | |
| VP9, 60 | 34% | 66 MB | 46 to 193 ms |
| AV1 by `dav1d`, 60 | 29% | 145 MB | 49 to 126 ms |
| H.264 by FFmpeg, 60 | 19% | 220 MB | 32 to 110 ms |
| H.264 by OpenH264, 60 | 52%, with 99 of 360 frames over 5 ms late | 92 MB | |
| HEVC by `libde265`, 30 | 50% | 87 MB | |

**What passes between them** is one socket, the helper's standard output: a head of 32 bytes, then its bytes. The
helper says *ready*, *frame*, *sound*, *end* and *failed*; the app says *seek* and *one more*. Shared memory was tried
too, and isn't worth its descriptors and slots: a frame's copy into the app took 0.6 ms by it and 0.6 to 0.9 by the
socket.

- **The app always reads, and the helper sends only what it was given credit for.** So a frame waiting for its time
  never holds up the sound behind it, and a helper that sends more is ended. With credit for 4 frames and 32 pieces of
  sound, the app held 4 frames and 0.7 s of sound at most.
- **Each message carries the number of the seek it answers,** taken from the number GStreamer gives that seek. With
  one set beside the seek, 3 of 55 seeks showed a frame of the old place first; with this, none of 250.
- **Frames are sent as they are decoded,** in brightness and two colors (I420), and the window's own shader turns them
  into red, green and blue. In a window of the kind the app has, 1080p at 60 frames a second:

| Drawn by | App, of one core | Helper |
|---|---|---|
| The graphics card, from I420 | 8% | 37% |
| The graphics card, from RGBA that the helper made | 24% | 56% |
| Software, from either | 200% | 45 to 60% |

By software 588 of 600 frames were still shown. The app's other window, `native-headless`, draws no picture yet.

**It is confined by the kernel** before it loads GStreamer: Landlock (`landlock` 0.4.8, MIT or Apache-2.0) and a
filter of system calls (`seccompiler` 0.5.0, Apache-2.0 or BSD-3). It reads `/usr` and the one file. From within it,
reading `/home`, `/etc/passwd` and `/tmp`, TCP, UDP, starting a program and writing a file were each refused; without
the confinement each went through, but for TCP, where nothing listened. Where the kernel can't confine it, it doesn't
play.

**What the app does:**

| The helper | The app sees | Tried |
|---|---|---|
| Can't start, for GStreamer is missing | It exits with 127 before *ready* | Yes: at once |
| Dies | The socket closes | Yes |
| Hangs, starting or playing | Nothing for 3 s though credit is out: it is killed | Yes: gone in 1 to 3 ms |
| Floods | More than its credit | By a bound on bytes: ended 16 ms after its start |
| Takes too much memory | A limit of the helper's own, 1 GB; H.264 by FFmpeg fails at 512 MB | A picture of 16,000 by 9,000 pixels failed cleanly at 512 MB; at 1 GB it sent nothing for 3 s and was killed |

**Which plugins, and their licenses.** The helper turns GStreamer's own search off and loads plugin files by a list in
our code. What isn't on the list is never in the process, and no cache is written.

**A plugin can't be asked for its license.** `libav` says LGPL here, and the FFmpeg it loads says "GPL version 3 or
later" of itself. Arch, Debian and Fedora all build FFmpeg so. The plugin's word is about its own file. So a person
finds the license of each plugin on the list, and of the library under it.

| Kind | Plugins without GPL | Where they come from |
|---|---|---|
| WebM: VP8, VP9, Opus, Vorbis | `vpx`, `opus`, `vorbis`, `matroska` | The base and good sets |
| AV1 | `dav1d`, or `aom` | A package of its own, or the bad set |
| MP4, MOV: H.264 | `openh264` (BSD) | The bad set; Fedora has a package of its own |
| AAC | `fdkaac`, under Fraunhofer's own license | Arch's and Fedora's bad set; not in Debian's |
| HEVC | `de265` (LGPL) | Arch's and Debian's bad set; not in Fedora's |
| MPEG-4 Part 2, as in the demo's Matroska file | None but `libav` | |

Each was played but the last, which plays by `libav`. `faad` and `x265` bring GPL libraries.

- **By a graphics card** (`nvcodec`) the helper falls from 34 to 9% of a core for VP9 at 60 frames. It starts half a
  second later and didn't work in the confinement, so we leave it out.
- **In Rust alone:** AV1 by `re_rav1d` 0.1.3, BSD-2, without its assembly, takes 10 to 14 ms of a core for a frame.
  That is enough for 60 a second, but it has much unsafe code, and few files are AV1. For VP9 there is none that is
  ready.
- **A trap:** read the file by `filesrc` on `/proc/self/fd/0`. By `fdsrc`, two of three runs of an Ogg file ended at
  5.9 of 20 s and told no error.
- **A trap:** use `decodebin`. `decodebin3` hung on an M4A file whose decoder was missing; the first says which is.

## The clock

**Sound leads.** The sound server is asked ten times a second how much it has played, 0.2 to 0.6 ms each. The system's
clock runs between, and the newest frame that is due is shown. Over 6 s of play, frames came 1.3 ms after their time
on average and 40 ms at most. The null sink has no delay of its own; a real one tells it, and that is untried. A video
with no sound runs by the system's clock.

- **Pause** stops the sound's stream, and the clock with it. **Seek:** pause, a new number, drop what is held, ask the
  helper, wait for the first sound and frame, and go on: 12 to 146 ms in all. **Volume** is ours, a factor on the
  samples. **The end** is when the helper has said so and the sound held has been played.
- **No lock may be held while the sound server is asked,** if the callback that gives it samples needs that lock. The
  probe stopped for good by this, twice.
- **An accessibility tool is told** a button named Play or Pause; a slider for the place, whose value is said as "1
  minute 5 seconds of 3 minutes"; a slider for the volume; and the picture as a video with the file's name. The place
  isn't announced as it moves; the end and a failure are. The button, the sliders and what is told of them are built, as `native-components`' `PlayerBar`, which knows no
  sound (2026-12-26). The rest isn't.

## The states a person can meet

| State | Its facts |
|---|---|
| Not here yet | The file's name, kind and size; it is had whole before it plays |
| Coming | How much of it is here; it can be stopped |
| Ready, playing, paused, ended | The place, the length, the volume |
| Starting or seeking | 12 to 200 ms, so mostly nothing need show |
| The library is missing | Video on Linux: GStreamer, by the package's name; asked again at the next opening |
| A decoder is missing | GStreamer names it, such as "MPEG-4 AAC decoder"; the package for it, where we know it |
| The library is too old | The helper doesn't start, and the loader's words would say why; untried |
| The picture plays and its sound can't, or the other way | Which of the two is missing |
| No sound server, or it went away | On Linux; a video can go on by the system's clock |
| Damaged | It ends or fails; what was played stays |
| The helper failed or hung | That it failed; a second try starts a new one |
| Nothing here plays this kind | Save it, or open it in the system's own program |

## macOS and Windows, untried

| | macOS | Windows |
|---|---|---|
| Player | `AVPlayer`, by `objc2-av-foundation` 0.3.2 | `IMFMediaEngine` in its frame-server mode, by `windows` 0.101.0 |
| Its frames | `AVPlayerItemVideoOutput` gives a pixel buffer | `TransferVideoFrame` copies to a texture or a bitmap |
| Plays | MP4 and MOV with H.264, HEVC and AAC; no WebM, by Apple's forum | MP4 and MOV with H.264 and AAC; its list names no WebM or HEVC |
| Its clock | The player's own | The player's own |

Both crates are MIT or Apache-2.0 at our choice. Frames can be copied to memory and uploaded, so the same painter
draws them. The calls are unsafe code, in a crate of its own. The royalties stay with the system's maker, as we read
it. No library is missing, so no helper is needed for that; one would still keep a decoder's fault from the app, and
the first trial on each says whether that is worth a second process.

## What it can't do

Play before the whole file is here. Show captions within a file. Show HDR as it was meant. A picture that is turned by
its own note, as a phone's is, and one with older colors need those facts passed with the frame; the probe passed
neither.

## What this corrects in 0010

- Audio needs neither a helper nor `cpal` on Linux: the `pulseaudio` crate alone is enough, so ALSA leaves the table.
- Only video, and AAC, depend on a library that may be missing.
- "Several licenses" can't be read from the plugins. A list in our code holds them.
- "Too old" shows itself as a helper that doesn't start, like "missing"; the loader's words tell them apart.

## What we ask Jaime

| Question | Default |
|---|---|
| A14 again: may the helper use the FFmpeg a person's own system has, though it is GPL? We ship none of it, and it runs in a program of its own. Without it the demo's MP4 has sound only where `fdkaac` is, so not on Debian, and its Matroska file plays nowhere | **Yes** (Jaime, 2026-12-23) |
| May it use `fdkaac`, whose license isn't GPL and grants no patents? | Yes, as the system's own |
| A video whose sound can't be played: its picture with a note, or a download? | Its picture, with a note |
| When does a file come? | When a person presses Play, up to 1 GB; a larger one is saved |
| Video on macOS and Windows within M3? | No: a download there, and sound plays |

This is an engineering reading of the licenses, not legal advice.
