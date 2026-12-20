//! The colors, and the size that all others follow.

use crate::{button, fonts};
use eframe::egui::{self, Color32, Context, CornerRadius, FontId, Stroke, TextStyle, vec2};

/// The colors everything is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    /// Behind everything.
    pub background: Color32,
    /// Text, and the outline around what has the keyboard.
    pub text: Color32,
    /// Text that matters less.
    pub muted: Color32,
    /// The button to press, and the caret.
    pub accent: Color32,
    /// Text on that button.
    pub on_accent: Color32,
    /// The edges of controls, and the scroll bar.
    pub border: Color32,
    /// The lines of a table.
    pub line: Color32,
    /// Behind code, quotes, and what the person wrote.
    pub raised: Color32,
    /// Behind selected text.
    pub selection: Color32,
    /// Behind a button under the pointer.
    pub hover: Color32,
    /// Links.
    pub link: Color32,
    /// A refusal.
    pub danger: Color32,
}

const LIGHT: Colors = Colors {
    background: Color32::from_rgb(0xff, 0xff, 0xff),
    text: Color32::from_rgb(0x16, 0x18, 0x1d),
    muted: Color32::from_rgb(0x59, 0x60, 0x6b),
    accent: Color32::from_rgb(0x2f, 0x4f, 0xc4),
    on_accent: Color32::from_rgb(0xff, 0xff, 0xff),
    border: Color32::from_rgb(0x75, 0x7c, 0x88),
    line: Color32::from_rgb(0xc9, 0xce, 0xd8),
    raised: Color32::from_rgb(0xf1, 0xf3, 0xf7),
    selection: Color32::from_rgb(0x6b, 0x83, 0xda),
    hover: Color32::from_rgb(0xdf, 0xe6, 0xfb),
    link: Color32::from_rgb(0x0b, 0x2a, 0x80),
    danger: Color32::from_rgb(0xa6, 0x2b, 0x2b),
};

const DARK: Colors = Colors {
    background: Color32::from_rgb(0x1b, 0x1d, 0x22),
    text: Color32::from_rgb(0xf0, 0xf2, 0xf6),
    muted: Color32::from_rgb(0xa3, 0xa9, 0xb5),
    accent: Color32::from_rgb(0x93, 0xab, 0xff),
    on_accent: Color32::from_rgb(0x10, 0x13, 0x1a),
    border: Color32::from_rgb(0x84, 0x8b, 0x99),
    line: Color32::from_rgb(0x3a, 0x3e, 0x47),
    raised: Color32::from_rgb(0x12, 0x14, 0x18),
    selection: Color32::from_rgb(0x4a, 0x66, 0xbc),
    hover: Color32::from_rgb(0x2c, 0x35, 0x52),
    link: Color32::from_rgb(0xc3, 0xd0, 0xff),
    danger: Color32::from_rgb(0xff, 0x9c, 0x94),
};

/// How everything looks. Change one and [`Theme::install`] it, at any time.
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

    /// Installs the fonts, and how the keyboard presses buttons. Once, before anything is drawn.
    pub fn prepare(ctx: &Context) {
        fonts::install(ctx);
        ctx.add_plugin(button::Keyboard::default());
        // A button that is clicked leaves the focus where it is, so that typing goes on.
        ctx.options_mut(|options| {
            options.input_options.surrender_focus_on = egui::SurrenderFocusOn::Never;
        });
    }

    /// Gives egui's own widgets this look.
    pub fn install(&self, ctx: &Context) {
        ctx.set_theme(if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        ctx.all_styles_mut(|style| self.paint(style));
    }

    fn paint(&self, style: &mut egui::Style) {
        let colors = self.colors;
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::proportional(self.scaled(13.0).round()),
            ),
            (TextStyle::Body, FontId::proportional(self.text)),
            (TextStyle::Button, FontId::proportional(self.text)),
            (
                TextStyle::Heading,
                FontId::proportional(self.scaled(18.0).round()),
            ),
            (
                TextStyle::Monospace,
                FontId::monospace(self.scaled(13.0).round()),
            ),
        ]
        .into();
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = vec2(10.0, 8.0);
        let visuals = &mut style.visuals;
        visuals.panel_fill = colors.background;
        visuals.window_fill = colors.background;
        visuals.extreme_bg_color = colors.background;
        visuals.weak_text_color = Some(colors.muted);
        visuals.hyperlink_color = colors.link;
        visuals.error_fg_color = colors.danger;
        visuals.selection.bg_fill = colors.selection;
        visuals.selection.stroke = Stroke::new(2.0, colors.accent);
        visuals.text_cursor.stroke = Stroke::new(2.0, colors.accent);
        let widgets = &mut visuals.widgets;
        for state in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            state.bg_fill = colors.border;
            state.weak_bg_fill = colors.background;
            state.fg_stroke = Stroke::new(1.0, colors.text);
            state.bg_stroke = Stroke::new(1.0, colors.border);
            state.corner_radius = CornerRadius::same(5);
            state.expansion = 0.0;
        }
    }
}
