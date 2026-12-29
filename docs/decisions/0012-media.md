# 0012: How sound and video are played

**Sound is built** (2026-12-26), in `native-sound`, and a recording plays from its item's card, where a person asks for it. **Video on
Linux** is built too, in `native-video` and the program beside the app, `native-video-helper`, and no screen uses it yet. Video on macOS
and Windows is a plan. All began with the media probe of 2026-12-23, and Jaime answered the questions at the end.

**Nobody has heard the sound on macOS or Windows.** It is built for both and checked there without ears:
[below](#on-macos-and-windows-unheard) is what is known, and the five minutes that a person is still to spend.

What is measured is from the development laptop, in release. The probe's samples were made by `ffmpeg`, 20 s each; the
video is 1080p, a test picture with noise. No sound left the machine: it was played to a null sink, in a sandbox without a
sound device.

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
| Opus | `ropus` 0.14.0, a port of `libopus` to Rust, [patched](../../native/patched/ropus/PATCHED.md) | BSD-3 |
| To the sound server, on Linux | The messages of `pulseaudio` 0.3.2, by a loop of our own | MIT |
| To the system, on macOS and Windows | `cpal` 0.18.2 | Apache-2.0 |

**It links nothing on Linux.** PipeWire and PulseAudio both speak this protocol; only PipeWire's was tried. A system with ALSA
alone has no sound from us, and is told so. `scripts/check/deps.sh` holds that no ALSA is linked.

**What plays doesn't know where its samples come from,** a decoder of ours or, later, the video's helper: each piece says its place
and the number of the seek that it answers. The rules are a core that reads no clock and touches no device, and a thread for
each sound does what it says. The page of `native-sound` has its limits, and how a video joins.

### A stranger's file, in the app's own process

A PDF is drawn in a process of its own ([0016](0016-pdf.md)), since its decoder has no limit. A sound isn't, since each of these
is held:

- **No unsafe code of a decoder's reads a file.** The parts of `symphonia` that we use have none. `ropus` indexed without a check
  in some 220 places, by three macros and 28 lines. They were made ordinary indexing, and the crate forbids unsafe code now: the
  same samples bit for bit, at 248 times real time against 264. `wide`, which it adds numbers with, has unsafe code of its own.
- **A panic is a damaged file.** `symphonia` panics on some damaged files, by sums that overflow, in release too. It is caught on
  the sound's own thread, the decoder is dropped, no lock is left closed, and a person is told of a fault in the screen's own words.
  This needs unwinding, so the crate refuses to be built without.
- **Memory is asked for by what the file has, and not by what it says.** One piece of work reads 64 MiB at the most: that is
  our limit, and `symphonia` has none, so what it makes of those bytes is looked at anew with each version of it. Of six MP4 files made
  to hold much, of 7 to 57 MB, tables of 55 MB held 74 MB while it opened, and 7 MB of titles held 53 MB. So a small file
  can't hold much, but one that fills the 64 MiB with titles would hold some 480 MB, by that ratio, until it is open. Two places
  took a file's word: a Vorbis code book, told in some 40 bytes and made into up to 16 MB, up to 256 times over, is now counted before
  one is made; and what MP4 says of a packet's length isn't handed on.
- **What a file makes it keep has an end.** `symphonia` keeps the head of each fragment of an MP4 for as long as the file is open, and
  one seek walks past them all: a file of 224 MB with nothing else took 2 GB, so one of 1 GB would take 9. What
  their heads say of tracks may take 64 MB in all now, and that file stops at 280 MB. Each is counted by its place, once, so no number of
  seeks adds to them. A head's name may stand in a sound by chance, with any size before it: it says nothing of tracks, and costs 96 bytes. An hour of sound has 1 MB of them. By reading, Matroska, Ogg, MP3, FLAC and WAV keep nothing as they go.
- **Nothing nests without an end.** A stack that is full ends the app, and nothing catches it. `symphonia` follows MP4's boxes 32
  deep and Matroska's 16, but the chapters in an ID3 tag as deep as they go, and there a small file could end the app. That reader is behind its
  feature `id3v2`, which is off here, and `scripts/check/deps.sh` holds that it stays so: we use no tags, and one before the sound is left out by its length.
- **Time:** nothing can stop a thread, and of 13,500 changed files in the probe the slowest took 92 ms. The file is read on a thread
  of its own, and one piece of work that takes over 20 seconds is told as a file that took too long. One that found a loop without an
  end costs a core until the app ends; the fourth such file isn't begun.

A child process, as the PDF has, would hold time too. It would cost a way for samples between two programs, on three systems.

### What is measured

- **The samples arrive.** A recorder at the null sink heard each sample as it is in the file, on either side of a pause, after two
  seeks and at half the volume. Where a sound was paused, it had stopped within 9 ms of the place that was told, six
  times in three runs
  (`pipewire::a_recorder_hears_each_sample_from_the_place_that_the_player_tells`).
- **A seek's first sample is the one that was asked for:** in MP3, FLAC, WAV, Vorbis, Opus and MP4 to the frame, and in Matroska and
  WebM within 2 ms, since they tell time in thousandths.
- **Speed, by the probe:** FLAC 916 times real time, MP3 1,519, Vorbis 1,199, WAV 6,130.
- **A device's own rate** is met by a converter of our own, a windowed sinc of some 200 lines. All that is beside a tone lies 113 dB
  below it or lower; joining the samples by straight lines, 22 dB at 10,000 Hz, which is heard. `symphonia` has no converter,
  `cpal` leaves it to Windows and macOS has none that it uses, and `rubato` brings five more crates.

### What isn't played

- **AAC:** `symphonia`'s feature `aac` is off. A royalty is asked of who ships a decoder. It is named, as ALAC is. On Linux the client has the
  helper of videos play it, by the person's own GStreamer.
- **FLAC of 32 bits,** named too: the difference of its two channels takes 33, on which the decoder panics.
- **Matroska, WebM and MP4 that are cut short:** their readers refuse them at the opening. With noise in the middle, Matroska and WebM leave
  out a block or two, or play as far as that and then say that they are damaged. The others play as far as they go, and leave out what is damaged.
- A file above 1 GB, more than eight channels, and rates outside 1,000 to 384,000 a second. Three to eight channels are played as two.

### Traps

- PipeWire refuses a client that sends an empty cookie, which `pulseaudio`'s own does where there is no cookie file. 256 zero
  bytes work.
- PipeWire answers no stream until its session's manager is up, for a moment after it starts: who presses Play just then may be
  told that the server doesn't answer, and Play again works.
- `cpal` depends on ALSA on Linux, whatever its features. It is built for macOS and Windows alone.
- `pulseaudio` brings `futures-executor`, a second executor, for a client that we don't use. `deny.toml` allows it there alone.

### On macOS and Windows, unheard

It plays on the device that the system plays on, at that device's own rate, since `cpal` on macOS would change the rate for every other
program. If the device goes, the sound stops at its place, and Play goes on with the one that the system has then.

**What a machine holds:** it builds; the converter, and what lies between our thread and the device's, by tests on every system; and on
CI's machines `device::a_silent_second_plays_to_its_end_or_nothing_is_there_to_play_it`, which plays a second of silence where there is a
device and else asks to be told that there is none. **What it can't:** that anything is heard, that it is the right thing, and that the
place is where the ear is.

**Five minutes for a person,** on each, with an MP3 of speech or music, once the screen is there:

1. Press Play. It sounds within a moment, at the right pitch, with no crackle for half a minute, also while a window is dragged.
2. Look at the place while a word is said, pause on it, and play on. Nothing is said twice or left out.
3. Go to three places, one of them back. The sound is that place's, with nothing of the old one after.
4. Move the volume while it plays. No click is heard, and at nothing it is silent.
5. Pull the headphones out, or choose another device. It goes on there, or stops with a word, and Play goes on.
6. Let it end. The last word is whole. Play begins again from the start.
7. Close the item while it plays. It is silent at once, and the program is gone from the system's list of what plays.

## Video on Linux

**Built as** two crates and one program. `native-video` is what a screen holds: it starts the helper, keeps its pictures and sound
until they are due, and says what there is to show. `native-video-helper` decodes, and is the only thing that is built with GStreamer. It
is a package of its own, so whoever builds the app alone needs nothing of GStreamer's: the app builds, starts and plays sound, and says
that video isn't there. `mise run build` makes both side by side where the development files are; `--video` fails where they aren't,
for packaging. `deny.toml` refuses GStreamer's crates to all but the helper.

**The app finds the helper beside itself,** by its own path, and never by the search for programs. The first message is the version of
what they speak, and another version is refused. That guards against a mix of two builds and not against somebody who can write there.

What follows is the probe's, except where it says that it was built otherwise.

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
helper says *hello* with its version, *ready*, *picture*, *sound*, the end of each, and *failed*; the app says *seek* and *more*. Shared memory was tried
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

By software 588 of 600 frames were still shown.

**Built as** a second kind of `Picture` in `native-surface`: a `Film`, whose pixels are the helper's message itself, with how its colors are
read and how it is turned. A screen hands it to `Backend::picture`, the one way a picture is painted, and the place that it gives says the
shape of a pixel. `native-surface` doesn't name `native-video`: a screen puts one's words into the other's.

- **`native-egui` has the card paint it,** from three textures that the next picture of the same size takes again, and by numbers that the
  processor worked out: the shader holds no standard. A picture that isn't painted for a frame lets go of its textures.
- **Where there is no card of wgpu's,** or the picture or its place is larger than the card takes, `Film::level` makes red, green and blue of it, once for
  each picture and no larger than its place. In a window of 1280 by 720, in release, 1080p60 costs 43% of a core so, and 8% by the card; both
  showed all of 3,600 pictures.
- **A later picture is read into the memory of an earlier one** that nobody holds, seven of them at the most (`link.rs`). It matters where the app has
  glibc give large memory back at once, as a PDF's pages want it: 15% of a core without this, and 9% with it, as without that setting.
- **`native-headless` paints no pixels** of any picture: it writes down that one was painted, and where.
- Whether the card's colors are right is tested on a real card, against `Film::level`, and that against the standards' numbers. On CI that is
  Mesa's card in software (`scripts/ci/linux.sh`). On macOS and Windows nobody has seen it paint.

**It is confined by the kernel** before it loads GStreamer: Landlock (`landlock` 0.4.8, MIT or Apache-2.0) and a
filter of system calls (`seccompiler` 0.5.0, Apache-2.0 or BSD-3). It reads `/usr` and the one file. From within it,
reading `/home`, `/etc/passwd` and `/tmp`, TCP, UDP, starting a program and writing a file were each refused; without
the confinement each went through, but for TCP, where nothing listened. Where the kernel can't confine it, it doesn't
play. Built, both sides of each are a test, TCP's too, and so is a kernel without Landlock.

**The system calls that it may make,** and why. What every child of ours takes is one list, `native_lifecycle::child::Calls::least`, which the process that reads
a PDF has alone ([0016](0016-pdf.md)); the helper adds the rest (`confine.rs`). Those in *italics* weren't seen on the development laptop, by `strace` over nine files and a
seek in each; they are there for another version of the C library, of GLib or of the kernel. What isn't here is answered "not allowed",
and doesn't end it. Each is looked at by what else its arguments could do, and not only by what we use it for: the filter sees numbers, and never
what an address points to.

| For | Calls | Why, and what it leaves open |
|---|---|---|
| Memory | `brk`, `madvise`, `mmap`, `mprotect`, *`mremap`*, `munmap` | `mmap` of a file, or of its own: memory that is shared and of no file isn't counted by the limit. A decoder makes machine code for the processor it finds (Orc, in GStreamer's converters), and a library's own code is mapped: so memory may be made executable |
| Files | `close`, *`faccessat`*, *`faccessat2`*, `fstat`, `lseek`, `newfstatat`, `openat`, *`pread64`*, `read`, *`readlinkat`*, `statx` | The one file, the libraries, the loader's list. Which files are opened is Landlock's to say, not this list's. Neither hides that a file is there, its size and its times, nor where a link points, from who knows its name |
| Descriptors | *`fcntl`* | By five commands: whether one is closed when a program starts, a second number for it, and its flags, without the one that asks for a signal (`O_ASYNC`). The others could have a signal sent to any process of the person's |
| The socket | `recvfrom`, `sendto`, `write`, *`writev`* | What is said and asked. `sendto` only without an address: by one it could write to the system's log and to the session's manager |
| Threads | `clone`, `exit`, *`exit_group`*, `futex`, `gettid`, `rseq`, `sched_getaffinity`, *`sched_yield`*, `set_robust_list` | Decoders run on several. `clone` is let through for a thread and never for a process. The filter can't look into what `clone3` points to, so that is answered as by a kernel without it, and the C library takes `clone` |
| Waking | *`eventfd2`*, *`pipe2`*, `ppoll`, `socketpair` | GStreamer's bus wakes who waits by a pair of sockets, GLib by an `eventfd` or a pipe. The pair is of streams, which reach nobody else; one of packets could |
| Time | *`clock_getres`*, *`clock_gettime`*, *`clock_nanosleep`*, *`nanosleep`*, *`restart_syscall`* | Mostly read without a call; where the machine has no such way, by these |
| Signals | `rt_sigaction`, `rt_sigprocmask`, *`rt_sigreturn`*, `sigaltstack` | Its own handlers. It can send one to nobody else: `kill` isn't there, and `tgkill` is for its own number alone |
| The machine | `getpid`, `getrandom`, `prctl`, *`sysinfo`*, `uname` | `prctl` names a thread, and nothing else of it is let through |
| The same on an older x86 | *`open`*, *`poll`*, `readlink`, *`stat`* | Files as above, and waiting |
| With its own number alone | *`tgkill`*, *`prlimit64`* | `abort`, and a library that asks for the size of its stack. A limit can be lowered and never raised |

