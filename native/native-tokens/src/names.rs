//! The names of the color tokens, as `docs/tokens.md` §2 gives them, and the two schemes.
//!
//! A name means one thing: `ink` is always a color text is drawn in, `stroke` a hue's line,
//! `outline` a control's boundary, `rule` a divider. A set file names neutrals by their short key
//! (`raised` for `bg.raised`), since TOML can't hold `bg` as both a color and a table.

use std::fmt;

/// Light or dark: each palette states both. It is light until the system says otherwise, as in a browser, which takes no
/// preference as light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// Dark text on light surfaces; searches move colors darker.
    #[default]
    Light,
    /// Light text on dark surfaces; searches move colors lighter.
    Dark,
}

impl Scheme {
    /// Which way lightness moves to gain contrast on the surfaces: +1 lighter, −1 darker.
    pub(crate) const fn away(self) -> i32 {
        match self {
            Self::Light => -1,
            Self::Dark => 1,
        }
    }
}

/// A color that is no hue's: the surfaces, the lines, and the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Neutral {
    /// `bg`: the window, fields.
    Bg,
    /// `bg.raised`: dialogs, panels, code.
    Raised,
    /// `bg.control`: a button's surface.
    Control,
    /// `bg.hover`: a control or row under the pointer; worked out unless stated.
    Hover,
    /// `rule`: dividers, table lines; decoration only.
    Rule,
    /// `outline`: a control's boundary, the scroll bar.
    Outline,
    /// `ink`: running text, button labels.
    Ink,
    /// `muted`: second text, placeholders, hints.
    Muted,
    /// `faint`: disabled text only.
    Faint,
}

impl Neutral {
    /// Every neutral, in the order the shipped files state them.
    pub const ALL: [Self; 9] = [
        Self::Bg,
        Self::Raised,
        Self::Control,
        Self::Hover,
        Self::Rule,
        Self::Outline,
        Self::Ink,
        Self::Muted,
        Self::Faint,
    ];

    /// Its name in §2: `bg.raised`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bg => "bg",
            Self::Raised => "bg.raised",
            Self::Control => "bg.control",
            Self::Hover => "bg.hover",
            Self::Rule => "rule",
            Self::Outline => "outline",
            Self::Ink => "ink",
            Self::Muted => "muted",
            Self::Faint => "faint",
        }
    }

    /// Its key in a set file: `raised`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Raised => "raised",
            Self::Control => "control",
            Self::Hover => "hover",
            other => other.name(),
        }
    }

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// One of the eight hues, named for its color and never for a meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hue {
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Cyan.
    Cyan,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
    /// Magenta.
    Magenta,
}

impl Hue {
    /// Every hue, around the circle from red.
    pub const ALL: [Self; 8] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Purple,
        Self::Magenta,
    ];

    /// Its name, which is also its key in a set file.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Cyan => "cyan",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Magenta => "magenta",
        }
    }

    /// The hue of this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|h| h.name() == name)
    }

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// One of a hue's five steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// A faint fill behind text: selection, search marks, tags.
    Tint,
    /// The hue's lines and small marks.
    Stroke,
    /// A large fill that carries text; the step a file states by the hue's name alone.
    Solid,
    /// The hue as running text: links, errors.
    Ink,
    /// The hue as large or bold text, read at 3:1: headings, labels; never on a control. A file
    /// names it in a hue's table with a quoted key, `"ink.large"`.
    InkLarge,
    /// Ink on the solid.
    On,
}

impl Step {
    /// Every step, from the faintest.
    pub const ALL: [Self; 6] = [
        Self::Tint,
        Self::Stroke,
        Self::Solid,
        Self::Ink,
        Self::InkLarge,
        Self::On,
    ];

    /// Its name, which is also its key in a hue's table in a set file.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tint => "tint",
            Self::Stroke => "stroke",
            Self::Solid => "solid",
            Self::Ink => "ink",
            Self::InkLarge => "ink.large",
            Self::On => "on",
        }
    }

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// What a color is for, set by the palette as a hue's whole scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// What a person can act on: the focus ring, links, the filled button. Blue by default.
    Primary,
    /// What is current, active, or in progress. Magenta by default.
    Accent,
    /// What went well. Green by default.
    Success,
    /// What needs care. Orange by default.
    Warning,
    /// What fails or destroys. Red by default.
    Danger,
}

impl Role {
    /// Every role.
    pub const ALL: [Self; 5] = [
        Self::Primary,
        Self::Accent,
        Self::Success,
        Self::Warning,
        Self::Danger,
    ];

    /// Its key in a set file's `roles`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Accent => "accent",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Danger => "danger",
        }
    }

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// Any color token of a resolved palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Token {
    /// A neutral.
    Neutral(Neutral),
    /// One step of a hue's scale.
    Hue(Hue, Step),
}

impl fmt::Display for Token {
    /// Its name in §2: `bg.raised`, `red.tint`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Neutral(n) => f.write_str(n.name()),
            Self::Hue(h, s) => write!(f, "{}.{}", h.name(), s.name()),
        }
    }
}
