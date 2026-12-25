//! The theme: every color, space, size, corner, width, and duration a component draws with, by
//! the token names of `docs/tokens.md` §2.
//!
//! **Owns** nothing a person chose, and no value: the sets own those, and the settings own the
//! choice of them. **Derives** a [`Theme`] in one function, [`Theme::new`], from a resolved set
//! ([`native_tokens::Resolved`], which the catalog makes from the settings and the system's
//! scheme), the person's text size, and the window's width. The colors and the family stacks are copied as resolved;
//! spaces and sizes are worked out in pixels. **Keeps** nothing: a theme is cheap to make again
//! from a kept `Resolved`, and the caller that keeps one says what makes it stale.
//!
//! Components read a theme's fields and never a setting, a file, or a literal color, space, or
//! size; `tests/literals.rs` holds them to it. A measure of layout, such as how wide a pane is,
//! is no token (§1): it is stated in em and read through [`Theme::em`].

use native_surface::{Color, Family, Style, Weight};
use native_tokens::{Hue, Neutral, Palette, Resolved, Role, Scheme, Step};

/// One hue's scale, or a role's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scale {
    /// `H.tint`: a faint fill behind text, such as a selection.
    pub tint: Color,
    /// `H.stroke`: the hue's lines and small marks.
    pub stroke: Color,
    /// `H.solid`: a fill that carries text, such as a filled button.
    pub solid: Color,
    /// `H.ink`: the hue as running text, such as a link or a refusal.
    pub ink: Color,
    /// `H.ink.large`: the hue as large or bold text, never on a control.
    pub ink_large: Color,
    /// `H.on`: text on the solid.
    pub on: Color,
}

/// The surfaces, `bg.*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Surfaces {
    /// `bg`: the window, fields.
    pub base: Color,
    /// `bg.raised`: dialogs, panels, code, the person's messages.
    pub raised: Color,
    /// `bg.control`: a button's surface.
    pub control: Color,
    /// `bg.hover`: a control or row under the pointer.
    pub hover: Color,
    /// `bg.scrim`: behind a modal dialog, `bg` at 80% opacity.
    pub scrim: Color,
}

/// `space.*`, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spaces {
    /// `space.3xs`, a quarter of the base.
    pub xs3: f32,
    /// `space.2xs`, half.
    pub xs2: f32,
    /// `space.xs`, three quarters.
    pub xs: f32,
    /// `space.s`, the base.
    pub s: f32,
    /// `space.m`, one and a half.
    pub m: f32,
    /// `space.l`, twice.
    pub l: f32,
    /// `space.xl`, three times.
    pub xl: f32,
    /// `space.2xl`, four times.
    pub xl2: f32,
}

/// `size.*`, the type scale, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// `size.xs`: notes.
    pub xs: f32,
    /// `size.s`: labels, code.
    pub s: f32,
    /// `size.m`: running text, the person's text size.
    pub m: f32,
    /// `size.l`: a small heading.
    pub l: f32,
    /// `size.xl`.
    pub xl: f32,
    /// `size.2xl`.
    pub xl2: f32,
    /// `size.3xl`.
    pub xl3: f32,
}

/// `radius.*`, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// `radius.s`: controls.
    pub s: f32,
    /// `radius.m`: panels, dialogs.
    pub m: f32,
    /// `radius.full`: pills.
    pub full: f32,
}

/// `width.*`, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    /// `width.thin`: borders.
    pub thin: f32,
    /// `width.thick`: the focus ring, heavy rules.
    pub thick: f32,
}

/// `leading.*`, as a multiple of the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leading {
    /// Running text and code.
    pub body: f32,
    /// Controls.
    pub ui: f32,
    /// Headings.
    pub heading: f32,
}

/// `font.*`: the families text is drawn in, each a stack as the set states it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Families {
    /// `font.body`: reading, such as a message or a tree's rows.
    pub body: Family,
    /// `font.ui`: controls and headings, and every other text of the interface.
    pub ui: Family,
    /// `font.code`: code.
    pub code: Family,
}

/// `duration.*`, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Durations {
    /// `duration.quick`: a color or an outline changing.
    pub quick: f32,
    /// `duration.move`: a box moving in or out.
    pub moving: f32,
    /// `duration.settle`: how long a control that appeared refuses input.
    pub settle: f32,
    /// `duration.loop`: an in-progress pulse.
    pub cycle: f32,
}