`execve`, `socket`, `connect`, `ptrace`, `kill`, `ioctl`, `unlink`, `rename`, `mount`, `setsid`, `io_uring_setup`, `bpf`, `userfaultfd`,
`process_vm_readv` and all others are refused.

**What a helper that was taken over can still do,** on any kernel from 5.13, where Landlock begins: read its file and what is under `/usr`, learn of any file
whose name it knows that it is there, how large it is and, of a link, where it points (`readlinkat`), and show or play what it likes in the video's place, or nothing. It can take the processor, start threads
without a number, and hold more than its 1 GB, by filling memory and then giving up the right to write to it: that limit is for a decoder that asks for too much. It
ends with its video, and is the first that the kernel ends where memory runs short, before a person's programs (`oom_score_adj`). It can't write a file, start a program, reach a network, a socket that has a name or another process, by a signal neither: the list
holds these by itself, where Landlock learned some of them later (6.7 and 6.12). What was left open to it, it closes
before all else (`native_lifecycle::child::begin`), and the file is to be given to it read-only, since Landlock doesn't hold what is open already.

 On the way it was seen to try, and to be refused by Landlock: `/proc/self/cmdline`,
`/proc/stat`, two files of the processor's under `/sys`, a library's settings under `/etc`, and a file under `/tmp` for Orc's machine code, which
then goes to memory.

