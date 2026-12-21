# 0008: The foundation corrected before more is built on it

Settled on 2026-12-21 by Jaime ("accept all"), on the lead's design document from a review of the whole foundation at
`fb71840`. Two architect reviewers read the code against every page of `~/architecture/architecture/principles`, one on
layers 1 to 7, one on the app crates and the repository, neither shown the other's work. Both returned "change": every
non-test dependency points down, but about a dozen things would be copied into each screen still to come.

## The seven decisions

1. **Two workspaces,** `native/` for the platform and `mikoshi/` for this app, so that the platform cannot name an app
   crate, test edges included. Inside `native/`, finer crates by layer.
2. **The app's state is one store of closed parts,** the Elm Architecture the code half follows: settings, contexts,
   items, chat, uploads, search and rules each own private data and their own commands, requests and events; a small
   shell owns focus, dialogs, the staleness counter and notices. Settings first. When the coordinator graduates, the
   runner (`App`, the services, the disk, jobs, streams) leaves the state crate, so the state compiles without the
   network.
3. **"Event" keeps the architecture's meaning.** What a part hands to the frame loop each frame is its outbox, one shape
   in every crate: `fn events(&mut self) -> Vec<Event>`. A server's push is a reactor that acts only by sending
   commands; N7 is reworded to match C15.
4. **The composition root wires typed parts,** checked by the compiler: a struct whose fields are the nodes, built in
   dependency order and shut down in reverse. Tried first on one phone sample, before the coordinator graduates.
5. **One accessibility vocabulary,** WAI-ARIA's names and properties counted from one, owned by the toolkit; AccessKit
   is named in one module. Reverses N6. Keys, roles and controls move to a layer-1 crate, so the state can declare a page
   as plain data.
6. **Agent work as the agent-separation page writes it:** a person's tasks in `mise-tasks/`, the agent's in
   `.agent/mise-tasks/` under `MISE_ENV=agent`, tool output in `.state/`, settled design in `docs/`, only what is in
   flight in `context/`. Stale and restated records collapse to links in the same change.
7. **Established names over coined ones** (idempotent, inert, debounce, generation, effects and subscriptions, single
   instance, fault injection, acceptance testing, checkbox, textbox, focus-visible, stroke). Each crate is renamed as its
   correction touches it; the records all at once with decision 6. "Crate factory" and "layers of intelligence" stay.

## The order

Each step is one iteration, reviewed and acceptance-tested as before. No new screen is built until step 4 is done.

1. **Now:** what protects a person's work. A one-shot write stays unacknowledged until the state has applied its answer,
   so no call order can send it twice; the settings file owns its format number, so no command can write it.
2. **Layout:** decisions 1, 6 and 7; a template every new crate is born from; build rules (cargo-deny `bans` with
   `wrappers`) that refuse a crossing; STANDARDS.md citing every principle it follows.
3. **Drawing:** font family, weight and vector paths through the drawing contract; fonts read from the token catalog; the
   catalog and theme state one platform part that fonts and icons share. Unblocks mono type and `native-icons`.
   Done: `native-catalog`, layer 2, holds the sets, `Themes` (which answers a resolved set and hands out Events) and
   the fonts. `native-tokens` is kept free of input and output by a clippy denylist in its `clippy.toml`, not by its
   structure: WebAssembly's `std::fs` compiles as a stub, so its WebAssembly check doesn't prove it.
4. **State:** decisions 2 and 3, settings first; parity tests onto the real screens; the demo's own window retired.
5. **Platform:** decisions 4 and 5; the network crate split into core and HTTP, with idempotency keys and expected
   versions on every write; the backend's public types no longer naming egui.

Then settings at parity and the web client's chrome, on the corrected ground.

