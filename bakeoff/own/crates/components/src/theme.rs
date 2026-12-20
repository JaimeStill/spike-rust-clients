//! The colors, light and dark.

use own_text::Ink;
use peniko::Color;

/// A set of colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Whether light text stands on dark.
    pub dark: bool,
    /// Behind everything.
    pub page: Color,
    /// Behind what stands out from the page: code, buttons, and messages.
    pub raised: Color,
    /// Under a pressed or hovered control.
    pub pressed: Color,
    /// Lines between parts, where nothing depends on seeing them.
    pub line: Color,
    /// The edge of a field, which must be seen.
    pub edge: Color,
    /// The focus ring, the caret, and the main button.
    pub accent: Color,
    /// Behind selected text.
    pub selection: Color,
    /// Over the content while a dialog is open.
    pub veil: Color,
    inks: [Color; 11],
}

/// Reading text.
pub(crate) const TEXT: Ink = Ink(0);
/// Text of less weight.
pub(crate) const QUIET: Ink = Ink(1);
/// Links.
pub(crate) const LINK: Ink = Ink(2);
/// Text on the accent.
pub(crate) const ON_ACCENT: Ink = Ink(3);
/// Errors.
pub(crate) const ERROR: Ink = Ink(4);
/// The first of the colors in code, in the order of [`own_markdown::Token`].
pub(crate) const TOKENS: u8 = 5;

const fn rgb(hex: u32) -> Color {
    let [_, red, green, blue] = hex.to_be_bytes();
    Color::from_rgb8(red, green, blue)
}

impl Theme {
    /// Dark text on light.
    pub const LIGHT: Self = Self {
        dark: false,
        page: rgb(0xfcfcfb),
        raised: rgb(0xeeeeeb),
        pressed: rgb(0xdededa),
        line: rgb(0xd4d4cf),
        edge: rgb(0x84868c),
        accent: rgb(0x005caf),
        selection: rgb(0x1f6fc4),
        veil: Color::from_rgba8(20, 22, 26, 110),
        inks: [
            rgb(0x1f2124),
            rgb(0x5b5f66),
            rgb(0x005caf),
            rgb(0xffffff),
            rgb(0xb02020),
            rgb(0x7a2c9e),
            rgb(0x1a5fa8),
            rgb(0x1c6b34),
            rgb(0x5f636a),
            rgb(0x8a4600),
            rgb(0x0b6470),
        ],
    };

    /// Light text on dark.
    pub const DARK: Self = Self {
        dark: true,
        page: rgb(0x18191c),
        raised: rgb(0x2a2c31),
        pressed: rgb(0x3b3e45),
        line: rgb(0x42454c),
        edge: rgb(0x868a93),
        accent: rgb(0x7ab6ff),
        selection: rgb(0x7ab6ff),
        veil: Color::from_rgba8(0, 0, 0, 150),
        inks: [
            rgb(0xe4e5e7),
            rgb(0xa6aab2),
            rgb(0x8cc0ff),
            rgb(0x10151c),
            rgb(0xff9a90),
            rgb(0xd7a4f2),
            rgb(0x8fc3ff),
            rgb(0x93d6a0),
            rgb(0xa2a6ae),
            rgb(0xf0b57c),
            rgb(0x7fd4dd),
        ],
    };

    /// The color of an ink.
    pub fn ink(&self, ink: Ink) -> Color {
        let index = usize::from(ink.0);
        self.inks.get(index).copied().unwrap_or(self.inks[0])
    }

    /// The color of selected text, whatever it was before.
    pub fn selected(&self) -> Color {
        self.ink(ON_ACCENT)
    }

    /// The colors of all text that may stand on the page or on what is raised from it.
    pub fn text(&self) -> impl Iterator<Item = Color> + '_ {
        let on_accent = usize::from(ON_ACCENT.0);
        let inks = self.inks.iter().enumerate();
        inks.filter(move |(index, _)| *index != on_accent)
            .map(|(_, color)| *color)
    }
}