**What the app does:**

| The helper | The app sees | Tried |
|---|---|---|
| Can't start, for GStreamer is missing | It exits with 127 before *ready* | Yes: at once |
| Finds damage | *Failed*, and it leaves at once, without taking GStreamer's pipeline down: its threads may be at work, and then two of them waited for each other for ever, in 28 of 879 starts with one damaged file on a busy machine | 800 starts with that file |
| Dies | The socket closes | Yes |
| Hangs, starting or playing | Nothing for 10 s though credit is out, or no sound for as long though whoever plays it waits and it has credit: it is killed. The probe took 3 s, which a slow disk may need to load it | Yes: gone in 1 to 3 ms |
| Floods | More than its credit | By a bound on bytes: ended 16 ms after its start |
| Takes too much memory | A limit of the helper's own, 1 GB; H.264 by FFmpeg fails at 512 MB | A picture of 16,000 by 9,000 pixels failed cleanly at 512 MB; at 1 GB it sent nothing for 3 s and was killed |

**Which plugins, and their licenses.** The helper turns GStreamer's own search off and loads plugin files by a list in
our code (`plugins.rs`). What isn't on the list is never in the process, and no cache is written. Where nothing decodes a file, the
person is told the kind, and every package that such a file takes there at once, on Arch, Debian and Fedora and what is made from them.
None is named where that wouldn't do.

