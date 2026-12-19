//! Text: fonts, shaping, line breaking, hit testing, and editing.
//!
//! Lengths are in logical units, and offsets in bytes of the text given. Colors are named by [`Ink`]
//! and looked up when painting, so a change of theme lays nothing out again. Rectangles and points
//! are `kurbo`'s, and painting goes through `imaging`'s painter, since the widget tree hands both out.

mod draw;
mod editor;
mod fonts;
mod paragraph;

pub use editor::{Editor, Step};
pub use fonts::Fonts;
pub use paragraph::{Line, Paragraph};

/// A color's place in the palette given when painting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ink(pub u8);

/// A typeface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    /// For reading.
    #[default]
    Text,
    /// For code, every letter as wide as the next.
    Code,
}

/// How letters look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The typeface.
    pub face: Face,
    /// The size of the letters.
    pub size: f32,
    /// The weight, where 400 is regular and 700 bold.
    pub weight: f32,
    /// Whether the letters lean.
    pub italic: bool,
    /// The color.
    pub ink: Ink,
    /// Whether a line runs under the letters.
    pub underline: bool,
    /// Whether a line runs through the letters.
    pub strike: bool,
    /// The height of a line, as a multiple of the size. Taken from the paragraph's own style.
    pub leading: f32,
}

impl Style {
    /// Upright, regular text.
    pub const fn new(size: f32, ink: Ink) -> Self {
        Self {
            face: Face::Text,
            size,
            weight: 400.0,
            italic: false,
            ink,
            underline: false,
            strike: false,
            leading: 1.5,
        }
    }
}
