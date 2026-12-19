# The framework screen

Facts for M1's rubric ([milestones](milestones.md)), gathered 2026-12-19 by one scout per two or
three frameworks. The decision goes in `decisions/0002`; this page only records evidence.

**Ran** means it was built or executed here. **Source** means read in code at the version named.
**Lead** marks what the lead session checked again. Nothing here has been tried with a real screen
reader or input method, or on macOS or Windows.

The first four were checked while `deny.toml` still refused MPL-2.0, so their notes name every crate
it rejected. [0003](decisions/0003-licenses.md) has since allowed that license, and the table follows
it.

| Framework | Licenses | Three desktops | Accessibility tree | Input methods, selection | Focus, theming | Screened |
|---|---|---|---|---|---|---|
| GPUI, gpui-component | Pass: three MPL-2.0 crates | Pass | Pass, source | Pass, source | Pass, source | Yes |
| Makepad | Pass, if its git source is allowed | Source only; drew wrongly here | Source only | Partial, source | Pass, source | Yes |
| Xilem/Masonry | Pass | Linux ran; others by CI | Pass, source | Partial: one widget at a time | Partial: no dialog or focus trap | Yes |
| Dioxus Native (Blitz) | Pass: 14 MPL-2.0 crates | Linux ran; others by CI | **Partial:** actions do nothing | Pass, source | Partial: no focus trap | Yes |
| egui | Pass, without its bundled fonts | Linux ran; others by CI | Pass, source | Partial: selection across Markdown unproven | Pass, source | Yes |
| Iced | Pass | Linux ran; others by CI | None | Partial: read-only selection unreleased | Partial: no focus trap | Yes |
| Freya | Pass for its crates; prebuilt Skia unchecked | Linux ran; others by CI | Pass, source | Partial: one block at a time | Partial: no focus trap found | Yes |

## Shortlist

Samples go to **GPUI**, **egui**, and **Iced**. GPUI and egui have no failed gate, a focus trap for
dialogs, and most of the components the parity matrix needs. Iced was first cut for having no
accessibility tree, and joined when [0004](decisions/0004-accessibility-scored.md) made that a scored
column. The three write a view in three different ways, which makes the comparison useful.

| Cut | Why |
|---|---|
| Dioxus Native | A screen reader can't activate anything, and it has no dialog or focus trap |
| Xilem | No dialog, focus trap, Markdown, or tree, so much of the app would be framework work |
| Makepad | Git only, drew wrongly here, and the highest cost to replace |
| Freya | An alpha on a beta `winit`, selection stops at each Markdown block, and its Skia is a prebuilt binary from one maintainer's fork |

If all three fail, Xilem and Freya come next. What the samples must settle first: egui's selection
across Markdown blocks and its look without bundled fonts; GPUI's pace of breaking changes, and
that it has no Android backend; and Iced's selectable Markdown, which exists only at the
repository's head, so its sample builds from git with a `deny.toml` of its own. Iced also needs a
virtual list, a tree, and a dialog written. All three need a try with a real input method.

## GPUI with gpui-component

`gpui-kit` 1.0.0, `gpui-component` 1.0.0, and `gpui` 0.3.0 from crates.io. Source read at
`zed-industries/gpui` `b3503fc` and `longbridge/gpui-component` `ac69073`.

- **Licenses (ran, lead):** `cargo deny --locked --all-features check` with this repository's
  `deny.toml` rejects exactly three crates, all MPL-2.0. No GPL or AGPL crate is reached.
  - `option-ext`, through `dirs`: in the Linux build by way of `zed-font-kit`, and again by way of
    `rust-embed`, a build-time macro.
  - `dwrote`, through `zed-font-kit`: Windows.
  - `cbindgen`, a build dependency of `gpui_platform_apple`: macOS and iOS, not shipped in the app.
- **Desktops:** Wayland and X11 backends, and CI on all three systems (source). A hello window drew
  correctly in headless `sway` (ran, lead saw the capture), with `WGPU_BACKEND=gl
  LIBGL_ALWAYS_SOFTWARE=1` because this machine has no software Vulkan driver.
- **Accessibility (source):** AccessKit on all three desktops, in the released version: 0.24.1
  there and 0.25.2 at the repository's head (lead). About 80 components set roles. No `aria_disabled`.
- **Input and selection (source):** `text-input-v3` preedit, commit, and cursor rectangle. The
  Markdown view is selectable by default, across blocks.