| System | Looked up for it, on 2026-12-26 | Assumed |
|---|---|---|
| Arch, 1.28.9 | Which package has each plugin that the helper loads, and what each decodes: by `pacman` and `gst-inspect-1.0` on such a system | |
| Debian 13, 1.26.2 | Which package has each plugin: the file lists on packages.debian.org. What each decodes: `Gstreamer-Decoders` in the archive's `Packages` | |
| Ubuntu 24.04, 1.24.1 | That `gstreamer1.0-libav` decodes H.264 and H.265: the archive's `Packages` | The rest is as Debian's |
| Fedora 45, 1.28.10, and rawhide | Which package has each plugin, and what each decodes: mdapi.fedoraproject.org. Its FFmpeg has no H.264 and no H.265, so H.264 is `gstreamer1-plugin-openh264`; nothing was found for H.265 | That OpenH264 needs the parser of `gstreamer1-plugins-bad-free` for an MP4: by what it takes, and not tried |
| Red Hat and its like, 9 and 10 | That `gstreamer1-plugin-libav` in EPEL has no H.264, and that EPEL has no `gstreamer1-plugin-openh264`: the same | That their base and good sets are called as Fedora's |
| What names one of these in `ID_LIKE` | | That its packages are called the same |

Nothing was installed or played by these names but on Arch.