**Focus, added 2026-12-21 under C14's one-owner rule (Jaime):** the toolkit owns keyboard focus, as the DOM does on the
web and in Elm (`Browser.Dom.focus`). The state asks for focus by an outbox effect, `FocusRequested` (to replace today's `FocusMoved`), which the toolkit
applies this frame or ignores; the page declares each modal's first control, a control's fallback when it goes or is
covered, and the command a control sends on receiving focus (a tree's row selects as focus lands); each press carries
the focused id. The state then keeps no focus of its own. Its own iteration, between step 4's two halves, with
acceptance tests for Tab order, a dialog's first control and return, a control that goes or is covered, and a screen
reader moving focus. Other operations known to lack one owner, each mended by the slice that touches it: what a
dialog makes inert (the page's cover, `Toolkit.covered`, a flag in `Toolkit.controls`, `Ui::is_covered`); telling the
accessibility tree (five functions named `tell`, two types `Told`); a list joined to its page by a string in three
places. Until then the state holds its ask until the screen acknowledges it (`FocusTaken`), and the screen
and the demo buffer what they were handed: the interim. For that iteration, from step 4a's review: an ask raised
inside `Screen::focus_is` waits a frame; a reader of the outbox that never sends `FocusTaken` has every `FocusIs`
ignored, and `App::finish` and `wait_until` don't say so; the demo's acknowledgement is untested; the screen's
`is_wide` caches a fact the state holds; the test helper `told()` acknowledges a focus move silently.

## Carried to later steps

Found by the reviews of steps 1 to 3, for the step or concept that touches each:

- **Step 4:** `Streams` still hold one-shot writes (a session's create, a message's send, an upload) by call order alone,
  in `App::hear` (`mikoshi/mikoshi-state/src/kit/streams.rs`), as `Jobs` did before step 1. Unreachable while `hear`
  applies each piece before any `keep`; reachable once the runner leaves the state crate.
- **Step 5:** a state must not stop wanting a write in flight, or `Jobs` starts it again: a convention until writes
  carry idempotency keys.
- **Step 5, the core split** (carried from step 2, which moved crates and records but no settings code): the settings file reserves the key `format` for every program on `native-sdk`, and a setting of that name
  is dropped silently; a `debug_assert` or a key no setting would use. The migration test's name no longer says that an
  unreadable format is kept.
- **Step 5, the core split:** a save rewrites a person's settings file with keys sorted and re-indented, its mode
  0600 where it was 0644, and leaves `settings.lock` in their config folder. Each is to be decided and recorded, not
  left to the file writer.
- **Step 5:** a banned crate still reaches a layer through an unbanned wrapper that re-exports it (`egui-winit`'s
  `pub use egui`, `hyper-util`, `hyper-rustls`), and the toolkit's `pub use accesskit` hands AccessKit upward. The
  apps (`mikoshi-app`, `native-demo`) have no ban, since cargo-deny refuses a banned crate with no parent.
- **Step 4:** `native-demo` is an app crate with a platform name; rename or split it (the gallery apart from the client
  on fixtures) when its window is retired. Its colour-literal check is a copy of the components' one.
- **The chrome concept (`native-icons`):** `native-own` closes every outline and strokes with butt quads, so an open
  chevron gets a closing line and a two-point line vanishes, where egui strokes open paths through lyon; egui's edge
  smoothing draws a one-pixel line along each fill's outline, growing a fill by half a pixel, shrinking even-odd
  holes and blending a translucent rim twice. No pixel capture of a path exists: capture one at icon size first.
- **The settings-at-parity concept (Type):** the monospace contract check can't judge a line with no narrow and wide
  letter of one style ("Chat"); a desktop font named with a style ("JetBrains Mono Bold 11") keeps the style word and
  is passed over; an older portal without `ReadOne` yields nothing, unstated; a family with no bold face and no weight
  axis draws bold as regular, unstated; giving up on the portal reads only as "not here". A wrong window width given to
  `Theme::new` in `restyle` is seen by no test (older than step 3).
- **Step 5, the contract:** a face with an ff ligature (Noto, Ubuntu) joins two letters into one shape, and the contract
  then fails a backend that is right: selection and copying hold (one glyph per character in egui's layout, copying
  from the source text), so the contract needs a rule that a letter with no shape of its own is drawn when the shape
  before it covers its place. egui's `lines()` would lose every stop after a ligature if a shaper ever emitted one
  glyph for it. Found when Linux CI drew `system-ui` in such a face; `native-own` now draws in the shipped faces alone.
- **Step 5:** egui's font data is keyed by family, weight and index, so a system Inter at 400 collides with the shipped
  one; the catalog reads italic faces egui never draws, and copies each face again. A silent session bus leaves the
  portal's thread blocked for the life of the process. The tokens' I/O ban is a clippy list, not `no_std`.

## Evidence

The design document is the artifact "Foundation review: decisions"; the two reviews, with file and line for every
finding, are kept in `.agent/review/foundation-lower.md` and `foundation-upper.md`. Neither reviewer built anything:
findings read from manifests alone (the `contract` feature's unification) are confirmed by the step that touches them.
