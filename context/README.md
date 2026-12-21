# Context

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20, with its
[report](reports.md).

**Next action:** a review of the whole foundation before more is built on it (Jaime, 2026-12-21), read-only, by two
agents on separate halves of the layers, each given the code and the principles, not the lead's conclusions. Three axes:
how each layer would be designed from the ground up knowing what is known now; the code's own layout (crate boundaries,
one shape for every closed system's surface, module naming, a template a new crate is born from, error-proneness at the
joints, shared test support); and alignment with every page of `~/architecture/architecture/principles`, read in full,
agent separation and context architecture first (agent tasks into `.agent/mise-tasks` under `MISE_ENV=agent`, one home
per detail, plain established terms over coined ones). The lead writes one design document with the gaps ranked by cost
of delay and the corrections in order; Jaime decides before any code moves. Then settings at parity and the web's chrome
at parity (glyph buttons from a `native-icons` crate, the twin of the web's Octicons, drawn as vector paths converted at
build time), each brief naming the web component it matches.

**The sixth concept is merged:** the page as a person meets it. The context tree is a WAI-ARIA tree view, rows in nested
groups so a reader hears place and size (level and open state wait on AccessKit's AT-SPI adapter, issue 824); 5,000 rows
open in 154 ms with a tool listening; the view scrolls at 390 and choosing a context moves nothing; the window and main
region are named; a dialog or drawer is modal, nothing beneath reachable; the accent is each palette's cyan, stated by
the client as the web's app layer does; `scripts/plant.sh` injects a fault in a copy and says whether a test saw it.

**Parity first** ([0007](decisions/0007-parity-first.md)): the first layout and its elements match the web client's,
with the accessibility idioms underneath; interface.md's proposals wait for M5's variants.

**The fifth concept is merged:** settings a person can use and trust. The groups are radio groups by the WAI-ARIA idiom
(one Tab stop, focus and place told on the checked option, arrows wrapping); the dialog fits at every width and text size
with its focus in view; a palette's contrast warnings are listed in Settings, counted as a linter counts against its
baseline (what a set adds to the one it extends, or to the default), and reachable by keyboard; the settings file keeps a
later version's format and keys, and reads `default` as zen.

**The fourth concept is merged:** what the client tells a person. What happened is an Event, told as a polite status and
kept as a notice; what holds (out of reach, read only) is a Query, shown as a banner; writes are refused in read-only
with their reason, and nothing a client that only reads was left is started. The shape is in `mikoshi-screens`' docs.

**The third concept is merged:** the client's own screen. `mikoshi-screens` (layer 7½, [layers](layers.md)) holds it,
fed through `Feed` by the real app and by the demo alike; `mikoshi-app` no longer depends on the demo. A second launch
raises the window on Wayland by xdg-activation, from another workspace too, where the compositor allows it
([hosts](hosts.md), N8).

**The second concept is merged:** the real app shell. `mikoshi-app` is composed at one root and run by a lifecycle
coordinator ([0006](decisions/0006-app-shape.md)); it reaches the experiment's own Mikoshi, writes only to it, keeps a
person's settings however it ends (close, error, panic, the host's stop signals), and runs as one copy.

**The first concept is merged:** settings drive the theme. [Tokens](tokens.md) resolve in `native-tokens`, the first crate
to graduate ([layers](layers.md)); every component reads token names; a person's own sets are read from their data folder.

**M3's design is done:** the web client's interface is assessed ([interface](interface.md), 26 proposals decided), and
the token system is designed and reviewed ([tokens](tokens.md)). Questions A6 to A12 wait on Jaime, each with a default.

**0002 is settled:** egui, beneath our own toolkit layer. Its speed misses are dated for M3's first slice. Both phones
pass their checks, and stay in scope; iOS text composition and a real device are M4's open risks.

**The core is done:** the network layer, contexts, items, search, commands, chat, tool rules, events, uploads, content,
and settings. Real model answers and real uploads are untested, since both may cost money.

**M3 opens with design, not screens:** the web client's interface is assessed, and the token system is designed, as
[milestones](milestones.md) says. M5 is a review of the whole, with Jaime as its user, and M6 the standard.

**Then build the full Mikoshi client,** M3 and M4. It is the evidence for the foundation.

**Before `mikoshi-app` first opens a disk,** in M3's first slice: let `App` take its client from `Disk`, so that no
mistake in the shell can send unfinished uploads to another service. The notes also need to say whose key they belong
to, by an id that isn't secret, once keys are stored (A4).

**Blockers:** none.

## State

- A new session is shown this file from the repository's main folder, so that folder has to stand at the newest record:
  `git checkout --detach origin/main` after each merge. Left on an M1 branch, it had told a session that M1 was under
  way.
- The workspace holds `native-sdk`, `mikoshi-domain`, `mikoshi-state`, and `mikoshi-fixture`. The proof's branch
  adds `native-markdown`, `native-components`, and a demonstration.
- The experiment's own Mikoshi runs with `mise run stack:up`; `mise run stack:status` says whether
  it is up now. The stack's gateway keys come from the clone's own fnox setup, which this laptop can
  decrypt, and its `secrets.json` holds only the development stack's passwords.
- `mise run look -- TARGET SCREEN` opens a target in a private session and captures it, with real
  input, input methods, and the accessibility tree. `scripts/look.sh` documents it.
- The foundation is our own client SDK, in layers, on egui. Five samples stay in `bakeoff/` as evidence for
  it: GPUI, egui, Iced, our own toolkit, and egui on Android.

## Read next

- [Milestones](milestones.md): what each one does and when it ends.
- [Frameworks](frameworks.md): the M1 screen, gate by gate.
- [Parity](parity.md): the features, their status, and evidence.
- [Decisions](decisions/): what is settled, and why. Start with
  [0001](decisions/0001-scope-and-licensing.md).
- [Journal](journal.md): what happened, newest first.
- [Questions](questions.md): what waits on Jaime, each with its default.
- [Reports](reports.md): each milestone's artifact, and how to make the next.
- [Costs](costs.md): time, agents, and interventions, for the report.
- [Factory](factory.md): the way of working, how it changed, and what the final report must show of it.
- [Layers](layers.md): the hierarchy every crate stands in, and what graduates where.
- [Hosts](hosts.md): what each host environment expects, and the open standards first.
- [Horizons](horizons.md): concepts out of this effort's scope, worth a follow-on.

## Local pieces

Git ignores `.agent/`. On a new machine, recreate it:

- `.agent/repos/capstone-mikoshi` at `ce3a365`, the parity baseline, and beside it
  `.agent/repos/capstone-data-intelligence`, whose tooling loads the demo tree. `mise trust` and
  `mise install` each, and the first one's `web/`.
- `.agent/private-patterns.txt`, one regular expression per private name, which
  `scripts/lint-private.sh` refuses. `.agent/private-allowed.txt`
  lists lines that match by chance. A new worktree needs a copy of both.
- `.agent/scratch/` for throwaway files, `.agent/tmp/` for `TMPDIR`, and `.agent/state/` for the
  stack's log and process id.
