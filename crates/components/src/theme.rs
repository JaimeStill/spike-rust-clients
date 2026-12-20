//! The colors, and the size that all others follow.

use native_toolkit::{Color, Look, Style};

/// The colors everything is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    /// Behind everything.
    pub background: Color,
    /// Text, and the outline around what has the keyboard.
    pub text: Color,
    /// Text that matters less.
    pub muted: Color,
    /// The button to press, and the caret.
    pub accent: Color,
    /// Text on that button.
    pub on_accent: Color,
    /// The edges of controls, and the scroll bar.
    pub border: Color,
    /// The lines of a table.
    pub line: Color,
    /// Behind code, quotes, and what the person wrote.
    pub raised: Color,
    /// Behind selected text.
    pub selection: Color,
    /// Behind a button or a row under the pointer.
    pub hover: Color,
    /// Links.
    pub link: Color,
    /// A refusal.
    pub danger: Color,
}

const LIGHT: Colors = Colors {
    background: Color::new(0xff, 0xff, 0xff),
    text: Color::new(0x16, 0x18, 0x1d),
    muted: Color::new(0x59, 0x60, 0x6b),
    accent: Color::new(0x2f, 0x4f, 0xc4),
    on_accent: Color::new(0xff, 0xff, 0xff),
    border: Color::new(0x75, 0x7c, 0x88),
    line: Color::new(0xc9, 0xce, 0xd8),
    raised: Color::new(0xf1, 0xf3, 0xf7),
    selection: Color::new(0x6b, 0x83, 0xda),
    hover: Color::new(0xdf, 0xe6, 0xfb),
    link: Color::new(0x0b, 0x2a, 0x80),
    danger: Color::new(0xa6, 0x2b, 0x2b),
};

const DARK: Colors = Colors {
    background: Color::new(0x1b, 0x1d, 0x22),
    text: Color::new(0xf0, 0xf2, 0xf6),
    muted: Color::new(0xa3, 0xa9, 0xb5),
    accent: Color::new(0x93, 0xab, 0xff),
    on_accent: Color::new(0x10, 0x13, 0x1a),
    border: Color::new(0x84, 0x8b, 0x99),
    line: Color::new(0x3a, 0x3e, 0x47),
    raised: Color::new(0x12, 0x14, 0x18),
    selection: Color::new(0x4a, 0x66, 0xbc),
    hover: Color::new(0x2c, 0x35, 0x52),
    link: Color::new(0xc3, 0xd0, 0xff),
    danger: Color::new(0xff, 0x9c, 0x94),
};

/// How everything looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Light on dark.
    pub dark: bool,
    /// Its colors.
    pub colors: Colors,
    /// The size of running text. Headings, code, and spaces follow it.
    pub text: f32,
}

impl Theme {
    const TEXT: f32 = 15.0;
    /// The largest text that everything still has room for, on the narrowest phone.
    pub const LARGEST: f32 = 24.0;

    /// The light theme, or the dark one, with text of the usual size.
    pub fn new(dark: bool) -> Self {
        Self {
            dark,
            colors: if dark { DARK } else { LIGHT },
            text: Self::TEXT,
        }
    }

    /// A length that grows with the text.
    pub fn scaled(&self, length: f32) -> f32 {
        length * self.text / Self::TEXT
    }

    /// Running text.
    pub fn words(&self, color: Color) -> Style {
        Style::new(self.text, color)
    }

    /// Text beside it that matters less.
    pub fn notes(&self) -> Style {
        Style::new(self.scaled(13.0).round(), self.colors.muted)
    }

    /// How a list of the theme's looks.
    pub fn look(&self, width: f32) -> Look {
        Look {
            width,
            scale: self.scaled(1.0),
            paint: u64::from(self.dark),
            bar: (self.colors.border, self.colors.text),
        }
    }
}