- **Focus and theming (source):** tab order, programmatic focus, a focus trap, JSON themes.
- **Mobile:** iOS is experimental, with simulator CI. Android has no backend.
- **Size (ran):** 52 MB release binary, unstripped, with the test driver; 236 to 270 MB resident on
  software rendering, which doesn't represent a GPU.
- **Health:** 537 crates. `gpui` went 14 months without a crates.io release before 0.3.0 on
  2026-12-09, and says releases can break. `gpui-component` releases about weekly, reached 1.0.0 on
  2026-12-14, and pins `gpui` exactly.
- **Tests (source):** simulated input, an offscreen renderer, and a driver for input and screenshots.
- **Components:** virtual lists, tree, streaming Markdown, dialogs, images. No PDF, audio, or video.

## Makepad

`makepad/makepad` `15cf31c3` (2026-12-02), widgets 2.0.0, from git. crates.io stopped at 1.0.0 in
May 2025.

- **Licenses (ran):** every crate is permissive. `deny.toml` would have to allow the git source.
- **Desktops:** its own backends for each system (source). Its CI is its own service, so builds on
  other systems weren't confirmed. Here the text-selection example drew only after Vulkan was
  disabled, and then with squeezed text and the right 30% of the window black (ran, lead saw the
  capture). The cause wasn't found.
- **Accessibility (source):** its own tree, not AccessKit, with an adapter per system. Which widgets
  fill it wasn't determined.
- **Input and selection (source):** `text-input-v3` preedit. Markdown selection is opt-in, unproven.
- **Focus and theming (source):** focus groups, a modal focus trap, light and dark themes.
- **Mobile (source):** Android and iOS backends in the main tree, with the on-screen keyboard.
- **Size (ran):** 47 MB release binary, unstripped; 339 MB resident on software rendering.
- **Health:** 118 crates. `main` arrives as large squashed drops: the latest is 597 files and 119,000
  added lines.
- **Tests (source):** a harness that drives the app through its accessibility tree.
- **Components:** virtual list, trees, streaming Markdown, dialogs, images, PDF, video, and audio: the
  widest set screened so far.
- **Cost to replace:** the highest of the two: its own script language, compiler, and platform layer.

## Xilem with Masonry

`xilem` 0.5.0 from crates.io (2026-12-03). Source read at `1d3c281` (2026-12-15).

- **Licenses (ran, lead):** `cargo deny --locked --all-features check` passes as `deny.toml` stands.
- **Desktops:** a small window drew correctly in headless `sway` (ran, lead saw the capture). CI
  checks and tests on all three systems (source). Whether that window used a GPU wasn't determined.
- **Accessibility (source):** AccessKit, always on, with roles on nearly every widget. No dialog role
  for a window yet.
- **Input and selection (source):** `winit`'s `text-input-v3`, with preedit and a candidate area.
  Read-only text can be selected within one widget; nothing shows selection across several, which a
  Markdown answer needs. Its documentation says copying isn't implemented, but the code copies on
  Ctrl+C (lead, source). An open issue says the clipboard fails on Wayland without XWayland.
- **Focus and theming (source):** Tab order and programmatic focus. No modal dialog or focus trap
  exists (lead searched). Default properties set the theme; switching it at run time is untested.
- **Mobile:** CI checks Android, with a crash reported in an example. No iOS.
- **Size (ran):** 26.7 MB release binary, 19.5 MB stripped; 422 MB peak resident, unexplained.
- **Health:** 323 crates. Releases come 5 to 14 months apart and break the API. Pre-1.0, and calls
  itself experimental.
- **Tests (source):** a harness with simulated input, accessibility, and CPU-rendered snapshots.
- **Components:** virtual list, scrolling, images. No Markdown, tree, dialog, PDF, audio, or video.

## Dioxus Native (Blitz)

`dioxus-native` 0.8.0-alpha.4 (2026-11-27) and 0.7.10, the stable release. Source read at Blitz
`f206288` (2026-12-18).

- **Licenses (ran, lead):** `deny.toml` rejects 14 crates in 0.8.0-alpha.4, all MPL-2.0: Stylo, the
  CSS engine, and its relatives. The scout counted 15 in 0.7.10. They ship in the app and can't be
  switched off.
- **Desktops:** a small window drew in headless `sway` on the CPU renderer, with no GPU workaround
  (ran, lead saw the capture). CI covers all three systems (source).
- **Accessibility (source):** an AccessKit tree from HTML roles, on by default. A screen reader's
  action requests are dropped: the handler is a `TODO` (lead). An open issue says buttons and links
  get no name from their text.
