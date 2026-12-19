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
| egui | | | | | | Running |
| Iced | | | | | | Running |
| Freya | | | | | | Running |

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