/// How everything looks: every token, resolved. Made only by [`Theme::new`]; a copy changed by
/// hand draws, but is no theme a person can choose.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Light text on dark surfaces.
    pub dark: bool,
    /// The person's text size, in pixels: `size.m`, and the em every other length is counted in.
    pub text: f32,
    /// The surfaces.
    pub bg: Surfaces,
    /// `rule`: dividers, table lines.
    pub rule: Color,
    /// `outline`: a control's boundary, the scroll bar.
    pub outline: Color,
    /// `ink`: running text, button labels.
    pub ink: Color,
    /// `muted`: second text, placeholders, hints.
    pub muted: Color,
    /// `faint`: disabled text only.
    pub faint: Color,
    /// `primary`: what a person can act on; the focus ring, the caret, links, the filled button.
    pub primary: Scale,
    /// `accent`: what is current or in progress.
    pub accent: Scale,
    /// `success`.
    pub success: Scale,
    /// `warning`.
    pub warning: Scale,
    /// `danger`: what fails or destroys; a refusal.
    pub danger: Scale,
    /// Each hue's scale, in the order of [`Hue::ALL`]; read only where the color is the content.
    pub hues: [Scale; 8],
    /// What lies behind the letters that a search found, on a control: some of the yellow over what is there.
    pub mark: Color,
    /// Paper, as a page of a document is drawn on it elsewhere: its ground, and words on it. No set colors it, so that a page
    /// shows in the dark as it was made.
    pub paper: (Color, Color),
    /// The spaces.
    pub space: Spaces,
    /// The type scale.
    pub size: Sizes,
    /// Corners.
    pub radius: Radii,
    /// Line widths.
    pub width: Widths,
    /// `focus.offset`: the gap between a control and its ring.
    pub focus_offset: f32,
    /// `focus.reach`: how far the ring reaches past its control, `width.thick` and the offset.
    pub focus_reach: f32,
    /// Line heights.
    pub leading: Leading,
    /// `font.*`: the families.
    pub font: Families,
    /// `weight.strong`: labels, headings, names.
    pub strong: Weight,
    /// Durations.
    pub duration: Durations,
    /// The spaces as the set states them, which lengths are worked out from again.
    stated: native_tokens::Space,
    /// The window's width the lengths were worked out for.
    window: f32,
}

/// White, and a gray on it at 7 to 1.
const PAPER: (Color, Color) = (Color::new(255, 255, 255), Color::new(89, 89, 89));

/// The width at which the fluid factor is 0, and the one at which it is 1.
const FLUID: (f32, f32) = (360.0, 1280.0);

impl Theme {
    /// The text size that lengths are stated at, in pixels, such as [`Self::SPACE`]. What a person's text is unless they
    /// choose is the app's to say.
    pub const TEXT: f32 = 15.0;
    /// The largest text that everything still has room for, on the narrowest phone.
    pub const LARGEST: f32 = 24.0;
    /// `space.s` of the regular set, at the usual text size, in a wide window: what a list's
    /// [scale](Self::scale) counts from, so that spaces a list keeps per row follow the space set.
    pub const SPACE: f32 = Self::TEXT * 1.125;
    /// The smallest text a person can choose.
    pub const SMALLEST: f32 = 11.0;

