//! A button.

use crate::Theme;
use eframe::egui::{
    Align2, Context, Event, FontId, Key, Painter, Plugin, RawInput, Rect, Response, Role, Sense,
    Stroke, StrokeKind, Ui, WidgetInfo, vec2,
};

/// How much a button asks to be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one to press.
    Primary,
    /// Any other.
    Plain,
}

/// Shows a button, which the pointer, Enter, and Space press.
pub fn button(ui: &mut Ui, theme: &Theme, kind: Kind, label: &str) -> Response {
    let colors = theme.colors;
    let font = FontId::proportional(theme.text);
    let words = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, colors.text);
    let size = words.size() + 2.0 * vec2(theme.scaled(12.0), theme.scaled(6.0));
    let (rect, response) = ui.allocate_exact_size(size.ceil(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let (fill, edge, ink) = match kind {
        Kind::Primary => (colors.accent, colors.accent, colors.on_accent),
        Kind::Plain if response.hovered() => (colors.hover, colors.border, colors.text),
        Kind::Plain => (colors.background, colors.border, colors.text),
    };
    let painter = ui.painter();
    painter.rect(rect, 5.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    let at = Align2::CENTER_CENTER.anchor_size(rect.center(), words.size());
    painter.galley_with_override_text_color(at.min, words, ink);
    if response.has_focus() {
        ring(ui, theme, rect);
    }
    response
}

/// Makes a key that is held press a button once. egui presses it again and again, and with it the next
/// button to take the keyboard.
pub struct OnePress;

impl Plugin for OnePress {
    fn debug_name(&self) -> &'static str {
        "one press"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        if ctx.text_edit_focused() {
            return;
        }
        let repeats = |event: &Event| {
            matches!(
                event,
                Event::Key {
                    key: Key::Enter | Key::Space,
                    repeat: true,
                    ..
                }
            )
        };
        input.events.retain(|event| !repeats(event));
    }
}

/// The outline around what has the keyboard, just outside it.
pub fn ring(ui: &Ui, theme: &Theme, rect: Rect) {
    ring_in(ui.painter(), theme, rect);
}

/// [`ring`], within what a painter may paint on.
pub fn ring_in(painter: &Painter, theme: &Theme, rect: Rect) {
    let stroke = Stroke::new(2.0, theme.colors.text);
    painter.rect_stroke(rect.expand(1.0), 5.0, stroke, StrokeKind::Outside);
}
