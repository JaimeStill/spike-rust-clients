# 0001: Scope, licensing, and evidence

Settled with Jaime during planning, December 2026.

- **Done** means full parity with the web client at `capstone-mikoshi` `ce3a365`, as its
  `docs/client.md` describes it. Views that are placeholders there are out of scope: the admin
  overlay, lineage, an analysis's versions, a context's activity, and chat usage.
- **Platforms:** Linux, macOS, and Windows are primary. Android and iOS are wanted but don't block
  completion.
- **Licenses:** permissive only, transitively, held by `deny.toml`. Slint is out. Replaced by
  [0003](0003-licenses.md), which also allows MPL-2.0, and LGPL kept apart from the app.
- **Test data:** writes go to a local stack only.
- **Hardware:** one Linux laptop. macOS, Windows, and iOS run on GitHub's runners, and Android in
  an emulator, so feel, real GPU behavior, and store signing stay unproven there. The report says
  so.
- **Webview shells are out:** they would re-host the web client and teach nothing about native
  architecture. One is built in M5 as a measurement, not as the client: the web client's presentation in a native shell,
  weighed against the egui client, so that the report can say whether owning the interface pays (Jaime, 2026-12-21;
  [milestones](../../context/milestones.md), "The interface stack, weighed").

## Done requires

1. Every row of `context/parity.md` passes on Linux against a real Mikoshi, with evidence. X4 may
   differ ([0004](0004-accessibility-scored.md)).
2. The same build passes its UI tests on macOS and Windows runners, and CI produces an
   installable artifact for each desktop OS.
3. Android runs in the emulator and iOS in the simulator, or a written finding says exactly what
   stops them.
4. A draft standard whose every rule links to code here that proves it.
5. A report: what worked, what failed, the costs, and a recommendation to adopt, revise, or drop.

## Rejected

- The core demo walk alone as the target: too little to prove an architecture.
- Copyleft or royalty-bearing UI frameworks. [0003](0003-licenses.md) now allows MPL-2.0.