- **Input and selection (source):** preedit and commit, and selection of read-only text across
  elements.
- **Focus and theming (source):** Tab order, and themes in CSS. No modal `<dialog>` or focus trap. An
  open issue says Enter and Space activate nothing.
- **Mobile (source):** CI builds Android and iOS.
- **Size (ran):** 33.9 MB release binary, 24.4 MB stripped; 39 MB peak resident on the CPU renderer.
- **Health:** 485 crates. Very active, with a company behind it. 0.8 is an alpha.
- **Tests (source):** a test harness and offscreen rendering.
- **Components:** what HTML and CSS give, static Markdown, and images. No virtual list, tree, dialog,
  PDF, audio, or video.

## egui with eframe

`eframe` and `egui` 0.38.1 from crates.io (2026-12-15). Source read at `74e4dac`.

- **Licenses (ran, lead):** with default features, one rejection: `epaint_default_fonts`, which adds
  OFL-1.1 and Ubuntu-font-1.0. Without `default_fonts` it passes, and so does a set with
  `egui_commonmark`, `egui_ltreeview`, `egui_virtual_list`, and `egui_kittest`.
- **Desktops:** a small window drew in headless `sway` (ran, lead saw the capture), with the default
  fonts. CI covers Linux, Windows, and macOS (source).
- **Accessibility (source):** AccessKit, on by default, with roles that include dialogs and trees.
- **Input and selection (source):** preedit and a tracked candidate area, with several input method
  bugs open. Selection runs across labels; across `egui_commonmark`'s blocks it's unproven.
- **Focus and theming (source):** programmatic focus, dialogs that limit focus to themselves (lead),
  and styles that change at run time.
- **Mobile:** CI only checks that Android and iOS compile.
- **Size (ran):** 28.9 MB release binary; 236 MB resident.
- **Health:** 282 crates on Linux. A release every 6 to 10 weeks, and each breaks something.
- **Tests (source):** a first-party harness that drives the accessibility tree and takes snapshots.
- **Components:** first-party virtual rows, dialogs, and images; Markdown and a tree from third
  parties, both current. No PDF, audio, or video.

## Iced

`iced` 0.14.0 from crates.io (2025-12-07). Source read at `1778a67` (2026-12-11), 796 commits later.

- **Licenses (ran, lead):** 0.14.0 passes. The repository's head needs git forks of `winit` and
  `cosmic-text`, which `deny.toml` refuses as sources.
- **Desktops:** a small window drew in headless `sway` (ran, lead saw the capture). CI covers all
  three systems (source).
- **Accessibility:** none. The source at the head never mentions AccessKit (lead). One pull request
  is a draft, and another was closed unmerged.
- **Input and selection (source):** preedit works in the release. Selectable read-only text and
  Markdown exist only at the head.
- **Focus and theming (source):** focus operations and themes; a dialog's Tab handling is by hand.
- **Mobile:** a pull request for it was closed, and the maintainer declined the code.
- **Size (ran):** 22.3 MB release binary; 216 MB resident.
- **Health:** 244 crates on Linux. One release in 15 months.
- **Tests (source):** headless and end-to-end testing.
- **Components:** first-party Markdown and images. No virtual list, tree, or dialog.

## Freya

`freya` 0.6.0-alpha.5 from crates.io (2026-12-13). The stable release is 0.5.4. Source read at
`185d877`.

- **Licenses (ran, lead):** `deny.toml` rejects `libfuzzer-sys`, for NCSA, but only a fuzzing build
  compiles it. Limited to the three desktop targets, the check passes. It can't see inside the Skia
  binary the build downloads, whose bundled libraries weren't confirmed.
- **Desktops:** a small window drew in headless `sway` (ran, lead saw the capture). CI covers all
  three systems (source).
- **Accessibility (source):** AccessKit, on by default, with roles across its components.
- **Input and selection (source):** preedit. Each Markdown block selects on its own.
- **Focus and theming (source):** focus groups and run-time themes. No focus trap was found in its
  dialog.
- **Mobile:** CI builds Android, with the on-screen keyboard. iOS is an open pull request.
- **Size (ran):** 30.2 MB release binary; 165 MB resident.
- **Health:** 335 crates on Linux. Weekly alphas, and mostly one maintainer.
- **Tests (source):** an offscreen harness with simulated input.
- **Components:** first-party virtual lists, Markdown, dialogs, images, and video. No PDF. A tree
  wasn't looked for.
