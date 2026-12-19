# The framework screen

Facts for M1's rubric ([milestones](milestones.md)), gathered 2026-12-19 by one scout per two or
three frameworks. The decision goes in `decisions/0002`; this page only records evidence.

**Ran** means it was built or executed here. **Source** means read in code at the version named.
**Lead** marks what the lead session checked again. Nothing here has been tried with a real screen
reader or input method, or on macOS or Windows.

| Framework | Licenses | Three desktops | Accessibility tree | Input methods, selection | Focus, theming | Screened |
|---|---|---|---|---|---|---|
| GPUI, gpui-component | **Fails** `deny.toml`: three MPL-2.0 crates ([A2](questions.md)) | Pass | Pass, source | Pass, source | Pass, source | Yes |
| Makepad | Pass, if its git source is allowed | Source only; drew wrongly here | Source only | Partial, source | Pass, source | Yes |
| Xilem/Masonry | | | | | | Running |
| Dioxus Native (Blitz) | | | | | | Running |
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
  widest set of the two.
- **Cost to replace:** the highest of the two: its own script language, compiler, and platform layer.