    /// The theme of a resolved set, at a text size of `text` pixels, in a window `width` pixels
    /// wide. The one function that makes a theme.
    pub fn new(resolved: &Resolved, text: f32, width: f32) -> Self {
        let p = &resolved.palette;
        let bg = color(p.neutral(Neutral::Bg));
        let leading = resolved.letters.leading;
        let zero = Spaces {
            xs3: 0.0,
            xs2: 0.0,
            xs: 0.0,
            s: 0.0,
            m: 0.0,
            l: 0.0,
            xl: 0.0,
            xl2: 0.0,
        };
        let theme = Self {
            dark: p.scheme() == Scheme::Dark,
            text,
            bg: Surfaces {
                base: bg,
                raised: color(p.neutral(Neutral::Raised)),
                control: color(p.neutral(Neutral::Control)),
                hover: color(p.neutral(Neutral::Hover)),
                scrim: {
                    let [r, g, b, _] = bg.parts();
                    Color::rgba(r, g, b, 204)
                },
            },
            rule: color(p.neutral(Neutral::Rule)),
            outline: color(p.neutral(Neutral::Outline)),
            ink: color(p.neutral(Neutral::Ink)),
            muted: color(p.neutral(Neutral::Muted)),
            faint: color(p.neutral(Neutral::Faint)),
            primary: role(p, Role::Primary),
            accent: role(p, Role::Accent),
            success: role(p, Role::Success),
            warning: role(p, Role::Warning),
            danger: role(p, Role::Danger),
            hues: Hue::ALL.map(|hue| scale(p, hue)),
            mark: mark(p),
            paper: PAPER,
            space: zero,
            size: Sizes {
                xs: 0.0,
                s: 0.0,
                m: 0.0,
                l: 0.0,
                xl: 0.0,
                xl2: 0.0,
                xl3: 0.0,
            },
            radius: Radii {
                s: 0.0,
                m: 0.0,
                full: 0.0,
            },
            width: Widths {
                thin: 0.0,
                thick: 0.0,
            },
            focus_offset: 0.0,
            focus_reach: 0.0,
            leading: Leading {
                body: leading.body as f32,
                ui: leading.ui as f32,
                heading: leading.heading as f32,
            },
            font: Families {
                body: Family::stack(resolved.letters.body.iter().cloned()),
                ui: Family::stack(resolved.letters.ui.iter().cloned()),
                code: Family::stack(resolved.letters.code.iter().cloned()),
            },
            strong: Weight::new(resolved.letters.strong),
            duration: Durations {
                quick: 0.12,
                moving: 0.2,
                settle: 0.12,
                cycle: 1.6,
            },
            stated: resolved.space,
            window: width,
        };
        theme.sized(text, width)
    }

    /// The same theme with text of `text` pixels, every length worked out again.
    #[must_use]
    pub fn with_text(&self, text: f32) -> Self {
        self.clone().sized(text, self.window)
    }

    /// The same theme in a window `width` pixels wide, every length worked out again.
    #[must_use]
    pub fn with_width(&self, width: f32) -> Self {
        self.clone().sized(self.text, width)
    }

    /// The lengths, for text of `text` pixels in a window `width` wide.
    fn sized(self, text: f32, width: f32) -> Self {
        let fluid = ((width - FLUID.0) / (FLUID.1 - FLUID.0)).clamp(0.0, 1.0);
        let between = |[a, b]: [f64; 2]| (a + (b - a) * f64::from(fluid)) as f32;
        let base = between(self.stated.base) * text;
        let ratio = between([1.125, 1.2]);
        let radius = self.stated.radius as f32 * text;
        let thick = self.stated.thick as f32;
        let offset = 2.0;
        Self {
            text,
            window: width,
            space: Spaces {
                xs3: base * 0.25,
                xs2: base * 0.5,
                xs: base * 0.75,
                s: base,
                m: base * 1.5,
                l: base * 2.0,
                xl: base * 3.0,
                xl2: base * 4.0,
            },
            size: Sizes {
                xs: text * 0.790,
                s: text * 0.889,
                m: text,
                l: text * ratio,
                xl: text * ratio.powi(2),
                xl2: text * ratio.powi(3),
                xl3: text * ratio.powi(4),
            },
            radius: Radii {
                s: radius * 2.0 / 3.0,
                m: radius,
                full: 9999.0,
            },
            width: Widths {
                thin: self.stated.thin as f32,
                thick,
            },
            focus_offset: offset,
            focus_reach: thick + offset,
            ..self
        }
    }

    /// The scale of one hue.
    pub const fn hue(&self, hue: Hue) -> &Scale {
        &self.hues[hue as usize]
    }

    /// A measure of layout, stated in em: how wide a pane or a dialog is at most, which no token
    /// names (`docs/tokens.md` §1).
    pub fn em(&self, ems: f32) -> f32 {
        ems * self.text
    }

    /// The interface's text, at `size.m`, in `font.ui`: a control's name, a label, a list's row.
    pub fn words(&self, color: Color) -> Style {
        Style::new(self.size.m, color).in_family(self.font.ui.clone())
    }

    /// Text to read, at `size.m`, in `font.body`: a message, a tree's rows.
    pub fn reading(&self, color: Color) -> Style {
        Style::new(self.size.m, color).in_family(self.font.body.clone())
    }

    /// Text to read that is small, at `size.s`, in `font.body`: what stands beside or beneath what it is about.
    pub fn small(&self, color: Color) -> Style {
        let size = self.size.s;
        Style {
            size,
            line: (size * self.leading.body).round(),
            ..self.reading(color)
        }
    }