**A second executor, `futures-executor`,** comes with `glib` 0.22, whose defaults `gstreamer` 0.25 takes. Nothing of ours runs on it, and
`native/deny.toml` allows it there alone.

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
on average and 40 ms at most. The null sink has no delay of its own; a real one tells it, and that is untried. Sound is
built so: a place that isn't told goes on for half a second at the most, and then stands. A video
with no sound runs by the system's clock.

- **Pause** stops the sound's stream, and the clock with it. **Seek:** pause, a new number, drop what is held, ask the
  helper, wait for the first sound and frame, and go on: 12 to 146 ms in all. **Volume** is ours, a factor on the
  samples. **The end** is when the helper has said so and the sound held has been played.
- **No lock may be held while the sound server is asked,** if the callback that gives it samples needs that lock. The
  probe stopped for good by this, twice. `native-sound` has no such callback on Linux: it writes, and a thread of the stream's
  reads the answers.
- **An accessibility tool is told** a button named Play or Pause; a slider for the place, whose value is said as "1
  minute 5 seconds of 3 minutes"; a slider for the volume; and the picture as a video with the file's name. The place
  isn't announced as it moves; the end and a failure are. The button, the sliders and what is told of them are built, as `native-components`' `PlayerBar`, which knows no
  sound (2026-12-26). The picture is told as an image with the file's name, since `native-interface` has no role for a video.

## The states a person can meet

| State | Its facts |
|---|---|
| Not here yet | The file's name, kind and size; it is had whole before it plays |
| Coming | How much of it is here; it can be stopped |
| Ready, playing, paused, ended | The place, the length, the volume |
| Starting or seeking | 12 to 200 ms, so mostly nothing need show |
| The library is missing | Video on Linux: GStreamer, by the package's name. Known before the file is fetched, by `Helper::asks`; asked again as a person tries again |
| A decoder is missing | By one name whenever it is told, such as "MPEG-4 AAC decoder"; the package for it, where we know it. Of the kinds that are usual, known before the file is fetched, by its media type alone: that is said beside Play, which stays, since this file may hold another |
| The plugins aren't where the helper looks | Three folders (`plugins::folder`): that they weren't found, and no package, since the system may well have them |
| The library is too old | The helper doesn't start, and the loader's words would say why; untried |
| The picture plays and its sound can't, or the other way | Which of the two is missing |
| No sound server, or it went away | On Linux; a video can go on by the system's clock |
| Damaged | It ends or fails; what was played stays |
| The helper failed or hung | That it failed; a second try starts a new one |
| Nothing here plays this kind | Such as AVI: no package would help, so none is named (`Trouble::NotPlayed`). Save it, or open it in the system's own program |
| Whether video plays here isn't known | The helper was slow or fell over as it was asked (`Answer::Unsaid`): Play stays |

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
the first trial on each says whether that is worth a second process. Until then `native-video` has the same types there, and answers
that video isn't here.

## What it can't do

Play before the whole file is here. Show captions within a file. Show HDR as it was meant: the frame says that it is such, so that the
screen can.

**With each frame** come its turn, as a phone's film has, the shape of its pixels, and its colors. A film that doesn't name its colors has
those of its size, BT.601 below 720 rows and BT.709 from there, as players do.

## What this corrects in 0010

- Audio needs neither a helper nor `cpal` on Linux: the `pulseaudio` crate alone is enough, so ALSA leaves the table.
- Only video, and AAC, depend on a library that may be missing.
- "Several licenses" can't be read from the plugins. A list in our code holds them.
- "Too old" shows itself as a helper that doesn't start, like "missing"; the loader's words tell them apart.

## What Jaime answered, 2026-12-23

| Question | Answer |
|---|---|
| A14: may the helper use the FFmpeg a person's own system has, though it is GPL? We ship none of it, and it runs in a program of its own. Without it the demo's MP4 has sound only where `fdkaac` is, so not on Debian, and its Matroska file plays nowhere | Yes |
| A16: may it use `fdkaac`, whose license isn't GPL and grants no patents? | Yes, as the system's own |
| A17: a video whose sound can't be played: its picture with a note, or a download? | Its picture, with a note |
| A18: when does a file come? | When a person presses Play, up to 1 GB; a larger one is saved |
| A19: video on macOS and Windows within M3? | No: a download there, and sound plays |

This is an engineering reading of the licenses, not legal advice.
