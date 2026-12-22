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
reader moving focus. Other operations known to lack one owner are issues labelled `one-owner`. Done in PR 47: the state keeps no focus and
asks by `FocusRequested`; the toolkit's `keep_focus` is the only place focus moves; the page declares on-focus
commands, fallbacks, layers with their own key, first control and return to the opener, and generations; what is left
is issue 51.

## Carried to later steps

Found by the reviews, each a GitHub issue labelled with the step or concept that mends it: `focus`, `step-4b`,
`step-5`, `chrome`, `settings-parity`, and `one-owner` for an operation without one owner (C14). The issues are the one
home; this record no longer lists them.

## Evidence

The design document is the artifact "Foundation review: decisions"; the two reviews, with file and line for every
finding, are kept in `.agent/review/foundation-lower.md` and `foundation-upper.md`. Neither reviewer built anything:
findings read from manifests alone (the `contract` feature's unification) are confirmed by the step that touches them.
