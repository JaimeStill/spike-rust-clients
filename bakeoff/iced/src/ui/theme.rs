//! The colors, and the styles of Iced's own widgets.
use iced::theme::palette::Seed;
use iced::widget::{button as press, container, scrollable, text_editor, text_input};
use iced::{Background, Border, Color, Theme, color};

/// The colors our own widgets draw with.
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    /// Behind everything.
    pub background: Color,
    /// Text, and the focus outline.
    pub text: Color,
    /// Text that matters less.
    pub muted: Color,
    /// Buttons, and the selected row's bar.
    pub accent: Color,
    /// Text on a button.
    pub on_accent: Color,
    /// The edges of controls.
    pub border: Color,
    /// The lines between regions.
    pub line: Color,
    /// Behind code.
    pub code: Color,
    /// Behind selected text.
    pub selection: Color,
    /// Behind a selected row.
    pub row: Color,
    /// Links.
    pub link: Color,
    /// A refusal.
    pub danger: Color,
}

const LIGHT: Colors = Colors {
    background: color!(0xffffff),
    text: color!(0x16181d),
    muted: color!(0x59606b),
    accent: color!(0x2f4fc4),
    on_accent: color!(0xffffff),
    border: color!(0x757c88),
    line: color!(0xc9ced8),
    code: color!(0xf1f3f7),
    selection: color!(0x6b83da),
    row: color!(0xdfe6fb),
    link: color!(0x0b2a80),
    danger: color!(0xa62b2b),
};

const DARK: Colors = Colors {
    background: color!(0x1b1d22),
    text: color!(0xf0f2f6),
    muted: color!(0xa3a9b5),
    accent: color!(0x93abff),
    on_accent: color!(0x10131a),
    border: color!(0x848b99),
    line: color!(0x3a3e47),
    code: color!(0x121418),
    selection: color!(0x4a66bc),
    row: color!(0x2c3552),
    link: color!(0xc3d0ff),
    danger: color!(0xff9c94),
};

/// The theme Iced's own widgets take their colors from.
pub fn theme(dark: bool) -> Theme {
    let (name, colors) = if dark {
        ("dark", DARK)
    } else {
        ("light", LIGHT)
    };
    let seed = Seed {
        background: colors.background,
        text: colors.text,
        // Iced draws Markdown's links in it, and all else here has a style of its own.
        primary: colors.link,
        success: colors.accent,
        warning: colors.danger,
        danger: colors.danger,
    };
    Theme::custom(name, seed)
}

/// The colors of a theme made by [`theme`].
pub fn colors(theme: &Theme) -> Colors {
    if theme.palette().is_dark { DARK } else { LIGHT }
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The one to press.
    Primary,
    /// Any other.
    Plain,
}

/// A button's style.
pub fn button(kind: Kind) -> impl Fn(&Theme, press::Status) -> press::Style {
    move |theme, status| {
        let c = colors(theme);
        let active = matches!(status, press::Status::Hovered | press::Status::Pressed);
        let (fill, text) = match kind {
            Kind::Primary => (c.accent, c.on_accent),
            Kind::Plain if active => (c.row, c.text),
            Kind::Plain => (c.background, c.text),
        };
        press::Style {
            background: Some(fill.into()),
            text_color: text,
            border: Border {
                color: if kind == Kind::Primary {
                    c.accent
                } else {
                    c.border
                },
                width: 1.0,
                radius: 5.0.into(),
            },
            ..press::text(theme, press::Status::Active)
        }
    }
}

fn field_border(colors: Colors, focused: bool) -> Border {
    Border {
        color: if focused {
            colors.accent
        } else {
            colors.border
        },
        width: if focused { 2.0 } else { 1.0 },
        radius: 5.0.into(),
    }
}

/// The message field's style.
pub fn editor(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let c = colors(theme);
    text_editor::Style {
        background: c.background.into(),
        border: field_border(c, matches!(status, text_editor::Status::Focused { .. })),
        placeholder: c.muted,
        value: c.text,
        selection: c.selection,
    }
}

/// A one-line field's style.
pub fn input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let c = colors(theme);
    text_input::Style {
        background: c.background.into(),
        border: field_border(c, matches!(status, text_input::Status::Focused { .. })),
        placeholder: c.muted,
        value: c.text,
        selection: c.selection,
    }
}

/// A scroll bar that can be seen.
pub fn scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let c = colors(theme);
    let mut style = scrollable::default(theme, status);
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.scroller.background = Background::Color(c.border);
        rail.scroller.border = Border::default().rounded(4.0);
    }
    style
}

/// The block behind code.
pub fn code(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(c.code.into()),
        border: Border::default().rounded(5.0),
        ..container::Style::default()
    }
}

/// The dialog's panel.
pub fn panel(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::Style {
        background: Some(c.background.into()),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_shows_a_state_stands_out_and_text_stays_readable() {
        for c in [LIGHT, DARK] {
            let least = [
                ("focus outline", c.text, c.background, 3.0),
                ("field focus", c.accent, c.background, 3.0),
                ("field edge", c.border, c.background, 3.0),
                ("selection", c.selection, c.background, 3.0),
                ("selection in code", c.selection, c.code, 3.0),
                ("selected row's bar", c.accent, c.row, 3.0),
                ("selected text", c.text, c.selection, 4.5),
                ("selected link", c.link, c.selection, 3.0),
                ("link", c.link, c.background, 4.5),
                ("muted text", c.muted, c.row, 4.5),
                ("refusal", c.danger, c.background, 4.5),
                ("button", c.on_accent, c.accent, 4.5),
            ];
            for (name, front, back, ratio) in least {
                let found = front.relative_contrast(back);
                assert!(found >= ratio, "{name}: {found:.2}");
            }
        }
    }
}