    /// Code, at `size.s`, in `font.code`.
    pub fn code(&self, color: Color) -> Style {
        Style::new(self.size.s.round(), color).in_family(self.font.code.clone())
    }

    /// A heading, at `size`, in `font.ui` and `weight.strong`.
    pub fn heading(&self, size: f32, color: Color) -> Style {
        let style = Style::new(size.round(), color).in_family(self.font.ui.clone());
        style.weighing(self.strong)
    }

    /// A control's own text, at `size.m`, in `font.ui` and its leading.
    pub fn control(&self, color: Color) -> Style {
        Style {
            line: (self.size.m * self.leading.ui).round(),
            ..self.words(color)
        }
    }

    /// The title of a view, a dialog, or a part of one, at `size`, in its own leading.
    pub fn title(&self, size: f32) -> Style {
        Style {
            line: (size.round() * self.leading.heading).round(),
            ..self.heading(size, self.ink)
        }
    }

    /// Text beside it that matters less: `size.s`, in `muted`, in `font.ui`.
    pub fn notes(&self) -> Style {
        Style::new(self.size.s.round(), self.muted).in_family(self.font.ui.clone())
    }

    /// What lengths and letters are multiplied by beside the usual, for what counts its own from [`Self::SPACE`].
    pub fn scale(&self) -> f32 {
        self.space.s / Self::SPACE
    }

    /// A hash of what letters are drawn in, beside their size, which the scale follows: a person can choose other
    /// families, whose fonts were there already.
    pub fn letters(&self) -> u64 {
        use std::hash::{Hash as _, Hasher as _};
        let mut hasher = std::hash::DefaultHasher::new();
        let leading = [self.leading.body, self.leading.ui, self.leading.heading];
        (&self.font, self.strong, leading.map(f32::to_bits)).hash(&mut hasher);
        hasher.finish()
    }

    /// A hash of every color the theme paints with, so that a cache of what was painted changes
    /// with each. Lengths change layout, which a list measures apart.
    pub fn paint(&self) -> u64 {
        use std::hash::{Hash as _, Hasher as _};
        let mut hasher = std::hash::DefaultHasher::new();
        (
            self.bg,
            self.rule,
            self.outline,
            self.ink,
            self.muted,
            self.faint,
        )
            .hash(&mut hasher);
        (
            self.primary,
            self.accent,
            self.success,
            self.warning,
            self.danger,
        )
            .hash(&mut hasher);
        self.hues.hash(&mut hasher);
        hasher.finish()
    }
}

fn color(c: native_tokens::Color) -> Color {
    let [r, g, b] = c.channels();
    Color::new(r, g, b)
}

fn scale_of(get: impl Fn(Step) -> native_tokens::Color) -> Scale {
    Scale {
        tint: color(get(Step::Tint)),
        stroke: color(get(Step::Stroke)),
        solid: color(get(Step::Solid)),
        ink: color(get(Step::Ink)),
        ink_large: color(get(Step::InkLarge)),
        on: color(get(Step::On)),
    }
}

fn scale(p: &Palette, hue: Hue) -> Scale {
    scale_of(|step| p.hue(hue, step))
}

fn role(p: &Palette, role: Role) -> Scale {
    scale_of(|step| p.role(role, step))
}

/// The most of the yellow that leaves what a control says in `ink` readable, up to the 30% that the web client covers a
/// control with. The hue's tint is made for the window's own ground, and is hardly seen on a control's.
fn mark(p: &Palette) -> Color {
    const LEAST: f64 = 4.5;
    let yellow = p.hue(Hue::Yellow, Step::Solid).channels();
    let ink = p.neutral(Neutral::Ink);
    let under = p.neutral(Neutral::Control).channels();
    let is_readable = |share: &u16| {
        let over = |at: usize| {
            let sum = u16::from(yellow[at]) * share + u16::from(under[at]) * (100 - share);
            u8::try_from(sum / 100).unwrap_or(u8::MAX)
        };
        let over = native_tokens::Color::rgb(over(0), over(1), over(2));
        // A little over, for what a backend rounds.
        over.contrast(ink) >= LEAST + 0.05
    };
    let share = (10..=30).rev().find(is_readable).unwrap_or(10);
    color(p.hue(Hue::Yellow, Step::Solid)).faded(f32::from(share) / 100.0)
}
