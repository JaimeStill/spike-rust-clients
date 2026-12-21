# Tokens

The design of the native client's tokens, before M3's first slice builds them ([milestones](milestones.md)). Every
screen reads its colors, spaces, type, and motion from one resolved `Theme`; palettes, spaces, and fonts are open sets a
person extends with files. It starts from web-foundation 0.6.0, the version the web client uses, and is not a copy.

The numbers come from two scripts, and are made again by them:

- `python3 -I scripts/tokens/stock.py ~/architecture/web-foundation/src WEB/node_modules/@standards-lab/web-components/dist WEB/src`
  (WEB is `.agent/repos/capstone-mikoshi/web`; web-components 0.11.0's built CSS, which the client installs)
- `python3 -I scripts/tokens/palettes.py ~/architecture/web-foundation/src/profiles/color .agent/shots/tokens/palettes.png`

The second runs its known vectors and a planted fault first (`--selftest` runs only those). The swatch sheet, sources
beside the shipped palettes, is `.agent/shots/tokens/palettes.png`, with one full-size crop per palette beside it.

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

**Names mean one thing each.** The first draft used `text` for running text, a hue's text step, and the type scale;
`line` for dividers and widths; `edge` for a control's boundary, a hue's border, and a control's padding. Before 115
reads take the names: **ink** is always a color text is drawn in (neutral or a hue's); **size** is the type scale;
**rule** a divider; **outline** a control's boundary; **stroke** a hue's line; **width** a line's thickness;
**inset** a control's padding. `bg.*` are surfaces. The script uses the short keys (`raised` for `bg.raised`).

### Colors

Contrast is WCAG 2's ratio. *Read against* lists every surface the toolkit may put it on; the check is generated
from this table (`READ` and `APART` in the script) and tests every pair in it.

| token | web | use | read against | needs |
|---|---|---|---|--:|
| `bg` | `--bg` | the window, fields | – | – |
| `bg.raised` | `--bg-1` | dialogs, panels, code, the person's messages | – | – |
| `bg.control` | `--bg-2` | a button's surface | – | – |
| `bg.hover` | (none) | a control or row under the pointer; worked out: `bg.control` moved away from `bg` | seen apart from bg.control, bg, bg.raised | 0.035 OKLab |
| `bg.scrim` | 80% `--bg` | behind a modal dialog: `bg` at 80% opacity; nothing is read on it but the dialog | – | – |
| `rule` | `--border` | dividers, table lines; decoration only | – | – |
| `outline` | `--border-2` | a control's boundary, the scroll bar | bg, bg.raised | 3.0 |
| `ink` | `--fg` | running text, button labels | bg, raised, control, hover, every hue's tint | 4.5 |
| `muted` | `--fg-2` | second text, placeholders, list markers, struck text, a button's hint | bg, raised, control, hover, every tint | 4.5 |
| `faint` | `--fg-3` | disabled text only | bg, raised, control | 3.0 (ours: WCAG exempts it) |

**Hue scales.** Eight hues (red, orange, yellow, green, cyan, blue, purple, magenta), each five steps:

| step | use | read against | needs |
|---|---|---|--:|
| `H.tint` | a faint fill behind text: selection, search marks, tags, a tinted row | seen apart from bg and raised | 0.04 OKLab (0.07 from bg first) |
| `H.stroke` | the hue's lines and small marks: a border, status dots, icons, a progress bar | bg, raised | 3.0 |
| `H.solid` | a large fill that carries text: a filled button, a badge | – (its `on` is read on it) | – |
| `H.ink` | the hue as text: links, errors, labels | bg, raised, control, hover, its own tint | 4.5 |
| `H.on` | ink on `H.solid`: `bg`, or `ink` when that already reads on the stated solid | H.solid | 4.5 |

A solid that sits near `bg` (a light yellow under dark ink) is drawn with its `stroke` around it, so its shape holds
3:1. A solid control under the pointer is the solid moved 0.04 in OKLab lightness away from its `on`, and pressed
0.08, so its `on` only gains contrast; the toolkit works these out and no file states them. Hue names are read only
where the color is the content (a tag's color, a stage, a chart series).

**Roles**, set by the palette and defaulting as web-foundation's hooks do: `primary` blue, `accent` magenta,
`success` green, `warning` orange, `danger` red. Each is a hue's whole scale. The focus ring and caret read
`primary.ink`, selection `primary.tint`, links `primary.ink`, the filled button `primary.solid` and `primary.on`, a
refusal `danger.ink`, search marks `yellow.tint`. success and warning have no web reader through their hooks, but the
stage timeline and status badge read green and orange for exactly those meanings, so they stay.

Today's twelve native colors map: `background` bg, `text` ink, `muted` muted, `accent` primary.solid, `on_accent`
primary.on, `border` outline, `line` rule, `raised` bg.raised, `selection` primary.tint, `hover` bg.hover, `link`
primary.ink, `danger` danger.ink.

### Space, type, corners, widths, motion

The person's text size (`em`) replaces the web's `rem`. Two inputs follow the window, as the web's follow the
viewport: the fluid factor, 0 at 360 px wide to 1 at 1280 px, as `progress(min(100vi, 100svb*16/9), 22.5rem, 80rem)`.

| token | value (regular / compact) | readers | use |
|---|---|--:|---|
| `space.base` (stated) | 1 → 1.125 em / 0.75 → 0.875 em, fluid | – | what every step multiplies |
| `space.3xs` … `space.2xl` | ×0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4 | 59, 88, 29, 72, 15, 2, 1, 2 | padding, gaps |
| `size.xs`, `size.s`, `size.m` | 0.790, 0.889, 1 em | 5, 28, 5 | notes, labels, running text |
| `size.l` … `size.3xl` | 1.125^n → 1.2^n em, n = 1..4, fluid | 2, 2, 1, 1 | headings |
| `font.body`, `font.ui`, `font.code` | lists of families; mono: sans / mono / mono, sans: sans / sans / mono | 1, 20, 6 | reading, controls and headings, code |
| `leading.body`, `leading.ui`, `leading.heading` | 1.5, 1.25, 1.2 (code reads `leading.body`) | 2, 6, 1 | line heights |
| `weight.strong` (new) | 600 | 19 by hand | labels, headings, names |
| `radius.base` (stated) | 0.375 / 0.25 em | – | |
| `radius.s`, `radius.m`, `radius.full` | ×2/3, ×1, 9999 | 19, 6, 6 | controls, panels, pills |
| `width.thin`, `width.thick` | 1, 2 px (physical, × the display's scale) | 38, 15 | borders; the focus ring and heavy rules |
| `focus.offset` | 2 px | 1 (+13 via reach) | the ring's gap; `focus.reach` = width.thick + offset, worked out |
| `duration.quick` | 120 ms | 2 + 1 by hand | a color or an outline changing |
| `duration.move` | 200 ms | 3 | a box moving in or out |
| `duration.settle` (new) | 120 ms, Jaime tunes it in M5 | the settle rule | how long a control that appeared or changed refuses input; it fades in over the same time |
| `duration.loop` (new) | 1.6 s | 3 by hand | an in-progress pulse or ring |

`control.inset` and `control.height` are worked out in the toolkit from `space.3xs`, `width.thin` and the line
height, as the web works them out. Under reduced motion (the system's, or a setting) every duration but `settle` is 0
and loops stop; settle still refuses input for its time, without the fade.

## 3. Sets and files

**A set** is a named file of values that says which set it `extends` and states only what differs. It may hold
colors, space, type, motion, or all of them. The settings hold three names, a palette, a space, and a type, and each
takes its own family from the set it names, so one file can serve all three. Every chain ends at the built-in
`default` set, which states every stated token; a cycle or a chain deeper than 8 is an error.

```toml
# zen-warm.toml, in the person's data folder
format = 1                             # a newer major than the program reads: the file is refused, with a notice
extends = "zen"
roles = { accent = "purple" }

[light]
red = "#9c2f45"                        # a hue's solid; tint, stroke, ink, and on are worked out
blue = { solid = "#286486", ink = "#1d4f6b" }   # or any of its steps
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
| shared with the web | only for files that state every step: the worked-out steps need a contrast search, which CSS can't do (`contrast-color()` is not broadly shipped) | both read one schema at runtime: the web applies a resolved set to its CSS tokens, through the Rust resolver compiled to WebAssembly (A11), as a proposal |
| for a person | must learn which CSS is honored and which is silently a browser's | one documented table of names |

So the trial's condition, that web-foundation's files resolve as a browser does, would prove a sharing that the hue
scales break anyway. **I propose not running the trial**, and generating the web's CSS from the native files if web and
native are to share a source.

**The loader resolves and measures; it never authors** (decided by the lead). It keeps every stated value as stated,
works out only what a set leaves unstated (`bg.hover`, each tint, ink, stroke, and on, and an unstated neutral from
the set it extends), fitting each to the table in §2, and then runs the check. A failing pair is a warning that names
the set, the two tokens, and the ratio; the set is still used. Making a missing hue and turning near hues apart are
**authoring**: ours, done once by the script to write the shipped files, which then state the results, each marked
`# ours: made`, `turned`, or `contrast` beside the source's swatch name.

**One loader, three sources.** The shipped sets are TOML files compiled in (`include_str!`), read by the same parser
as any other. The catalog lists, in order of precedence: the person's data folder (`<data dir>/mikoshi/themes/*.toml`),
the system's (`$XDG_DATA_DIRS/mikoshi/themes` on Linux; none elsewhere), and the shipped. A name found in a higher
source shadows the lower, and the settings screen says where each comes from. The installation is never written.
Fonts are the same three sources: shipped fonts, the system's (fontdb), and font files in `<data dir>/mikoshi/fonts`;
a `font.*` list falls back family by family, then to the shipped fonts, then the system's.

**When a set is missing or damaged** the default stands in, the setting keeps its name for when the file returns, and
the settings screen and a one-line notice say which file and why. Within a readable file, a value of the wrong kind,
an unknown name, or a bad `extends` names its line and keeps the extended value. Files are untrusted: at most 64 KiB, 32
files a source, no crash on any bytes (a fuzz test). A changed file is read again while the program runs.

## 4. Palettes

**Resolving** (the loader's, `resolve()` in the script). Every color is 8-bit, in the search and in the check: a
candidate is rounded to what a file can state before it is measured, so resolving the shipped values again changes
nothing (the script checks this fixed point for all eight schemes: 0 values change). Lightness moves in OKLCH steps
of 0.002, holding hue and chroma; chroma is reduced by bisection only where the color leaves sRGB. In order:

1. `bg.hover`: `bg.control` moved away from `bg` until it stands 0.035 from `bg.control`, `bg`, and `bg.raised`.
2. `ink`: moved away from the surfaces until it holds 4.5 on bg, raised, control, and hover.
3. Each `H.solid`: its `on` is `bg`, and the solid moves away from `bg` until `bg` reads on it at 4.5, unless `ink`
   already reads on the stated solid.
4. Each `H.tint`, **before any ink is fitted to it**: `bg` mixed toward the solid in OKLab until it stands 0.07 from
   `bg` and 0.04 from `bg.raised`, so a selection shows on a panel too.
5. `ink` again and `muted`: moved until they hold 4.5 on every surface and every tint. `faint` and `outline` to theirs.
6. Each `H.ink`: the solid, moved until it holds 4.5 on every surface and its own tint. `H.stroke`: the softest color
   between `H.ink` and `bg` that still holds 3.0 on bg and raised. `H.on`: `ink` if it reads on the solid and `bg`
   doesn't, else `bg`.

**Authoring** (ours, `author()`): the source's colors seed `resolve()` instead of being stated, so a failing source
value is mended rather than warned about; then:

- **A missing hue** is two hue names on exactly the same color (equal hex, no tolerance). The color stays with the
  name whose place on the hue circle is nearer; the other is made from it, at its own place, with the same chroma and
  its lightness offset by how much lighter or darker that hue sits than its partner in the reference palettes, at least
  0.06. Places and offsets are measured in GitHub and Catppuccin, both schemes, whose eight hues all differ: red 18.6°,
  orange 47.0°, yellow 77.3°, green 144.2°, cyan 197.1°, blue 259.4°, purple 298.7°, magenta 343.1°; lightness against
  the palette's mean hue: red −0.041, orange +0.010, yellow +0.055, green +0.004, cyan +0.017, blue −0.051, purple
  −0.030, magenta +0.034.
- **Jaime's rule (2026-12-20), which replaces A10:** each hue reads as its name, and every tone holds to the standard of
  its theme. Yellow is yellow and orange is orange: each name has a band of hue angles, taken from well-made
  palettes, and distinctness comes from the bands, with the OKLab distance only as a backstop. Each theme has a
  character, the range of lightness and chroma its own hues and neutrals live in (Zen soft and muted, Catppuccin pastel,
  GitHub crisp), and every made or mended hue, and every worked-out step of it, stays inside that range: a contrast
  search moves lightness within the theme's range and not out of it. A source hue is mended only where it falls outside
  its name's band. Two checks join the others: a hue in its band, and a tone in its theme's range. Where contrast and
  character can't both hold, the check says so, and that palette goes to Jaime rather than being forced.
- **The lead's default, after seeing the cost below (2026-12-20, question A10):** a hue the source states is never
  turned. At 0.07, turning moved 34 hues, by up to 21°, and Catppuccin dark's red and Everforest dark's red read as
  pink: a palette loses what makes it itself, and Jaime asked for hues that are missing or identical to be mended, not
  for well-made ones to move. So turning applies to hues we make; a source's own pairs nearer than 0.07 are reported
  in the check as warnings, and its solids may still move in lightness for contrast. The rule as built below stays in
  the script for Jaime to compare.
- **Hues kept apart, as the script builds it:** every pair of hues at least **0.07** OKLab apart on
  `solid`, `ink`, and `stroke`, in both schemes. While the nearest pair is nearer, both are turned 3° apart and gain 2%
  chroma (chroma lost to the turn's gamut clip would otherwise pull them together again), and the scheme is resolved
  anew.

**Checking.** `check()` is generated from §2's tables: every listed pair, every hue, every tint, plus the hue
distances. The script also runs known vectors before anything else: white on black 21.0, `#767676` on white 4.54,
pure red on white 4.00, pure blue on black 2.44, OKLab of sRGB red (0.628, 0.225, 0.126), and 8-bit round trips. A
planted fault, red's and green's luminance weights swapped, fails them; the greys alone didn't see it.

**The four, authored** (`.agent/tmp-palettes.md` holds the full tables when the script is run with its output there):

| scheme | source as stated fails | ours | closest hues, source → shipped |
|---|--:|---|---|
| Zen light | 16 | yellow, purple made; orange, cyan, blue, magenta turned; outline, muted, faint | 0.000 → 0.071 |
| Zen dark | 24 | yellow, purple made; six turned; outline, muted, faint | 0.000 → 0.072 |
| Everforest light | 40 | purple made; orange, yellow, green turned; four solids darkened; outline, ink, muted, faint | 0.000 → 0.075 |
| Everforest dark | 34 | purple made; seven turned; outline, muted, faint | 0.000 → 0.070 |
| GitHub light | 11 | outline, muted | 0.078 → 0.078 |
| GitHub dark | 15 | red, orange, yellow turned; outline, muted, faint | 0.082 → 0.072 |
| Catppuccin light | 28 | red, orange, yellow turned; four solids darkened; outline, ink, muted, faint | 0.097 → 0.076 |
| Catppuccin dark | 16 | all eight turned; outline, muted, faint | 0.070 → 0.070 |

Every check passes on the 8-bit shipped values in all eight, and resolving them again changes none. **What 0.07
costs:** 34 hues turned, the largest by 21° (Everforest dark magenta), and Catppuccin dark's red by 15° toward pink.
Strokes all sit at 3.0 on bg, so they share lightness and differ only in hue and chroma: they are the nearest step in
five schemes. At 0.06 on the same three steps, 24 hues turn, at most 12°; 0.07 on solid and ink alone still turns 29,
at most 21°. Zen light's made yellow, which the review found reading as a second brown at 0.063, is now an ochre
apart from the orange.

The sheet `.agent/shots/tokens/palettes.png` shows each scheme's source beside its steps, each with the least contrast
where it is read, and the neutrals before and after; one crop per palette at full size is beside it
(`palettes-zen.png`, `-everforest`, `-github`, `-catppuccin`).

**Proposals for web-foundation** (read-only here): state roles in each profile; add the five steps per hue
(generated); mend `--border-2`, `--fg-2`, `--fg-3` as above; make Zen's and Everforest's missing hues; replace `--tint`
and the eight `color-mix()` strengths with tints; add a weight token; use `--duration-s` in `context-tree.ts`.

## 5. Owned, derived, kept (C14)

- **Owned:** each set file owns the values it states (shipped files in the program, a person's in their folder). The
  shared settings layer owns the three set names, the scheme, the text size, and reduced motion. The theme module owns
  the rules: §2's tables, the order of §4, the fluid range.
- **Derived:** one function, `Theme::resolve(catalog, settings, system scheme, window width)`, makes the typed `Theme`:
  the merged chain, the worked-out steps, roles, `bg.hover`, spaces and sizes in pixels, `focus.reach`,
  `control.height`, and the check's warnings. Components read its fields and never a setting or a file. It is
  read-only to all but `resolve`.
- **Kept:** the resolved `Theme`, since resolving searches contrast for some 60 colors (the script takes about 0.3 s a
  scheme in Python, authoring included; to measure in Rust). It is stale when a set file in its chain changes, when a
  setting or the system scheme changes, or when the window width moves the fluid factor by a visible step (a band of
  16 px). `Look::paint` becomes a hash of the resolved `Theme`, so a cache keyed on it changes with everything painted.
  The catalog keeps the list of found sets, stale when a source folder changes.

## 6. What the first slice builds, in order

1. **What decides first:** `resolve` and `check` in Rust, the four authored palettes and `default` as shipped TOML,
   and tests: the known vectors, the check on every shipped palette in both schemes, the fixed point, and a golden
   test against this script's output as a checked-in table of hex, compared exactly; after the port, Rust owns the
   ratios and distances, and the sheet is drawn from Rust's output, so Python isn't a second owner (C14).
2. `Theme::resolve` from settings, scheme, text size, and width; `Palette`, `Space`, `Letters` become names. Then
   components move from `Colors` to the names of §2.
3. The catalog: three sources, shadowing, `format`, fallback with its notice, warnings for a person's palette.
4. Spaces, sizes, and motion tokens replace the 21 `scaled(n)` literals; `duration.settle` feeds the settle rule.
5. Fonts as an open set, and reading a changed file while running, which may be a slice of their own.

Left for the slice from the review: a second distance test on colors simulated for color-vision deficiencies; the
time `resolve` takes in Rust, measured before it is kept; ship only tokens a native reader reads (`space.xl`,
`size.2xl`, `size.3xl`, and heading leading have one or two web readers each); a width change of 16 px doesn't re-key
what depends only on color; a test that the shipped files' source-marked values equal a checked-in snapshot of
web-foundation 0.6.0's, and the name map from web tokens to ours that the web needs to apply a set; and a note that tints of
different hues stand only 0.004 to 0.013 apart, so a tag isn't told by its tint alone.

Questions for Jaime, each with a default taken: drop the CSS trial (default: drop it, TOML); hues kept apart
(A10: 0.07, turning only hues we make); whether light palettes may darken their bright hues for
`solid` (default: yes, the bright source stays in `stroke` and `tint`).
