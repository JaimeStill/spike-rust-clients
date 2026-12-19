//! The light and dark styles.

use eframe::egui::{
    Color32, Context, CornerRadius, FontId, Stroke, TextStyle, Theme, Visuals, vec2,
};

struct Palette {
    page: Color32,
    raised: Color32,
    line: Color32,
    text: Color32,
    quiet: Color32,
    accent: Color32,
    chosen: Color32,
    error: Color32,
}

const LIGHT: Palette = Palette {
    page: Color32::from_rgb(252, 252, 251),
    raised: Color32::from_rgb(237, 237, 234),
    line: Color32::from_rgb(212, 212, 207),
    text: Color32::from_rgb(31, 33, 36),
    quiet: Color32::from_rgb(95, 99, 106),
    accent: Color32::from_rgb(0, 92, 175),
    chosen: Color32::from_rgb(200, 224, 250),
    error: Color32::from_rgb(176, 32, 32),
};

const DARK: Palette = Palette {
    page: Color32::from_rgb(24, 25, 28),
    raised: Color32::from_rgb(45, 47, 52),
    line: Color32::from_rgb(66, 69, 76),
    text: Color32::from_rgb(228, 229, 231),
    quiet: Color32::from_rgb(160, 164, 172),
    accent: Color32::from_rgb(122, 182, 255),
    chosen: Color32::from_rgb(32, 70, 112),
    error: Color32::from_rgb(255, 140, 130),
};

/// Sets both styles, and which one shows.
pub fn install(ctx: &Context, theme: Option<Theme>, blink: bool) {
    for (theme, palette) in [(Theme::Light, &LIGHT), (Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |style| {
            paint(&mut style.visuals, palette);
            style.visuals.text_cursor.blink = blink;
            style.interaction.selectable_labels = false;
            style.spacing.item_spacing = vec2(8.0, 8.0);
            style.spacing.button_padding = vec2(10.0, 5.0);
            style.spacing.interact_size.y = 28.0;
            style.text_styles = [
                (TextStyle::Small, FontId::proportional(12.0)),
                (TextStyle::Body, FontId::proportional(14.0)),
                (TextStyle::Button, FontId::proportional(14.0)),
                (TextStyle::Heading, FontId::proportional(20.0)),
                (TextStyle::Monospace, FontId::monospace(13.0)),
            ]
            .into();
        });
    }
    if let Some(theme) = theme {
        ctx.set_theme(theme);
    }
}

fn paint(visuals: &mut Visuals, palette: &Palette) {
    visuals.panel_fill = palette.page;
    visuals.window_fill = palette.page;
    visuals.extreme_bg_color = palette.page;
    visuals.faint_bg_color = palette.raised.gamma_multiply(0.5);
    visuals.window_stroke = Stroke::new(1.0, palette.line);
    visuals.hyperlink_color = palette.accent;
    visuals.error_fg_color = palette.error;
    visuals.weak_text_color = Some(palette.quiet);
    visuals.code.bg_color = palette.raised;
    visuals.selection.bg_fill = palette.chosen;
    visuals.selection.stroke = Stroke::new(1.0, palette.text);
    visuals.text_cursor.stroke = Stroke::new(2.0, palette.accent);

    let widgets = &mut visuals.widgets;
    for (state, fill) in [
        (&mut widgets.noninteractive, palette.page),
        (&mut widgets.inactive, palette.raised),
        (&mut widgets.hovered, palette.line),
        (&mut widgets.active, palette.raised),
        (&mut widgets.open, palette.raised),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke = Stroke::new(1.0, palette.text);
        state.bg_stroke = Stroke::new(1.0, palette.line);
        state.corner_radius = CornerRadius::same(6);
        state.expansion = 0.0;
    }
    widgets.active.bg_stroke = Stroke::new(2.0, palette.accent);
}
