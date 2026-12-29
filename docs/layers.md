# Layers

Every crate stands in one layer and depends only on layers beneath it. The check refuses a crossing
(`scripts/check/deps.sh`): each workspace's `deny.toml` names, for each of our crates that anything depends on, every
crate allowed to depend on it, from this table, and for egui, eframe, hyper, tokio and AccessKit the layers they may
sit beneath; a dev-dependency that crosses is marked as a test edge, with the step of
[0008](decisions/0008-foundation-corrections.md) that removes it, and may not cross as a normal one. Beside the bans,
`native-interface` may depend on nothing; `native-surface` on it, on accesskit with its consumer (for what a test hears), and
on `url` with `icu_properties`, by which it reads a web address, alone. `native-interaction` may depend on those two
alone, `native-view` on it and them, and `native-frame` on the view, the interaction and the surface, not on
`native-interface`; `native-contract` on these five. Only the view, the frame and the contract may depend on the
interaction. A crate that re-exports a banned one is banned beneath the same layers ([issue
42](https://github.com/JaimeStill/spike-rust-clients/issues/42)), and no platform crate reaches `mikoshi/`, by a
dependency or a file. `mikoshi-app` and `mikoshi-preview` are held by a metadata check that nothing depends on them,
since cargo-deny refuses a banned crate with no parent. Each crate's documentation says what it owns, derives, and keeps
(C14). The layers are a draft from the crates as they
are (Jaime, 2026-12-20); M5's review settles the boundaries, and M7 writes them into the standard.

## The layers, from the ground up

| # | Layer | What belongs | No dependency on | Crates |
|---|---|---|---|---|
| 1 | Foundations | Arithmetic and data with no input or output and no platform; compiles anywhere, WebAssembly included | anything above, any I/O | `native-tokens`, `native-markdown`, `native-interface`, the document of a window: a page of controls as plain data, their order, what a key means, and WAI-ARIA's roles, states, and properties; `native-core`, a client's requests and answers as plain data (the sans-I/O half of the client); `native-picture`, a picture's bytes as pixels |
| 2 | Platform services | The network, files and the catalog's folders, secrets, the clock | domain, state, UI | `native-http`, which sends `native-core`'s requests over hyper, Tokio and rustls, and keeps the client's files; `native-catalog`, the fonts a token set names, resolved from the shipped faces, the system's and the person's; `native-open`, which hands a file to the person's own program for it ([0017](decisions/0017-open-a-copy.md)) and asks the desktop's portal, for the file dialog of `native-egui` too: the only crate that may name `opener` and `zip`; `native-pdf`, a PDF's pages as pixels, each drawn in a process of its own ([0016](decisions/0016-pdf.md)), the only crate that may name `hayro`; `native-sound`, a sound file decoded and played, and how loud it is all along, with `native/patched`'s ropus ([0012](decisions/0012-media.md)), the only crate that may name `symphonia`, `pulseaudio` or `cpal`; `native-video`, a video's pictures in time with its sound, on Linux ([0012](decisions/0012-media.md)), and `native-video-helper`, the confined program apart that decodes them, the only crate that may name `gstreamer`; `native-lifecycle`, how a program starts its parts in layers, stops them in reverse, runs as one copy and takes orders from its Reactors, and how a child is held to its work, on the standard library, what the system has (libc, rustix) and `seccompiler` alone; `native-fixture`, a scripted test service, and TLS before it |
| 3 | Domain | Mikoshi's own concepts and its service's language | state, UI | `mikoshi-domain`, what a file is shown as included; `mikoshi-fixture`, a stand-in Mikoshi for tests |
| 4 | State | What the app holds and decides: the facts, the commands (N7), settings by name | any UI crate | `mikoshi-state` |
| 5 | A window's contract | What a backend must provide, files from outside included; on it focus, lists, and what a tool is told | any backend, any app | `native-surface`, the lowest: what a backend provides, and the accessibility tree's update that it is handed. It knows no page: its sources may name `aria` and `Press` of `native-interface` alone, which `scripts/check/surface_names.py` holds by reading them; a value used without being named isn't seen. On it, by [0015](decisions/0015-interface-crates.md): `native-interaction`, the rules of where a person is and what an event means, and the last frame as it was shown; it draws nothing, and names no `Backend` (`scripts/check/rules_names.py`). `native-view`, what a component shows itself with: `Ui`, lists of any length, open lists, hints, and the budget; it lets through `Page`, so nothing above it reaches the interaction. `native-frame`, the order within one window's frame, which a backend calls, and `App`; components and state don't depend on it. `native-contract`, the rules that every page and backend must pass, for tests and for `native-headless`. `native-design`, on the surface too: the theme's roles, the glyphs, and where parts go, which alone names `taffy` ([0014](decisions/0014-layout.md)) |
| 6 | Backends | Drawing and input on a UI framework | components, apps | `native-egui`, with `native/patched`'s smithay-clipboard, `zbus` for the desktop's portal and `rfd` for Windows' and macOS's dialog, each behind its provider in `files/providers/` ([0013](decisions/0013-files-in.md)); `native-headless`, frozen |
| 7 | Components | Reusable pieces of screen, built on layer 5 alone, reading the theme's tokens | domain, state, backends, apps | `native-components` |
| 8 | An app's screens | One app's views, composed of components over its state, so each of the app's entrypoints (desktop, preview, phones) composes the same screen | backends, apps | `mikoshi-screens`, over a `Feed` of its state |
| 9 | Apps | Composition only: which state, which screens, which backend | (nothing above) | `mikoshi-app`, `mikoshi-preview` |

`native/` holds layers 1, 2, and 5 to 7; `mikoshi/` holds the rest, so no platform crate can name an app crate
([0008](decisions/0008-foundation-corrections.md), decision 1).

Each layer's crates speak in Queries, Commands, Events, and Reactors (C15). A program without a window, such as a
sensor feed ([horizons](../context/horizons.md)), would stand on layers 1 to 4 and the coordinator alone.

## How a crate graduates

This is the crate factory: a pattern is born where it is first needed, in a crate beside it or in an app, so that real use
shapes it, and sinks to the lowest layer at which it is generic, as
[the architecture](https://github.com/standards-lab/architecture/blob/main/architecture.md#the-rules)
says of every proven pattern. It graduates when:

- it has two real users (C12);
- its interface hasn't changed for a few iterations;
- it has its own tests and, where others build on it, a contract they can run;
- its documentation says what it owns, derives, and keeps;
- nothing it depends on points up.

A graduated crate is documented and versioned on its own, so the next app starts from it instead of copying it.
`native-tokens` was the first, from the components' `Theme`, to layer 1. `native-catalog` followed at step 3 of [0008](decisions/0008-foundation-corrections.md): the
sets' catalog and the theme state, from `native-tokens` and `native-components`, joined the fonts in layer 2, which
icons are to share. `native-core` left `native-sdk` at step 5, which became `native-http`: what a request and its answer are, with no
transport, so that a WebAssembly client or another transport can stand on it; the check builds it for
`wasm32-unknown-unknown`, and its `clippy.toml` holds the same denylist as `native-tokens`'. `native-tokens` keeps no
input or output: its `clippy.toml` denies `std::fs`, `std::net`,
`std::process::Command` and `std::env::var` (a denylist, not a structural bar, since WebAssembly's `std::fs` compiles
as a stub, so its WebAssembly check alone wouldn't catch a file read). `native-lifecycle` left `mikoshi-app` on 2026-12-24 with
one user, by Jaime's decision of that day and not by the rule of two users above: the coordinator, the claim on being
the one copy, and the inbox that Reactors send orders to. The Reactors themselves and the root stay in the app.

## Incubating now, with where each would go

| What | Lives in | Would graduate to |
|---|---|---|
| Lengths: the fluid range, space steps, type scale | `native-design`'s theme | layer 1, in `native-tokens`, so the web gets them ([tokens](tokens.md) §6) |
| Accessibility tree updates, and which parts are inert under a modal | `native-surface`'s `adapter` and `native-interaction`'s telling, their vocabulary in `native-interface` | stays in layer 5; the adapter becomes a crate of its own once a backend without AccessKit ships |
| Selection by touch: handles and the copy menu | `native-components`' grips | stays in layer 7; its arithmetic (`move_end`, `ends`) to layer 1 when a second thing selects text |
| Picking files in the system's dialog, by `zbus` and `rfd` | `native-egui`'s `files/providers/` | layer 2, when a second program needs it; of the window it needs only a name. The ask of the portal went to `native-open` on 2026-12-26, for "Open a copy" |
| The settings store | `mikoshi-state` | layer 2 or 4, once a second app has settings |
| A control's settle time | not built | layer 5 |
| What a file is shown as, and JSON laid out to be read | `mikoshi-domain`'s `content::kind` and `content::json` (from `native-core`, 2026-12-23: no transport asks for them) | layer 1, once a second app shows files |
| Icons: the web client's Octicons as vector paths, converted by `native/native-design/tools/glyphs.py`, drawn in the text color, named by their control (Jaime, 2026-12-21) | `native-design`, `glyph` | layer 1, `native-icons`, the twin of `@standards-lab/web-icons` |

Each slice says in its pull request which layers it touches and what it incubates. Each milestone's report draws its
signal-flow map from this page.
