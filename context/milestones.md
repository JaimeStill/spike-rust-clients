# Milestones

**Ended on 2026-12-29, within M4.** What was left of it, and M5 to M7, weren't done ([context](README.md)).

**The question the experiment answers:** what should the foundation be for a Rust platform on which we
build native clients, and what Rust standards should all our development follow, clients or not?
Mikoshi is the subject because it's complex enough to exercise every answer.

**The full Mikoshi client is the evidence** (Jaime, 2026-12-19). Samples can't show how a client
strategy scales or how well it can be maintained; a whole client can. M2 and M3 built it to
[parity](parity.md), and the report judges the strategy's strengths and weaknesses from it. The
foundation grows only as a slice of the client needs it.

Each ends with its records updated, its scratch files removed, and a short notification to Jaime.

**Each also ends with its own progress report** (Jaime, 2026-12-19): a new Claude artifact for that milestone
alone, for general readers, in the style and format of [M0](https://claude.ai/artifact/Rm1CAZ85aQrPR9Fu2VhvjY)
and [M1](https://claude.ai/artifact/4cAXG1AZdLmTMdVxjFxfTg). Never fold two milestones into one, or replace an
earlier report. It gives the milestone's full story: what was built and checked, pictures, decisions with what
they give up, corrections, what it cost, and what is open. From M2 on it also holds a map of the
signal flow: what happens from a key press to the service and back, which layer owns each step, and what each layer
promises the next. Jaime steers from the layers, not the syntax, so a layer that can't be explained there is badly drawn. For each
module the map says what data it owns, what it derives and from where, and what it keeps (C14). It links to the report before it. Check its figures
against the records.

## M0. Bootstrap

The repository, checks, CI on three desktop systems, agent profiles, and the local Mikoshi.

Ends when CI is green, the stack answers `stack:status`, and the handoff test passes: an agent
given only the repository names the next action, the boundaries, and the roles, and the gaps it
finds are fixed.

## M1. The UI framework

1. **Screen on facts:** GPUI with gpui-component, Xilem/Masonry, egui, Dioxus Native (Blitz), Iced,
   Freya, Makepad. Verify each claim in source or by building, not from a README.
2. **Build one sample in the best two or three,** each in `bakeoff/<name>/`, outside the main
   workspace: a lazy context tree, a 10,000-row list, a streaming Markdown answer with selectable
   text, a text field with an input method, and one modal dialog.
3. **Weigh rolling our own.** Set the leading framework, with our modules on it, against a client SDK
   of our own composed from community crates, which are welcome wherever they fit (Jaime, 2026-12-19):
   `winit`, `wgpu`, `parley`, `accesskit`, and higher ones such as `masonry_core`. Say layer by layer what we
   would own, what each choice costs, and what moving from one to the other later would take.
4. **Decide against the rubric** in `docs/decisions/0002`. `architect-reviewer` challenges it
   before it is final.

| Gate (must pass) | Scored |
|---|---|
| Allowed licenses throughout ([0003](../docs/decisions/0003-licenses.md)), checked by `cargo-deny` | Mobile: builds, touch, on-screen keyboard |
| Builds and runs on all three desktop systems | Performance, memory, binary size |
| Input methods and text selection | Dependency count and release health |
| Keyboard focus control and theming | Testability without a display |
| | Code clarity, and the cost to replace it |
| | Accessibility tree, or the cost to add one ([0004](../docs/decisions/0004-accessibility-scored.md)) |

**What weighs most among the scored columns** (Jaime, 2026-12-19): the framework is a platform for
standardized applications that carry our own opinions, not only for this one. Control over direction
and implementation counts for more than components ready-made, as the web client builds on the
browser's own features with few dependencies. Small size and speed count too, and Android counts heavily, though it still doesn't block completion
([0001](../docs/decisions/0001-scope-and-licensing.md)). So for each gap, ask
whether a library module of ours can close it through the public API, or whether it needs a fork.

**Seeing the work** is built here, since the comparison needs it: `mise run look -- <target> <screen>` runs
an app in its own headless `sway`, opens a screen on fixture data, and captures it with `grim`.
It never touches the person's desktop session. The standard set for a screen is 1280px and 390px
wide, light and dark, plus long names, empty lists, and errors, beside the web client's capture of
the same screen. The harness drives an app with real key and pointer input, and reads the accessibility tree through
AT-SPI where the framework has one.

## M2. The core, without a UI

Dependencies point downward, and only the last two rows know the framework. Names may change.

| Crate | Holds | Study in the web client |
|---|---|---|
| `native-sdk`, now `native-core` and `native-http` | HTTP, problems, cursor paging, SSE with resume, resumable upload, stored preferences, a read-only mode | `web/src/sdk/`, web-app-sdk |
| `mikoshi-domain` | Entities and services: contexts, items, search, chat, rules, events | `web/src/domains/` |
| `mikoshi-state` | View state and commands (N7): selection, routes, session streams, notices, uploads | `web/src/*.ts` |
| `mikoshi-fixture` | A fake Mikoshi for hermetic tests | `web/test/browser/support/` |
| `native-foundation`, `native-components` | Tokens, themes, keys; reusable widgets | web-foundation, web-components |
| `mikoshi-app` | The composition root and each platform's shell | `web/src/main.ts`, `page.ts` |

**The foundation's proof comes beside M2 and before M3:** the six checks in
[0002](../docs/decisions/0002-foundation.md). M3 doesn't start until the first four pass.

TLS uses the operating system's trust store, so a private CA works with no certificate here.

## M3. Parity, a vertical slice at a time

**Nine checkpoints** (Jaime, 2026-12-22: tighter scope, so that wins come often and are celebrated), each something a
person can do in the app. Every parity row belongs to one; they replace the order in
[0009](../docs/decisions/0009-tighten-then-screens.md), D.

| | Checkpoint | What a person can do | Rows |
|---|---|---|---|
| 1 | Make it yours | Settings, help, the header, the keys | S1, S3, S8, P1 to P8: 11 |
| 2 | Ask a question | A chat with a streamed, cited answer | L1, L2, H1 to H5, H7, H8: 9 |
| 3 | Find and read | The tree, a context, a document; Back and Forward | S2, S4 to S6, T1 to T5, C1 to C5, I1 to I3, I6: 18 |
| 4 | Organize | Make, rename, move and delete contexts; delete items | A1 to A8, I10: 9 |
| 5 | Search | Search, with filters | Q1 to Q8: 8 |
| 6 | Add files | Pick or drop, upload, resume | U1 to U6: 6 |
| 7 | Work with the agent | Approvals, sub-agents, rules, notices, saved answers | H6, H9 to H14, I11, R1 to R4, N1 to N3: 15 |
| 8 | Watch it work | Stages, retry, the signal flow | I7 to I9, F1 to F5: 8 |
| 9 | Finish | PDF, audio and video; what holds across every view | I4, I5, S7, X1 to X7: 10 |

**One ends** when its rows are Pass, or Differs as Jaime accepts, its pull requests are merged, and Jaime can run it. Then
Jaime gets a few lines: pictures beside the web client's, the count out of 94, one thing learned, and how to try it. A row
that can't be shown yet moves to the checkpoint that can, and is said: S7, every dialog's focus, waits in 9 for the last
dialog, and each checkpoint checks its own. So with X1 to X5, which every checkpoint holds for its screens, and 9 for the whole. The
written report stays M3's, at its end.

**Four checkpoints of the foundation come between 7 and 8** (Jaime, 2026-12-24: handled as checkpoints of their own, and
not beside another's work; the design review is the fourth, Jaime's proposal of the same evening). No feature is built while they run. Work already begun beneath a screen is brought to its
merge first, so that nothing waits on a branch that the moves would break. They add no row, and every row that passes
must still pass.

| | Checkpoint | What is shown at its end |
|---|---|---|
| A, done | **The toolkit's memory is closed** | Focus, pointer, typing, scrolling, hints and telling are types with private fields, and a window's frame is written over the public methods of one type above them, `Interaction`. If they can't be closed so, the domains are redrawn before any crate moves. Then the shared contract opens 90 of the preview's states in a low window with the largest text, so that B and C are judged by it (issue 185 keeps what it doesn't see) |
| B, done | **The crates, and who tends them** | `native-surface`, `native-interface`, `native-design`, `native-interaction`, `native-view`, `native-frame` and `native-contract` stand alone beside `native-lifecycle`; the toolkit is gone, and gates hold which may use which. The agents' profiles follow the same pillars |
| Review, done | **The foundation is looked at whole, once** | Who built none of it reads the crates as a stranger would (what is public and needn't be, stands twice, or can go), the tests (what overlaps, is slow for what it proves, or can't fail), and CI with our own scripts (where time goes, what never caught anything, what is done by hand). A finding counts if it removes something, makes something faster, or prevents a mistake that was made. Mended is what C builds on, or what is cheap now and dear later; the rest is issues. One round of review and one of mends, half a day at most. The public interfaces keep their shape unless one is plainly wrong: C is their test |
| C, done | **A page said once** | The probe declared the decision card in the state, by the seven tests of [0015](../docs/decisions/0015-interface-crates.md): it works, isn't shorter, and isn't built. What is built ends five of the six mistakes that the review's example met, or makes them loud in a test, and the sixth where `Body::lay` is used; that example's note takes 21 lines where it took 50 ([journal](journal/2026-12-25-m3-page-once.md)). After the second screen of 8, whether screens did get shorter is counted |

**Two probes come before their checkpoint:** dropping and picking files (issue 82) opens 6, and playing media
([0010](../docs/decisions/0010-system-libraries.md)) comes before 4, since it decides the most of what is left.

**Before the first slice, the web client's interface is assessed** (Jaime, 2026-12-20), so that its weak spots aren't
copied into every native screen. An agent uses each of its screens on demo data, with mouse and keyboard, wide and
narrow, light and dark, and holds them against the standards they were built to: the capstone's `STANDARDS.md` and
`docs/client.md`, and `architecture/standards/web-elemental/`. `docs/interface.md` records what works, what doesn't,
and where a standard is wrong, silent, or not followed. The lead decides each finding for the native client: parity keeps
what a person can do, and a better way to do it is marked **Differs**, with its reason. Larger changes go to Jaime.

**The token system is designed before the first slice** (Jaime, 2026-12-20), beside the interface's assessment, in
`docs/tokens.md`, and `architect-reviewer` challenges it. It isn't a copy of the web's, which has issues of its own.

1. **Take stock:** what each token of web-foundation is used for, across the web foundation, its components, and the web
   client, and what is mixed by hand for want of a token.
2. **Settle the smallest core set:** colors by what they are for, then spaces, sizes of text, fonts, corners, lines, and
   motion. Each names its use, what it is read against, and the contrast it must have. A token without a reader goes.
3. **Variants:** a named set of values that says which it extends and changes only what differs, for color, space, or
   type alone, or all together. The defaults ship in the program in the same form that a person's own file has, so one
   loader reads both.
4. **Mend the palettes,** as proposals for web-foundation, which is read-only here, and at once in the native client.

**What Jaime finds wrong with the palettes** (2026-12-20), and the design starts from: hues have too few variants to be
expressive, and some themes lack hues altogether. In Zen, yellow and orange are one color, and so are purple and magenta;
in Everforest, purple and magenta are. So each hue becomes a short scale, with steps for a faint fill, an edge, a solid
fill, and text, and text that is read on the solid one. A palette states the steps it has an opinion on, and the rest are
worked out from them. A test holds every pair of hues in a palette apart by a distance that a person can see, in both
schemes. A palette whose source lacks a hue gets one made to match, marked as ours and not the source's.
Distances in OKLab show others nearly alike: in Everforest dark, green and cyan (0.045) and cyan and blue (0.053), and in
Zen dark, cyan and blue (0.052). GitHub and Catppuccin have eight hues that differ, the closest at 0.070.

What a first look found, contrast against `--bg`, where text needs 4.5 and a control's edge 3:

- **Everforest light fails the most:** text 5.2, second text 3.1, third 2.6, every hue 2.1 to 3.1, a control's edge 1.7.
- Catppuccin light: second text 4.4, third 2.8, magenta 2.3, and orange, green, and cyan 2.6 to 3.3.
- **A control's edge passes in one case of eight,** Catppuccin dark at 3.4. GitHub's is 1.5 and 1.6.
- Third text passes in GitHub light alone, at 4.5, and is read in 16 places.
- The second text color is read in 50 places, more than any other token. Hues are named for a color, and the five roles
  are hooks that no palette sets, so a palette can't say which of its colors is safe for a role.
- There is no token for hover, selection, or text on a filled button. Eight rules mix such colors by hand, at five
  different strengths or more.

**The first slice joins settings to the theme.** Both exist and nothing connects them: `mikoshi-state` holds and stores
the choices, and `native-components` has one `Theme`, light or dark, with a text size.

- One function makes a `Theme` from the settings, the system's scheme, and the text size. Components read its tokens
  (colors, sizes, spaces, font families) and never a setting. Nothing else names a color, a space, or a font.
- **Palettes and fonts are open sets** (Jaime, 2026-12-20): a native client isn't held to what a server sends, as the web
  client is. One catalog of resources has three sources: what ships in the program, what the system has installed, and
  what a person adds to the application's data folder. The installation itself is never written to, since signed
  packages and phones forbid it. Components can't tell the sources apart.
- A palette is data and not code, in a documented file, and a setting holds its name and not a member of an enum. One
  that is missing or damaged falls back to the default and says so, and the choice is kept for when it returns.
- The shipped palettes are web-foundation's four, tested for contrast in both schemes. One that a person adds is
  measured too, and they are warned and not refused.
- **Tokens in CSS's own syntax, as a trial** (Jaime's idea, 2026-12-20). A theme file declares custom properties, and may
  set any token: palettes, spaces, corners, type, and those of one component. web-foundation declares 60 names, and
  their values use `var()`, `light-dark()`, `calc()`, `min()`, and `progress()`, in blocks that name one profile. So the
  native client could read the same files, and web and native would share one source. `cssparser` 0.38.0, MPL-2.0, can
  split the syntax. No general selectors, cascade, or layout: those are a browser.
  - Tokens have three levels, each naming only the one above: raw colors, what they are for, and one component's own.
  - A file is resolved into the typed `Theme` when it, the scheme, the text size, or the window's size changes (two
    tokens follow the window), and not in other frames. Components read fields. A test fails when a token has no value.
  - A cycle, an unknown function, or a value of the wrong kind names its line and keeps the default.
  - A changed file shows at once in the running program.
  - Kept if web-foundation's files resolve to the colors and sizes a browser computes from them, in at most about 600
    lines of ours. Else a plain file of names and values does the same job without sharing the web's.
- Any installed font can be chosen for text and for code. What the chosen one lacks comes from the shipped fonts, then
  the system's. Text is measured anew when a font changes. Files from outside are untrusted: limits on size, and no
  crash on a damaged one. Only shipped fonts need a license of ours ([0003](../docs/decisions/0003-licenses.md)).
- The choices every client has (palette, scheme, space, type, code lines) move out of `mikoshi-state` to a shared layer.
  What is Mikoshi's own stays.
- `Look::paint` tells only dark from light today. It must change with everything that changes what is painted.

**Faults of the test screen that the first slice mends,** found by use on 2026-12-20:

- Why a control is refused shows nowhere on the screen, by mouse or by key. Only an accessibility tool is told.
- At the largest text on the narrowest phone, the header and the message field leave the conversation no room.
- Long labels are cut at a dialog's edge, with no ellipsis and no second line.
- In the narrow header, Tab goes down to Search and back up.
- An empty session says nothing, and the Help and Delete dialogs have no text.

**And from the second review of the toolkit,** the same day:

- Modal is a property that a page sets, and not what `Access::Dialog` alone means: confirming a delete is an alert
  dialog, and menus are modal too.
- Once a message is sent, the focus returns to the message field. The state decides that. A click on Send now leaves it
  on Send, and what is typed next is lost.
- A pointer that moves while a key is held lets the key's letter through (`spent` in `toolkit.rs`). Clear it on key and
  button events alone.
- The state refuses repeated keys where it reads a list, and `access.rs` survives them in a list's rows. Controls
  outside lists already do.
- An accessibility tool's own actions on an inert field go straight to egui (`bridge.rs`), and no test sets a text so.
- One frame on an efficiency core is split into page, show, tell, and egui, before and after the screen is rewritten.
- **From the review of selection by touch** (check 5): a selection made by touch can be dismissed by a tap without
  copying; a long press doesn't select under a dialog (`hold_long` checks `page.covers`); the start handle hangs left
  and the end handle right, so both can be grabbed on a short word; a finger held after a long press extends the
  selection instead of scrolling; the handles aren't told as buttons that do nothing; Copy stays inside the view; and
  whether Ctrl+C on a touch screen should drop the selection. The backend owns the window's loop, so no shell has to
  call `note_request` (N6), and `Program` keeps to the safe area. `move_end` and `ends` move out of the transcript
  when a second thing selects text; until then they, `place_handle`, and `Drag::Began::finger` are in the one-user
  table. Only one touch selection is alive on a screen at a time.
- **From check 6, for M6 before any iOS screen:** text composition on iOS (`UITextInput` of ours, or winit 0.31);
  egui-wgpu asks for WebGPU's default limits, which the simulator's Metal doesn't meet (`bakeoff/egui-ios/src/screen.rs`
  asks for the adapter's); the clipboard and system fonts are off on iOS, since arboard builds Wayland's code there, so
  a bundled CJK fallback font is needed; the on-screen keyboard covers the lower half, with no insets from winit 0.30.
  A test on a real iPhone needs an Apple developer account, which is Jaime's to decide.
- **C14 written down, in M3's first slice:** each crate's documentation says what it owns, what it derives and from
  what, and what it keeps. The M2 report's map had to be pieced together from the code.
- **The demonstration never reaches the network:** it answers from a made-up service through `State::settle_with`
  (`mikoshi/mikoshi-preview/src/client.rs`, then `native-demo`). The real path, through `Client`, `Runtime`, and `mikoshi_state::App`, runs only in
  `mikoshi-state`'s tests. M3's first slice drives the screen through it, against the experiment's own Mikoshi.
- `scripts/lint-private.sh` takes a file that Git doesn't track, for reports.
- **From the acceptance test of the app shell** (`.agent/review/shell-use.md`, for the client's own screens): a second launch
  raises the window on Wayland (xdg-activation token passed on, F7); an unreachable service is told in the main pane and
  announced, not a transport error in the tree (F8); read-only is told at launch and its writes disabled, not refused
  after a dialog (F9); the root's list scrolls at 390 (F1); no demo text (F2); the context view's path and current
  marks, items with metadata and content (F3, F4); nothing moves under the pointer when a context is chosen (F5);
  disabled buttons look disabled in everforest dark (F6); the main region and the window named, tree rows with
  expanded state and level, a dialog hiding the page beneath it from the tree (F10, F11).
- **The emulator check fails on its own** (3 of its last 5 runs, two branches, none touching Android): typed keys arrive
  empty (`[plain] FAIL Gboard keys h, i`). Found and mended in the harness before M6 leans on it.
- **After a merge of main, the full check runs before the push:** PR 24 failed on every platform when the upload fix's
  new test met the shell's new `App::new`.
- **From the acceptance test of telling** (`.agent/review/telling-use.md`): the read-only status told to a screen reader at
  launch, not only present in the first tree (F7); a reason a person can read, not the transport's string (F1); the
  banner not pushing the page down when it comes (F2); in read-only, Upload says the read-only reason (F3, with
  uploads); a click outside the notices list closes it (F4); a notice ends with a full stop, so joined ones read (F6);
  the service out of reach told within a few seconds mid-session, and the feed telling of its first failed attempt (the
  SDK's five reconnects take 15 s; EventSource's idiom tells at the first).
- **After the screens' review** (`.agent/review/screens.md`): `activate` refusing a NUL has no test (it needs a Wayland
  window); a raise without a token still goes through a frame; egui's repaint callback may not wake the loop for a raise
  while another repaint waits (from reading only); X11's startup id, and the first launch using its own token.
- **A Windows lint in the local check:** PR 24 failed twice on Windows alone (constants and a test used only on Unix);
  `cargo clippy --target x86_64-pc-windows-gnu` in `mise run check` would have caught both, if the C dependencies allow it.
- **The shell review's residue** (`.agent/review/shell.md`, round 2): a second signal ends a copy hung in a frame, and
  the lock wait answers a stop (R2); `Late::for_` checks the reader's own name (R3, when the coordinator graduates);
  the instance tests' joins bounded (R5); a test of `Stop` in `tests/`; shutdown failures shown to the person, not only
  stderr (L3); the claim tested on macOS and Windows (L5); the scripted signal run in `mise run check`.
- **From the acceptance test of settings and the theme** (`.agent/review/tokens-use.md`, for the app shell): notices can be
  dismissed in the window and are named in the accessibility tree, with their text; the shortcuts checkbox label isn't
  cut at 390 or touching the edge at 1280; the focused control stays in view at 390 with the largest text; a person's
  palette's contrast warnings are shown, each pair with its two tokens and ratio; settings groups tell their value to a
  screen reader, with focus on the checked choice; settings persist across a restart, by use; a folder's faults are
  told whatever set is chosen; "zen" and "Default (Zen)" aren't two entries; arrow keys wrap in a group; a preview
  beside the settings, as the web's.
- **From the acceptance test of settings** (`.agent/review/settings-use.md`):
  - A tree row's set size isn't heard, since AT-SPI reads it only from a container; the tree's rows need nested groups
    (the sixth concept).
  - `worse` lists stroke pairs (orange and yellow, purple and magenta) as added when only cyan changed: explain in a
    sentence or a test why a hue moved changes its neighbours' findings.
  - The warnings' padding is held only at each line's start; the right edge and the top clip have no test.
  - The warnings are one description on a panel to a reader, not a list of items.
  - A ring on the warnings in the focus-in-view test never runs, since its windows use shipped palettes.
- **The settings review's residue** (`.agent/review/settings.md`):
  - L4: the focus test doesn't hold the ring's margin, since `List::reveal` adds its own 24 px; test in a view small
    enough that the margin drops under the reach, or drop the reach.
  - L7: a person's own `zen.toml` shadows the shipped zen, so the default palette is offered under no "(default)"
    and a kept `default` reads as the person's zen.
  - L8: the contract's focus check asks `focus_node`, the rule it checks; give it an independent expectation, and
    inject the fault of `Page::named` taking an option's node for its choice.
  - L10: measure `Catalog::read` with 32 person's palettes, each resolved with its baseline in both schemes, on start
    and on each opening of Settings.
- ~~**An upload test fails once under a full check's load**~~ Mended on `m3-uploads-race`: the app started work again
  whose answer had come but wasn't yet taken in ([journal](journal.md)).
- `look` refuses to overwrite a finished run's captures without a flag.
- **Uploads and writes against their idioms** (C16, Jaime, 2026-12-21): compare `mikoshi-state`'s uploads and the
  service's upload API with the resumable-upload idiom (tus, HTTP ranges), and its writes that aren't idempotent with
  idempotency keys (the IETF `Idempotency-Key` header): what each would have prevented, what the service would need, and
  whether to propose it to the service (in the clone under `.agent/repos/`).
- **After the restarted-work fault** (`.agent/review/race.md`): a query of `Jobs::tickets`, so the test counts starts
  exactly, and a committed case of a write in the same frame's answers, sent once.
- A contract rule: a click on a control that then goes away doesn't move a list. `keep_focus` now scrolls only after a
  key; nothing but `touch.rs` guards it.
- **A control may declare that it settles** (Jaime, 2026-12-20): for a time after it appears or changes what it
  does, it takes no input, by pointer, key, or accessibility tool alike, as Stop does after it takes Send's place. The
  toolkit enforces it the same way everywhere, and nothing settles that doesn't declare it. The time is a motion token,
  `--duration-s`'s 120 ms to start with, which Jaime tunes in M4. The control shows it by fading in, and doesn't look
  disabled for so short a time. A test covers each kind of input.
- Answers to save are kept in a dialog, as the web client does, and not as a button each in the toolbar.
- The demonstration prints a trace of each frame and each command, when asked to by its environment. Checks patched
  that into copies by hand.
- A capture of a measured screen is looked at before its numbers count. One hid the answer that it timed.
- Runs that time nothing don't wait behind the build lock.
- Space toggles a check box once its save has finished, by hand in a window.
- `scripts/` gets a task that makes a copy for breaking code, with the build cache cloned, for every reviewer.
- **The web's chrome at parity, as one concept** (found on `m3-tree`, 2026-12-21): the header and the side pane's head
  as the web draws them, with glyph buttons (the components have none yet). The side pane's head now keeps the room for
  all five text actions, so choosing a context moves no row, at the cost of an empty band of about 37 px at the root
  (`.state/shots/app/select1280/sheet.png`); the web's head is the path in bold over one row of glyphs, Rename, Move and
  Delete hidden at the root (`web/src/page.ts`, `.side-head`). The drawer at 390 lacks the web's title row with its
  close glyph and the path (`.state/shots/app/drawer/beside-web.png`). The header has no height budget: at 390 with the
  largest text it takes about 300 px, so a window 300 px high shows no view and Tab reaches none of it (interface
  proposal 23 and scroll-regions' missing budget).
  - In dark, the drawer at 390 has no visible edge against the dimmed page
    (`.state/shots/tu6/sz-small-390/390-dark-b-drawer.png`).
  - The tree's chevrons are thinner and smaller than the web's; they go with the glyphs.
  - At 390 the view's path and tab row scroll away with the list, where the web keeps them fixed (S4, C1).
- **Tests that hear the updates, not a snapshot** (T6 of `m3-tree`'s review): a driver that keeps one AccessKit consumer
  tree and applies each update would find a row told without its group by machine; the reader builds one from all heard.
- **The pane's reserved band is worked out twice** (T8): `put_all` flows the buttons shown and `pane` flows all five
  again; held only at 1280 and default text. The web's chrome (above) replaces it; do not copy it.
- **The shipped screen keeps the toolkit's contract** (T10): only the components and the demo run it; `mikoshi-screens`
  should run `keep` too.
- **For M5's review: a tree row's level and open state don't reach Orca** (found on `m3-tree`, 2026-12-21). AccessKit's
  AT-SPI adapter (`accesskit_atspi_common` 0.21.2, under `accesskit_unix` 0.24.2) maps neither `Node::is_expanded` to
  `STATE_EXPANDABLE`/`EXPANDED` nor `Node::level` to a `level` attribute; UI Automation and macOS read both. Upstream:
  AccessKit issue 824 (open), pull request 665 (adds Expandable). Today Orca hears each row's name, selected, and its
  place and set size (`posinset`/`setsize`, from the nested groups), and not its level or whether it is open
  (`.state/shots/app/tree1/1280-dark.tree.txt`). The nodes carry both, so the fix is the adapter's. Weigh a `[patch]` of
  `accesskit_atspi_common` (about fifteen lines) against contributing to 665; the lead chose neither on `m3-tree`, since
  accessibility is scored and a fork is paid at every upgrade. A group's `setsize` is heard as its parent row's: the
  consumer reads every node's from its nearest sized ancestor, never its own (`accesskit_consumer` 0.39.3,
  `size_of_set_from_container`), though our group carries its own rows' count; the rows' sizes are right. Since step 5's accessibility slice the reader that reads as the adapters do is the toolkit's own, `native_toolkit::adapter::read`; `mikoshi-screens`' test `each_row_is_heard_with_its_place_among_its_siblings_and_carries_its_level_and_open_state` holds that both reach the tree, at 1280 and 390.

**Keeping state current without reading too much** (Jaime, 2026-12-20). `mikoshi-state/src/state/fresh.rs` decides it for
the whole client: an event is a hint, what it concerns is read again if it shows, and bursts become one read. The slice
with the item lists measures what is left, on a busy service, and mends what pays:

- An item placed in any context reads the open list again, though the event names the context.
- A read brings a whole page for one changed row. Where what comes back is the same, nothing below may be laid out again.
- The service gives lists no version, so a read can't be answered with "nothing changed". Only files have one, their
  digest. Whether lists should is a proposal for the capstone, with the numbers.
- A context's events carry the whole context as it was stored (`docs/contexts.md`), and the client reads its branch again
  all the same. A rename could be applied in place, without a read. But a context has no version, so an event and a read
  that cross can't be put in order for certain. Weigh applying it at once and reading later, or asking for a version.

**Each slice records how the strategy is holding up,** in the journal, for the report:

- what it reused from the foundation, what it added, and what it had to change there
- which operations have a second caller, and which were written twice or tied to one screen (C12)
- which layers one feature touched, and any place a lower crate's types leaked upward
- faults found by the verifier, and whether a test or the compiler could have caught them
- build time, program size, and memory, so that growth shows
- tokens and rework
- **friction that came back:** code written a second time, a fault of a kind seen before, or a rule that had to be
  remembered. Name what a convention or a type would have prevented. M5 starts from this list

**Twice, test maintenance directly:** upgrade the crate beneath one layer, and change one early feature
late. Record what each touched.

Ends when every row of [parity](parity.md) is Pass, or Differs with a reason Jaime accepts
([0009](../docs/decisions/0009-tighten-then-screens.md)).

## M4. One design

Jaime's review of M3 (2026-12-28) found a sound core under screens that don't agree with each other, and moved the design ahead of the devices
([0018](../docs/decisions/0018-one-design.md)). Records older than that day call the devices M4 and the standard M6.

**First, a small group that needs no design:**

1. Faults that the review found: the hint that doesn't come back, stages that never end, the app's name that doesn't lead home, and Alt with an
   arrow, which failed at times and whose cause isn't known.
2. The process that reads PDFs is locked up (issue 315), and an approval says when its target lies outside the context (issue 314).
3. The first three things [from Blood](from-blood.md), in their order.
4. A day's trial of typing on a phone, so that the largest unknown among the devices isn't met last.

**Then the design,** which grows [the design principles](../docs/design-principles.md) as it goes:

| | Checkpoint | What a person sees at its end |
|---|---|---|
| 1 | Choose a direction | Three working layouts, over one frame if its probe holds ([0018](../docs/decisions/0018-one-design.md)), chosen in the settings, with a first form of the one row, the one bar of actions, and an item's content and details. Jaime says, after use, which layouts stay |
| 2 | One way to use it | One style of list and one set of keys for each kind of control, on every screen; the frame around them settled |
| 3 | An item | One bar of actions for every kind, the content apart from the details, and stages, signals and events together in the details. Video fills the window or the screen, and its controls use its width |
| 4 | Chat | A place of its own that gathers every conversation, each still held in its context |
| 5 | The rest, and the whole | Search, dialogs, uploads and narrow windows follow, and every screen is looked at beside the others |

**The service** gets what these need, in the clone under `.agent/repos/`: every conversation in one list, a name for each, and what happened to an
item kept for as long as the item is.

**The user test.** Jaime is the user, and the building waits for the first round.

- **About three variants of the working application,** not mockups, each a different answer to a question that the
  assessments left open, such as how the tree, the content, and the chat share the window. Each says in a line what it
  bets on. They share everything beneath the views, and what a variant has to change there is a finding about the
  layers.
- **One program that switches between them while it runs,** keeping the person's place, on the experiment's own Mikoshi
  with demo data. It runs on Jaime's laptop, with a one-page guide: how to start it, the tasks to try, and nothing that
  steers the answer. The web client is open beside it for the same tasks.
- **Round one:** Jaime uses all of them, in an order that isn't the order we prefer, and says what feels right, in any
  combination, and what doesn't. Feedback is recorded in their own words before it is interpreted.
- **Round two and on:** Jaime says which layouts stay, and what one of them takes from another. Each that stays is refined in use until Jaime
  accepts it, and is a choice in the settings. The code of what doesn't stay is removed.
- Each preference that holds beyond this application becomes a guideline, with what was tried and not kept beside it.

Ends when Jaime accepts the design in use, every row of [parity](parity.md) still passes or differs with a reason that Jaime accepted, and
each principle says whether the app follows it.

## M5. The whole, reviewed

**The crate factory** (Jaime, 2026-12-20). Infrastructure born in the toolkit or an app graduates as a fully conceived
crate, and the crates fit clean, hierarchical boundaries ([layers](../docs/layers.md)). The review graduates what is ready, by
the criteria there, settles each layer's boundary, and checks that every edge points down. M7 writes the layers and
the graduation into the standard.

The finished client is reviewed as one thing, and its code is laid out the way the standard should teach (Jaime,
2026-12-20). Reviews before this one see a slice at a time, and what a slice repeats or works around shows only
across all of them.

1. **Find waste and friction.** Work from measurements and from the slices' records, not from taste: operations written
   twice, layers that only pass things on, types that leak upward, parts with one user, tests that repeat each other,
   facts with two owners, copies with no reason, what is allocated and computed in each frame, start time, memory, program size, build time, and how many files one
   feature touches. Agents who haven't built any of it each add the same small feature, and what slows them is recorded.
2. **Look for conventions.** The model is N7: a button no longer does a thing, it sends a command, and so do a key and
   an accessibility tool. Separating those two removed whole kinds of fault. Ask of each friction whether two things are
   joined that should be apart, or one thing is decided in several places. A convention is kept when it has a kind of
   fault or a repeated cost that it prevents, at least two places that use it, and, where possible, a type or a check
   that enforces it. Record the ones turned down too, with the reason.
3. **Settle the layout.** Weigh at least two layouts of the crates and modules against each other: which way
   dependencies point, where a new feature goes, what another client could take unchanged, and what each costs to build.
   `architect-reviewer` challenges the choice, and Jaime reviews the shape and structure of the code before it is applied.
4. **Apply it and prove it.** Change the client to the layout and the conventions, one at a time, with the numbers before
   and after. One that doesn't pay is taken out again. `parity-verifier` then checks the whole client by use.

**A second app on the same crates** (Jaime, 2026-12-28: "We could prove it out as part of the experiment with a small standalone app?"). That
`native/` serves more than Mikoshi is what we say and haven't shown: nothing else has been built on it. What kind of app, when, by whom and what is
counted are the lead's proposal, which Jaime accepted that day: a small app for Markdown notes, built once the layout above is applied and before
M7 writes the standard. What it changes in `native/` or in the layout is applied to Mikoshi's client too before M5 ends, or written down as too large, with
its cost.

- **What it does:** it opens a folder on the computer, shows its notes as a tree, and reads, edits and searches them. No service, no account and
  no assistant, so that what assumes one shows. Its features are listed before it starts, and it ends with that list. It saves what a person
  writes, so before the first version that writes a file, its saving gets a row in [the critical bases](../docs/critical-bases.md).
- **Where it lives:** in a Cargo workspace of its own beside `mikoshi/`, which CLAUDE.md and the lists of the checks then name. Until a build goes to Jaime it is tried only on made-up
  folders under `.agent/`.
- **Its design is drawn first,** by [the way of drawings](leading.md#drawing-before-building), and Jaime settles it (Jaime, 2026-12-28). The lead's order: the drawings begin late in M4,
  once the design language stands. First comes whether a note is read and edited in one place, in two modes, or side by side; then the tree and
  search, at narrow widths too; then saving, and a note that another program changes while it is open. The rest starts from
  [the design principles](../docs/design-principles.md), and where one doesn't fit an app of this kind, that is a finding.
- **Who builds it** is a fresh agent, given the documentation of `native/` and the drawings, and not the code of Mikoshi's client, since reading there how a
  crate is used would spoil the count. They don't change `native/`: what is missing or in the way is written down first, and then its owner mends it.
- **What is counted:** the crates used as they are, those that had to change, and what was missing; what had to come down from `mikoshi/`, where
  [layers](../docs/layers.md) already names some; and the time and the tokens for each feature on its list, beside those for each row of
  Mikoshi's screens in [costs](costs.md).
- **What it can't show:** it is small, by agents of the same kind, on the same laptop. It answers whether a second app can stand on the crates, not
  how the tenth would.

**The interface is evaluated beside the code,** in both clients, on the same tasks: find an item, ask about it, upload a
file, approve a tool, recover from an error.

1. **Measure what can be measured:** steps and keys for each task, what is reachable without a mouse, contrast, target
   sizes, what a person is told while waiting and after a failure, and whether the same thing looks and acts the same
   everywhere.
2. **Jaime tests the whole as its user** (asked for by Jaime, 2026-12-20), once more after M4's rounds. An agent's judgment is labeled as that, and
   what Jaime reports counts for more.
3. **Revise the principles and guidelines.** For each rule in the existing standards: keep, change, drop, or add, with
   the screen that shows why. Separate what holds for any client from what belongs to the web or to native alone.
4. **Improve the native client** where a finding pays, and check it again by use.

**The interface stack, weighed** (Jaime, 2026-12-21). Two clients on two interface stacks fight to keep parity, so
the review asks whether owning the interface layer pays, against one web presentation for both. Native widgets drawn
into the browser through WebAssembly are not the candidate: a canvas, by our reading and not yet measured, loses the
browser's accessibility, selection, find and input methods. The candidate is the web client's own presentation, its Lit
components unchanged, inside a native shell (Tauri-style: the system's webview), so that one presentation serves both.
It is a separate program, apart from M4's variants, and removed at the end of M5.

1. **What it takes and what it adds.** How much of the web client's presentation and TypeScript state it uses
   unchanged; what the shell must add for the native client's duties (keys and commands, files, settings, the network
   held on a broken link, notifications); and whether those duties are met by the web client's state, by
   `mikoshi-state` across a bridge, or not at all. Where a bridge is used: what state crosses it, and how a streamed
   answer behaves across it. Whether the Rust core reaches the browser at all: the SDK's transport (hyper and Tokio)
   doesn't build for WebAssembly today, and what a browser transport would take.
2. **The same measures as the egui client:** what keeping parity costs, by the device in item 1 of the review above
   (fresh agents add the same small feature to each, and their time, the files touched and the build time are
   counted); accessibility; start time; memory; program size; Android and iOS; and Jaime's experience of each when they
   test the whole (item 2 of the interface's evaluation above). WebView2 and WKWebView run only on CI's runners (0001), so their differences are test results, not feel.
3. **Licences first.** The crates are checked by `deny.toml`; WebKitGTK, a system library under the LGPL, is not seen by
   it and is read against [0003](../docs/decisions/0003-licenses.md), with any unmaintained-crate advisories. If the
   shell can't pass, it is dropped, and that is the finding.

[0001](../docs/decisions/0001-scope-and-licensing.md) keeps webview shells out of the client; this variant is a
measurement for the report, recorded there. The report's part on the client answers the question with these numbers.

The interface's design is settled in M4, before the code's layout is, since what is learned there may move it.

The web client and `~/architecture` are read-only here, so changes to them are written as proposals. The service's are built in
its clone ([0018](../docs/decisions/0018-one-design.md)).

Ends when Jaime accepts the refined client, it follows the layout it recommends, parity still holds, the interface's findings are fixed or
recorded, each convention and guideline has its evidence, and the interface stack's measures are recorded for both
stacks, or the shell's failure to pass its licences is. The second app does what its list says, and what it showed of the crates is recorded. What it
finds too large to change is written down for the report, with its cost.

## M6. Devices and releases

Desktop packages, then Android, then the iOS simulator, with narrow layouts. Each package carries a
generated third-party notices file ([0003](../docs/decisions/0003-licenses.md)). A throwaway mobile
build runs in CI from M1, so a blocker surfaces early.

Before the first package for Windows, the process that reads a PDF is confined there too ([396](https://github.com/JaimeStill/spike-rust-clients/issues/396)). Before the first signed one for macOS, it is settled how it is
confined in that ([403](https://github.com/JaimeStill/spike-rust-clients/issues/403)). On a phone no PDF is shown: iOS lets an app start no process, and on Android nothing of ours confines one yet ([0016](../docs/decisions/0016-pdf.md)).

## M7. The standard and the report

Both draw on what M5 proved in the code, and the standard recommends nothing that Mikoshi's client doesn't do.

The draft in `standard/`, in the form of `architecture/standards/go-elemental/`: general Rust
principles, with native clients as a group inside, and beside it the revised guidelines for interfaces, with the changes
proposed to the web standard and the capstone. Two principles go up to the architecture itself, once the code has proven them
([proposal](../docs/proposals/two-principles.md), C21 and C22). Then the report, for a general reader. It has three parts: the client,
the standard, and the factory that built them ([factory](factory.md)), with what another effort would need to work this
way.
Adopting either is Jaime's decision.

Last, after the report, come the one-page designs. The overview of the experiment is made anew in any case. A page for each of the five things that it tests
is made if Jaime found that the trial, "Way of working", holds as a complete idea. The verdict, what each page shows and their order are in
[reports](reports.md).

Drawing a thing to try it before it is built ([leading](leading.md)) is a candidate for the guidelines for interfaces.

## After the spike: the web client follows

Once the Rust app is complete, the web client is brought into line with it (Jaime, 2026-12-28), from [the design principles](../docs/design-principles.md)
and the differences listed in issue 110. What only makes sense on one of the two is marked so there.
