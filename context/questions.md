# Questions for Jaime

Each has the default the work proceeds on. An answer moves to a decision record.

| # | Question | Default | Asked |
|---|----------|---------|-------|

| A13 | Everforest light's filled buttons can't be both readable and in character: its text color is a mid grey, so no label holds 4.5 on a solid inside the theme's range. Darker labels than the theme has, solids deeper than the theme, or no filled colored buttons in that theme? ([tokens](tokens.md), §4) | Solids deeper than the theme, as body text already is by the middle way; a variant for M5 | 2026-12-20 |

## Answered

Answered by Jaime on 2026-12-20, each moving the work as it says:

- **Real AI answers and uploads on the local stack are free,** through the AI workstations (`~/architecture/ai-hosting`),
  as long as the queue doesn't overflow to Azure. The gateway falls back to Azure AI Foundry for the agent, vision, and
  audio rows while a row is out. So the client's tests send one request at a time, never in a loop or a benchmark, and
  a run stops when a reply shows it came through the overflow route.
- **A2, right-to-left text:** not needed. If it ever is, it's toolkit work: shaping and laying out such text in the
  backend, beneath our components.
- **A3:** no Android phone. The emulator only, and the record says what it can't show.
- **A4, the gateway key:** at development time, the fnox convention of `~/architecture`'s development secrets: this
  repository's own `fnox.toml`, encrypted to named recipients, handed by mise only to the tasks that need it. Where the
  running app keeps a person's key is the system's secret store, as before, since a person's machine has no fnox.
- **A6 to A9 and A12:** the defaults stand. A narrow screen has one header row; search says "first 20" when capped and
  shows strength only if the service sends a score; sessions are named from their first message; a context's actions
  are a labelled menu with their keys; a light palette may darken its bright hues, inside its theme's character.
- **A10 is replaced by Jaime's rule for palettes:** each hue reads as its name, and every tone holds to the theme's
  character. See [tokens](tokens.md) §4.
- **Light palettes whose hues can't be read as text in character** (Everforest and Catppuccin light): the middle way.
  A hue's text at 3:1 inside the theme's range where it is large or bold (headings, labels), and at 4.5 where people
  read running text and links, darkened as far as that needs. Jaime: "the palettes are already looking dramatically
  better."
- **B, an Apple developer account:** not now. The simulator is enough until M4.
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
