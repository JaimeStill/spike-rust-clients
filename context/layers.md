# Layers

The map the work plans against (Jaime, 2026-12-20). The platform is built as a crate factory: infrastructure is born
where it is first needed, inside the toolkit or an app, and graduates into a crate of its own once it is fully
conceived. Every crate stands in one layer, depends only on layers beneath it, and says what it owns, derives, and
keeps (C14). This is a first draft from the crates as they are; M5's review settles the boundaries, and M6 writes them
into the standard.

## The layers, from the ground up

| # | Layer | What belongs | No dependency on | Crates now |
|---|---|---|---|---|
| 1 | Foundations | Arithmetic and data with no input or output and no platform; compiles anywhere, WebAssembly included | anything above, any I/O | `native-tokens`, `native-markdown`, `native-router` |
| 2 | Platform services | The network, files and the catalog's folders, secrets, the clock | domain, state, UI | `native-sdk` |
| 3 | Domain | Mikoshi's own concepts and its service's language | state, UI | `mikoshi-domain`, `mikoshi-fixture` (a stand-in service, for tests) |
| 4 | State | What the app holds and decides: the facts, commands (N7), settings by name | any UI crate | `mikoshi-state` |
| 5 | Toolkit contract | Controls, focus, accessibility, what a backend must give | any backend, any app | `native-toolkit` |
| 6 | Backends | Drawing and input on a framework | components, apps | `native-egui`, `native-own` (frozen) |
| 7 | Components | Reusable pieces of screen, built on the contract alone, reading the theme's tokens | domain, state, backends, apps | `native-components` |
| 7½ | An app's screens | What a person sees of one app: its views composed of components, over its state, so each of the app's entrypoints (desktop, demonstration, phones) composes one screen | backends, apps | `mikoshi-screens`, over a `Feed` of its state |
| 8 | Apps | Composition only: which state, which screens, which backend | (nothing above) | `native-demo`; `mikoshi-app` to come |

## How a crate graduates

Born where it is first needed, so that real use shapes it. It graduates into the lowest layer its needs allow when:

- it has two real users (C12's rule);
- its interface hasn't changed for a few iterations;
- it has its own tests and, where others build on it, a contract they can run;
- its docs say what it owns, derives, and keeps;
- nothing it depends on points up.

A graduated crate is documented and versioned on its own, so the next app starts from it instead of copying it.
`native-tokens` is the first: it was born of the components' `Theme`, and graduated to layer 1 in M3's first slice.

## Incubating now, with where each would go

| What | Lives in | Would graduate to |
|---|---|---|
| The catalog of shipped, system, and personal resources | `native-tokens` (sets), with folders in `native-sdk` | layer 2, once fonts read it too |
| Lengths: the fluid range, space steps, type scale | `native-components`' theme | layer 1, in `native-tokens`, so the web gets them (tokens §6) |
| Telling accessibility tools, the covered tree | `native-toolkit` | stays in layer 5 until a second backend ships |
| Selection by touch: handles and the copy menu | `native-components`' grips | layer 7 already; its arithmetic (`move_end`, `ends`) to layer 1 when a second thing selects text |
| The settings store | `mikoshi-state` | layer 2 or 4, once a second app has settings |
| The settle rule (a control's time to settle) | not built | layer 5 |
| Icons: the web client's Octicons as vector paths, converted at build time, drawn in the text color, named by their control (Jaime, 2026-12-21) | not built | layer 1, `native-icons`, the twin of `@standards-lab/web-icons` |

## Seen in the dependencies (Cargo.toml, 2026-12-20)

Every edge points down. Two things to watch:

- `native-components` depends on `native-markdown` and `native-tokens` (layer 1) and `native-toolkit` (layer 5),
  as it should, and re-exports all of `native-tokens`, unlisted (N6).
- `native-demo` depends on nearly everything, as an app may. Neither app depends on the other: since M3's third
  concept the client's screen is `mikoshi-screens`' (layer 7½, an app's screens), which `mikoshi-app` composes over the state's `App`
  and the demonstration over its made-up answers (review L8).

Each layer's crates speak in Queries, Commands, Events, and Reactors (C15, [0006](decisions/0006-app-shape.md)); M5's
review lists the four that cross each boundary. A program without a window, such as a sensor feed ([horizons](horizons.md)),
would stand on layers 1 to 4 and the coordinator, with no layer above.

Each slice says in its pull request which layers it touches and what it incubates. The signal-flow map in each
milestone's report is drawn from this page.
