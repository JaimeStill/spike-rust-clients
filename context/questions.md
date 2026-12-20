# Questions for Jaime

Each has the default the work proceeds on. An answer moves to a decision record.

| # | Question | Default | Asked |
|---|----------|---------|-------|
| A2 | Will any client need Arabic, Hebrew, or other right-to-left text? egui can't lay it out | No | 2026-12-19 |
| A3 | Is there an Android phone to try a test app on, for typing, scrolling, and selecting? | No: the emulator only, and the record says so | 2026-12-19 |
| A4 | Where is the gateway key kept between runs? | The system's own store for secrets, one entry for each gateway address: the Secret Service on Linux, Keychain on macOS and iOS, Credential Manager on Windows, and a key of the Android Keystore that encrypts a file there. Where there is none, such as a Linux session without a Secret Service, the person types it at each start, and no file holds it. Nothing stores a key yet | 2026-12-20 |
| A6 | On a narrow screen, one header row (the title as a glyph, actions in a menu, search a button that opens a field), so a view gets about 80% of the height and not 55%? ([interface](interface.md), 23) | Yes, and the web's two rows are a variant for M5 | 2026-12-20 |
| A7 | Should search show how strong each match is, or drop weak ones? The service may not send a score, which would make it a capstone change ([interface](interface.md), 24) | Say "first 20" when the list is capped; show strength only if the service sends it, and propose the score to the capstone with what we measure | 2026-12-20 |
| A8 | Do sessions get names, from their first message or written by the model? ([interface](interface.md), 25) | The first message, cut to a line; a name written by the model costs a model turn, so it waits until Jaime says real model turns are free on the local stack | 2026-12-20 |
| A9 | Do a context's actions move into a labelled menu, in place of five glyphs? ([interface](interface.md), 26) | Yes, with each action's key shown beside it; the glyph row is a variant for M5 | 2026-12-20 |
| A10 | How far apart must a palette's hues be, and may a source's own hues be turned to get there? At 0.07 OKLab, turning moves 34 hues by up to 21°, and two reds read as pink ([tokens](tokens.md), §4) | 0.07 for hues we make, offset in lightness too; a source's own hues are never turned, and pairs nearer than 0.07 are warned of | 2026-12-20 |
| A12 | May a light palette darken its bright hues for the solid step, so text on it reads? | Yes: the bright source color stays in the stroke and tint steps | 2026-12-20 |

## Answered

- **A11, the form of token files** (2026-12-20): what matters is the schema of the token system, not the file's syntax,
  so TOML is fine. What Jaime meant by CSS: the web client should set its CSS tokens at runtime from the same kind of
  set, as the native client does, with no rebuild. So the schema is the contract, a set is applied at runtime on both
  sides, and the build-time generator is dropped. The shade arithmetic has one owner: the Rust resolver, free of any UI
  or platform code, so that it can compile to WebAssembly for the web (C14). The web side is a proposal for
  web-foundation, which is read-only here.
- **A5, the looser speed limits in [0002](decisions/0002-foundation.md)** (2026-12-20): accepted. What is sought is the
  best foundation to build from, and speed is worked on as we learn how to manage allocations and how our modules run.
- **A1, a Mac over SSH** (2026-12-19): there is none. macOS and iOS run on GitHub's runners only. Jaime
  may buy a Mac mini. Nothing waits for one. Record each thing the runners can't settle, so that the
  purchase can be judged by what it would add.
