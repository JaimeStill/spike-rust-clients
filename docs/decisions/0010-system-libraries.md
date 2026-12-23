# 0010: Libraries a system may lack are optional

## What Jaime decided

On 2026-12-22, for a feature that needs an external library on Linux: the library is an optional dependency, the app says
how to install it, and the interface has something to show where a compatible one is missing.

## How we propose to do it

The lead's, none of it built or tried yet. The media probe tries it, and what the screen shows is worked out with Jaime
before it is built ([0009](0009-tighten-then-screens.md)).

- **The app starts without the library.** A program whose linked library is missing doesn't start, so one that a system
  may lack is never linked into the app's own program. It is loaded when the feature is first used, or a small helper
  program of ours links it and the app starts the helper.
- **One module owns each such library** (C14): it alone asks whether the library is there and good enough, and answers
  *ready*, *missing*, *too old*, or *failed, and why*. A screen reads that answer.
- **It is asked again** each time the feature is opened, so that installing the library is enough.
- **Where it isn't ready, a person sees** the file's name and kind, a way to save it or open it in the system's own
  program, and what to install: the package's name where we know the system's, the library's elsewhere. The app installs
  nothing itself.
- **A package of ours names it as wanted and not required:** `Recommends` for Debian's, a weak dependency for RPM's,
  `optdepends` for Arch's, for M4 to build.
- **Tests hold both sides:** each such feature is a state of the contract with its library and without.

## Where it would apply

**Corrected by the media probe,** 2026-12-23 ([0012](0012-media.md)): sound on Linux needs no linked library and no
helper, so ALSA leaves this table; video and AAC alone depend on a library that may be missing.

| Library | For | Standing |
|---|---|---|
| ALSA, LGPL | Playing audio on Linux | Allowed; playing is untried |
| GStreamer, LGPL, with plugins under several licenses | Video, and AAC, on Linux | A proposal; its GPL plugins are [A14](../../context/questions.md) |

PDFs need none that we know of, and pictures none: crates in the app draw them ([0011](0011-pictures.md)).

**`cpal` as it is breaks the first rule.** On Linux its 0.18.2 always depends on `alsa`, whose `alsa-sys` 0.4.0 links the
system's `libasound` when the app is built, even where `cpal` plays through PulseAudio. So audio needs a helper that
holds `cpal`, or a way to the sound server without it, such as the `pulseaudio` crate alone. A helper is the likelier
choice for GStreamer in any case: a fault in a codec then ends the helper and not the app, and a file from elsewhere is
read apart from a person's work.

**The media probe** tries both before checkpoint 4 begins, and not at the end, since it decides the most.
