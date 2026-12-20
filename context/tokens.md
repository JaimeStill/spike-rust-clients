# Tokens

The design of the native client's tokens, before M3's first slice builds them ([milestones](milestones.md)). Every
screen reads its colors, spaces, type, and motion from one resolved `Theme`; palettes, spaces, and fonts are open sets a
person extends with files. It starts from web-foundation 0.6.0, the version the web client uses, and is not a copy.

The numbers come from two scripts, and are made again by them:

- `python3 -I scripts/tokens/stock.py ~/architecture/web-foundation/src WEB/node_modules/@standards-lab/web-components/dist WEB/src`
  (WEB is `.agent/repos/capstone-mikoshi/web`; web-components 0.11.0's built CSS, which the client installs)
- `python3 -I scripts/tokens/palettes.py ~/architecture/web-foundation/src/profiles/color .agent/shots/tokens/palettes.png`

The swatch sheet, sources beside the mended palettes, is `.agent/shots/tokens/palettes.png`.

## 1. Stock

Reads of `var(--name)`, comments left out. *tokens* counts reads inside the token files themselves (one token made
from another); *readers* is the sum of the other three.

| token | tokens | foundation | components | web | readers |
|---|--:|--:|--:|--:|--:|
| `--bg` | 1 | 7 | 3 | 2 | 12 |
| `--bg-1` | 0 | 2 | 4 | 1 | 7 |
| `--bg-2` | 0 | 8 | 1 | 1 | 10 |
| `--border` | 0 | 8 | 13 | 12 | 33 |
| `--border-2` | 0 | 6 | 4 | 0 | 10 |
| `--fg` | 1 | 7 | 5 | 3 | 15 |
| `--fg-2` | 0 | 12 | 10 | 26 | **48** |
| `--fg-3` | 0 | 6 | 9 | 0 | 15 |
| `--red` / `--orange` / `--yellow` / `--green` | 0 | 1/1/2/2 | 11/4/0/5 | 7/0/0/0 | 19/5/2/7 |
| `--cyan` / `--blue` / `--purple` / `--magenta` | 0 | 1/9/1/4 | 0/2/0/9 | 1/4/0/1 | 2/15/1/14 |
| `--color-primary` / `-accent` / `-danger` (hooks) | 0 | 8/3/0 | 2/9/0 | 4/5/7 | 14/17/7 |
| `--color-success` / `-warning` (hooks) | 0 | 0 | 0 | 0 | **0** |
| `--space-3xs` / `2xs` / `xs` / `s` / `m` | 1/0/0/0/0 | 15/14/4/13/7 | 21/24/17/26/2 | 23/50/8/33/6 | 59/**88**/29/72/15 |
| `--space-l` / `xl` / `2xl` / `3xl` | 0 | 1/1/1/0 | 1/0/1/0 | 0 | 2/1/2/**0** |
| `--space-base` / `--space-fluid` | 9/2 | 0 | 0 | 0 | 0 (inputs) |
| `--text-xs` / `s` / `m` / `l` | 0 | 1/6/2/1 | 2/8/1/1 | 2/14/2/0 | 5/28/5/2 |
| `--text-xl` / `2xl` / `3xl` / `4xl` | 0 | 1/1/1/0 | 0 | 1/0/0/0 | 2/1/1/**0** |
| `--type-fluid` | 5 | 0 | 0 | 0 | 0 (input) |
| `--font-body` / `heading` / `ui` / `code` | 1/0/0/0 | 1/1/5/3 | 0/0/13/3 | 0/0/1/0 | 1/1/19/6 |
| `--leading-body` / `heading` / `ui` / `code` | 1/0/0/0 | 1/1/3/1 | 0/0/2/0 | 0/0/1/0 | 1/1/6/1 |
| `--radius-sm` / `md` / `lg` / `full` | 0 | 6/2/0/0 | 5/4/0/5 | 8/0/0/1 | 19/6/**0**/6 |
| `--radius-base` | 3 | 0 | 0 | 0 | 0 (input) |
| `--line-s` / `--line-m` | 1/1 | 10/3 | 15/6 | 13/6 | 38/15 |
| `--control-edge` / `--control-block-size` | 1/0 | 0/1 | 2/2 | 0/0 | 2/3 |
| `--focus-offset` / `--focus-reach` | 1/0 | 1/3 | 0/8 | 0/2 | 1/13 |
| `--tint` | 0 | 0 | 0 | 1 | 1 |
| `--duration-s` / `--duration-m` | 0 | 0 | 2/3 | 0 | 2/3 |

58 names are declared (the milestone's 60 counted two hooks). Five are inputs that only other tokens read. Read but
declared elsewhere: `--page-gutter` 6, `--font-mono` 4 (the web client's own, undeclared: it falls back),
`--button-color` 3, `--kbd-color` 2, `--drawer-from` 2, `--code-color` 1, `--table-stripe` 1, `--min-rows` 1.

**Mixed by hand for want of a token** (foundation rules / components / web client):

- `color-mix()` 5/2/2, at eight strengths: selection 30% of primary, `mark` 30% of yellow, a backdrop 80% of `--bg`,
  a variant button's hover 15%, a table stripe 50% of `--bg-2` into `--bg`, the timeline 12% of accent, the dropzone
  10% of primary, the waterfall 60% of primary. Only one reads `--tint`. Each wants a hue's faint fill.
- Hover has no token: buttons and fields borrow `--border` as a fill and the primary hue as an edge.
- No palette sets a role: the five hooks fall back to fixed hues, so a palette can't say which color means danger.
- `font-weight: 600` (or `bold`) 3/10/6 times, no token. Durations by hand: `rotate 0.1s` in the web's
  `context-tree.ts`, and the loops `1.4s`, `1.6s`, `1.6s`. Lengths in px/rem/em 7/12/10, mostly 1px clips and layout
  measures (`24rem`, `40rem`, `56rem`), which are layout and stay out of tokens.

**The native side today** (`crates/components/src/theme.rs`): twelve colors, light and dark, fixed in code, read 115
times (`text` 27, `background` 14, `accent` 14, `muted` 12, `border` 10, `selection` 7, `line` 7, `hover` 6, `raised`
5, `danger` 5, `on_accent` 4, `link` 4). Every space and size is a literal through `theme.scaled(n)`, 16 different
numbers in 21 places. `Look::paint` is `dark as u64`. No setting reaches it.

## 2. The core set

Three levels, each naming only the one above it (milestones): **stated** values in a set's file; **roles**, what a
color is for; and a component's own, which this document leaves to the components. A token without a reader is gone:
`--space-3xl`, `--text-4xl`, `--radius-lg`, `--tint`, and the `--font-heading`/`--font-ui` split (equal in both
profiles).

### Colors

Contrast is WCAG 2's ratio. *Read against* is every surface the toolkit may put it on; the loader measures each pair.

| token | web | use | read against | needs |
|---|---|---|---|--:|
| `base` | `--bg` | the window, fields | – | – |
| `raised` | `--bg-1` | dialogs, panels, code, the person's messages | – | – |
| `control` | `--bg-2` | a button's surface | – | – |
| `hover` | (none) | a control or row under the pointer; derived: `control` moved toward `text` by 0.035 OKLab | – | – |
| `line` | `--border` | dividers, table lines; decoration only | – | – |
| `edge` | `--border-2` | a control's boundary, the scroll bar | base, raised | 3.0 |
| `text` | `--fg` | running text | base, raised, control, hover, any fill | 4.5 |
| `muted` | `--fg-2` | second text, placeholders, notes | base, raised | 4.5 |
| `faint` | `--fg-3` | disabled text only | base, raised | 3.0 (ours: WCAG exempts it) |

**Hue scales.** Eight hues (red, orange, yellow, green, cyan, blue, purple, magenta), each five steps:

| step | use | read against | needs |
|---|---|---|--:|
| `fill` | a faint fill behind text: selection, search marks, tags, a tinted row | `text` and the hue's `text` on it | 4.5 |
| `edge` | lines and small marks in the hue: a hue's border, status dots, icons, a progress bar | base | 3.0 |
| `solid` | a large fill that carries text: a filled button, a badge | its `on` on it | 4.5 |
| `text` | the hue as text: links, errors, labels | base, raised | 4.5 |
| `on` | text on `solid`: the palette's `base`, or its `text` when that already reads on the stated solid | solid | 4.5 |

A solid that sits near `base` (a light yellow under dark text) is drawn with its `edge` around it, so its shape holds
3:1. Hue names are read only where the color is the content (a tag's color, a stage, a chart series).

**Roles**, set by the palette and defaulting as web-foundation's hooks do: `primary` blue, `accent` magenta, `success`
green, `warning` orange, `danger` red. Each is a hue's whole scale. Everything else reads a role: the focus ring and
caret `primary.text`, selection `primary.fill`, links `primary.text`, the filled button `primary.solid` and
`primary.on`, a refusal `danger.text`, search marks `yellow.fill`. success and warning have no web reader through
their hooks, but the stage timeline and status badge read green and orange for exactly those meanings, so they stay.

Today's twelve native colors all map: `background` base, `text` text, `muted` muted, `accent` primary.solid,
`on_accent` primary.on, `border` edge, `line` line, `raised` raised, `selection` primary.fill, `hover` hover, `link`
primary.text, `danger` danger.text.

### Space, type, corners, lines, motion

The person's text size (`em`) replaces the web's `rem`. Two inputs follow the window, as the web's follow the
viewport: the fluid factor, 0 at 360 px wide to 1 at 1280 px, as `progress(min(100vi, 100svb*16/9), 22.5rem, 80rem)`.

| token | value (regular / compact) | readers | use |
|---|---|--:|---|
| `space.base` (stated) | 1 → 1.125 em / 0.75 → 0.875 em, fluid | – | what every step multiplies |
| `space.3xs` … `space.2xl` | ×0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4 | 59, 88, 29, 72, 15, 2, 1, 2 | padding, gaps |
| `text.xs`, `text.s`, `text.m` | 0.790, 0.889, 1 em | 5, 28, 5 | notes, labels, running text |
| `text.l` … `text.3xl` | 1.125^n → 1.2^n em, n = 1..4, fluid | 2, 2, 1, 1 | headings |
| `font.text`, `font.ui`, `font.code` | lists of families; mono: sans / mono / mono, sans: sans / sans / mono | 1, 20, 6 | reading, controls and headings, code |
| `leading.text`, `leading.ui`, `leading.heading` | 1.5, 1.25, 1.2 (code reads `leading.text`) | 2, 6, 1 | line heights |
| `weight.strong` (new) | 600 | 19 by hand | labels, headings, names |
| `radius.base` (stated) | 0.375 / 0.25 em | – | |
| `radius.s`, `radius.m`, `radius.full` | ×2/3, ×1, 9999 | 19, 6, 6 | controls, panels, pills |
| `line.s`, `line.m` | 1, 2 px (physical, × the display's scale) | 38, 15 | borders; focus ring and heavy rules |
| `focus.offset` | 2 px | 1 (+13 via reach) | the ring's gap; `focus.reach` = line.m + offset, derived |
| `motion.quick` | 120 ms | 2 + 1 by hand | a color or an edge changing |
| `motion.move` | 200 ms | 3 | a box moving in or out |
| `motion.settle` (new) | 120 ms, Jaime tunes it in M5 | the settle rule | how long a control that appeared or changed refuses input; it fades in over the same time |
| `motion.loop` (new) | 1.6 s | 3 by hand | an in-progress pulse or ring |

`control.edge` and `control.height` are derived in the toolkit from `space.3xs`, `line.s` and the line height, as the
web derives them. Under reduced motion (the system's, or a setting) every duration but `settle` is 0 and loops stop;
settle still refuses input for its time, without the fade.

## 3. Sets and files

**A set** is a named file of values that says which set it `extends` and states only what differs. It may hold
colors, space, type, motion, or all of them. The settings hold three names, a palette, a space, and a type, and each
takes its own family from the set it names, so one file can serve all three. Every chain ends at the built-in
`default` set, which states every token; a cycle or a chain deeper than 8 is an error.

```toml
# zen-warm.toml, in the person's data folder
extends = "zen"
roles = { accent = "purple" }

[light]
red = "#9c2f45"                       # a hue's solid; the other four steps are worked out
blue = { solid = "#286486", text = "#1d4f6b" }   # or any of its steps
muted = "#555555"

[dark]
red = "#e07383"

[space]
base = [1.0, 1.125]                    # em, at 360 and 1280 px
```

**Plain TOML, not CSS** (the trial in the milestone). What each costs:

| | CSS custom properties, cssparser 0.38 | TOML, the `toml` crate (already in the lock through egui_kittest) |
|---|---|---|
| ours | selector subset, `@layer`/`@import`, `var()` with fallbacks and cycles, `light-dark()`, `calc()` over rem/px/%/vi/svb/lh, `min()`, `progress()`, hex/rgb/oklch/`color-mix()`, line numbers: about 550–650 lines, at the limit before `extends` | serde types, colors as hex or `oklch()`, `extends` merging, spans for errors: about 250 lines |
| `extends` | no meaning in CSS: a browser layers every profile over the root's, so a file that says it extends Everforest would differ between web and native | a field |
| shared with the web | only for files that state every step: the derived steps need contrast search, which CSS can't do (`contrast-color()` is not broadly shipped) | one-way: a generator writes web-foundation's profile CSS from the TOML, about 80 lines, as a proposal |
| for a person | must learn which CSS is honored and which is silently a browser's | one documented table of names |

So the trial's condition, that web-foundation's files resolve as a browser does, would prove a sharing that the hue
scales break anyway. **I propose not running the trial**, and generating the web's CSS from the native files if web and
native are to share a source.

**One loader, three sources.** The shipped sets are TOML files compiled in (`include_str!`), read by the same parser
as any other. The catalog lists, in order of precedence: the person's data folder (`<data dir>/mikoshi/themes/*.toml`),
the system's (`$XDG_DATA_DIRS/mikoshi/themes` on Linux; none elsewhere), and the shipped. A name found in a higher
source shadows the lower, and the settings screen says where each comes from. The installation is never written.
Fonts are the same three sources: shipped fonts, the system's (fontdb), and font files in `<data dir>/mikoshi/fonts`;
a `font.*` list falls back family by family, then to the shipped fonts, then the system's.

**When a set is missing or damaged** the default stands in, the setting keeps its name for when the file returns, and
the settings screen and a one-line notice say which file and why. Within a readable file, a value of the wrong kind,
an unknown name, or a bad `extends` names its line and keeps the extended value. Files are untrusted: at most 64 KiB, 32
files a source, no crash on any bytes (a fuzz test). A person's palette is measured as the shipped ones are, and each
failing pair is listed as a warning, never a refusal. A changed file is read again while the program runs.

## 4. Palettes

A palette states, for each scheme, its neutrals and one color for each hue, taken as that hue's `solid`; it may state
any other step. The rest is worked out, in OKLCH, holding the hue's angle and chroma and moving only lightness:

1. Neutrals: `text`, `muted`, `faint`, and `edge` move away from the surfaces until they hold the table's ratios.
   Surfaces are never moved. `hover` is made from `control` and `text`.
2. `solid`: its `on` is `base`, and the solid moves away from `base` until `base` reads on it at 4.5, unless `text`
   already reads on the stated solid. `text`: the solid, moved until it holds 4.5 on base and raised. `edge`: the
   softest color between `text` and `base` that still holds 3.0. `fill`: `solid` mixed into `base` until it stands 0.07
   OKLab away, backed off until `text` and the hue's text hold 4.5 on it.
3. **Hues kept apart:** the test measures every pair of hues in a palette, on `solid` and on `text`, in both schemes,
   and fails under **0.06** OKLab. While a pair is nearer, both are turned 3° apart on the hue circle.
4. **A missing hue** (two names on one source color) is made: the source color stays with the name whose place on the
   hue circle is nearer, and the other gets the palette's median lightness and chroma at its own place. Each hue's
   place is the mean OKLCH angle in GitHub and Catppuccin, whose eight hues all differ: red 19°, orange 47°, yellow
   77°, green 144°, cyan 197°, blue 259°, purple 299°, magenta 343°.

Every value the steps change is **ours**, and the shipped file marks it so in a comment (`# ours: made`, `moved`, or
`contrast`), beside the source's swatch name.

**The four, mended** (full tables from the script; the sheet shows each step with its ratio):

| palette | source's own faults | ours | closest hues, source → mended |
|---|---|---|---|
| Zen light | yellow = orange, purple = magenta; edge 2.5, faint 2.9 | yellow, purple made; cyan, blue moved; edge 3.3, faint 3.3 | 0.000 → 0.060 |
| Zen dark | the same pairs; cyan/blue 0.052; edge 2.8 | yellow, purple made; orange, cyan, blue, magenta moved; edge, faint 3.3 | 0.000 → 0.065 |
| Everforest light | purple = magenta; hues 2.1–3.1; edge 1.7; muted 3.1; faint 2.6 | purple made; seven solids darkened to 4.5; edge 3.2, muted 4.8, faint 3.2 | 0.000 → 0.073 |
| Everforest dark | purple = magenta; green/cyan 0.045; edge 2.0 | purple made; red, orange, green, cyan, blue moved; edge 3.5 | 0.000 → 0.063 |
| GitHub light | edge 1.5 | edge 3.2 | 0.078 → 0.078 |
| GitHub dark | edge 1.6 | edge 3.3 | 0.082 → 0.082 |
| Catppuccin light | orange, yellow, magenta 2.3–2.6; green, cyan 3.0–3.3; edge 2.3; muted 4.4; faint 2.8 | six solids darkened to hold text on raised (bg-1 is dark here); edge 4.1, muted 6.2, faint 4.1 | 0.097 → 0.067 |
| Catppuccin dark | edge 3.4 on base but not on raised | edge 3.9 | 0.070 → 0.070 |

After mending, every check passes in all eight: the script's `check()` prints "Failures after mending: none". The
checks are the ones the native loader runs on every palette: the table's ratios for neutrals and steps, and 0.06 apart.

What the sheet shows, and what is worth Jaime's eye: GitHub and Catppuccin dark are untouched but for their edge.
Light schemes darken their bright hues into the deeper tones GitHub light already uses, and keep the bright source in
`edge` and `fill`. Everforest dark moves five hues a few degrees each to clear 0.06; the threshold is the lever, and
at 0.05 it would move only green and cyan. Not checked: color-vision deficiencies; that is a second distance test,
on simulated colors, worth adding once the first is in.

**Proposals for web-foundation** (read-only here): state roles in each profile; add the five steps per hue
(generated); mend `--border-2`, `--fg-2`, `--fg-3` as above; make Zen's and Everforest's missing hues; replace `--tint`
and the eight `color-mix()` strengths with `fill`; add a weight token; use `--duration-s` in `context-tree.ts`.

## 5. Owned, derived, kept (C14)

- **Owned:** each set file owns the values it states (shipped files in the program, a person's in their folder). The
  shared settings layer owns the three set names, the scheme, the text size, and reduced motion. The theme module owns
  the rules: the ratios, the derivation, 0.06, the fluid range.
- **Derived:** one function, `Theme::resolve(catalog, settings, system scheme, window width)`, makes the typed `Theme`:
  the merged chain, the worked-out steps, roles, `hover`, spaces and text sizes in pixels, `focus.reach`,
  `control.height`. Components read its fields and never a setting or a file. It is read-only to all but `resolve`.
- **Kept:** the resolved `Theme`, since resolving every frame would search contrast for 40 steps. It is stale when a
  set file in its chain changes, when a setting or the system scheme changes, or when the window width moves the fluid
  factor by a visible step (a band of 16 px). `Look::paint` becomes a hash of the resolved `Theme`, so a cache keyed on
  it changes with everything painted. The catalog keeps the list of found sets, stale when a source folder changes.

## 6. What the first slice builds, in order

1. **What decides first:** the resolver in Rust, the four mended palettes and `default` as shipped TOML, and one test
   that checks every shipped palette's ratios and distances in both schemes, plus a golden test against this script's
   output, so that the port and the script can't drift. Components move from `Colors` to roles and hue scales.
2. `Theme::resolve` from settings, scheme, text size, and width; `Palette`, `Space`, `Letters` become names.
3. The catalog: three sources, shadowing, fallback with its notice, warnings for a person's palette.
4. Spaces, sizes, and motion tokens replace the 21 `scaled(n)` literals; `motion.settle` feeds the settle rule.
5. Fonts as an open set, and reading a changed file while running, which may be a slice of their own.

Questions for Jaime, each with a default taken: whether to drop the CSS trial (default: drop it, TOML); whether 0.06
is the right distance (default: 0.06); whether light palettes may darken their bright hues for `solid` (default: yes,
the bright source stays in `edge` and `fill`).
