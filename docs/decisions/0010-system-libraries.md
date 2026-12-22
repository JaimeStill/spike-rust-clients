# 0010: Libraries a system may lack are optional

Settled with Jaime on 2026-12-22, who asked whether a feature that needs an external library on Linux could be optional,
with instructions to install it and something to show where it is missing.

## The rule

- **The app starts and works without them.** A library that isn't on every system the app supports is never linked into
  the app's own program, since a program whose linked library is missing doesn't start. It is loaded when the feature is
  first used, or a small helper program of ours links it and the app starts the helper.
- **One module owns each such library:** it alone asks whether the library is there and good enough, and answers *ready*,
  *missing*, *too old*, or *failed, and why*. A screen reads that answer and never looks for the library itself (C14).
- **It is asked again** each time the feature is opened, so installing the library is enough, with no restart.
- **What a person sees when it isn't ready:** the file's name and kind, what they can still do (save it, or open it in the
  system's own program), and one line on what would let the app show it. The package's name is given where we know the
  system's; elsewhere the library's. The app installs nothing itself.
- **A package of ours names it as wanted and not required:** `Recommends` for Debian's, a weak dependency for RPM's,
  `optdepends` for Arch's, and a line in the install instructions for the rest. M4 builds these.
- **Tests hold both sides:** each such feature is a state of the contract with its library and without.

## Where it applies

| Library | For | Without it |
|---|---|---|
| ALSA, LGPL | Playing audio on Linux | Save, or open in the system's player |
| GStreamer with its plugins, LGPL and others | Video, and AAC, on Linux: a proposal, not built | The same |

PDFs and pictures need none: they are drawn by crates in the app.

A helper program over loading in the app's own process is the likelier choice for GStreamer: a fault in a codec then ends
the helper and not the app, and a file from elsewhere is read apart from a person's work. The media checkpoint opens with
a probe of both, and of whether audio can do without ALSA altogether: `cpal` also has a way to PulseAudio, untried.
