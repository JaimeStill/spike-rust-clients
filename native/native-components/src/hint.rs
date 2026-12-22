//! The name of a glyph's control, shown under it while the pointer or the keyboard rests there, as the web's
//! `interestfor` shows a `popover="hint"`.

use crate::Theme;
use native_toolkit::{Point, Rect, Style, Ui};
use std::hash::Hash;
use std::time::Duration;

/// How long the pointer or the keyboard rests on a control before its hint shows, in seconds: a browser's own
/// `interest-delay`.
const DELAY: f64 = 0.5;

/// Which control's hint is on its way or shows.
///
/// It keeps the control and the time interest in it began. An accessibility tool isn't told: the control has its name.
#[derive(Debug)]
pub struct Hints<I> {
    over: Option<(I, f64)>,
}

impl<I> Default for Hints<I> {
    fn default() -> Self {
        Self { over: None }
    }
}

impl<I: Clone + PartialEq + Hash> Hints<I> {
    /// Shows the hint of the one of these controls, each with where it was drawn, that the pointer is on, or else that
    /// has the keyboard. It is called last in a frame, since a hint lies over everything.
    pub fn show(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, glyphs: &[(I, Rect)]) {
        let pointed = glyphs.iter().find(|(id, _)| ui.pointer_on(id).is_some());
        let found = pointed.or_else(|| glyphs.iter().find(|(id, _)| ui.is_marked(id)));
        let Some((id, around)) = found else {
            self.over = None;
            return;
        };
        let now = ui.time();
        let since = match &self.over {
            Some((over, since)) if over == id => *since,
            _ => now,
        };
        self.over = Some((id.clone(), since));
        let left = DELAY - (now - since);
        if left > 0.0 {
            ui.backend.wake_after(Duration::from_secs_f64(left));
            return;
        }
        let Some(control) = ui.control(id) else {
            return;
        };
        let size = theme.size.s;
        let style = Style {
            size,
            line: (size * theme.leading.ui).round(),
            ..theme.words(theme.bg.base)
        };
        let words = ui.words(&control.name, style);
        let (across, down) = (theme.space.xs2, theme.space.xs3);
        let (wide, high) = (words.width + 2.0 * across, words.height + 2.0 * down);
        let window = ui.window();
        let most = (window.right - wide).max(window.left);
        let x = (around.center().x - wide / 2.0).clamp(window.left, most);
        // Below the control, or above it where the window's foot would cut it.
        let below = around.bottom + theme.space.xs3;
        let y = if below + high > window.bottom {
            around.top - theme.space.xs3 - high
        } else {
            below
        };
        let at = Point::new(x.round(), y.round());
        ui.backend.fill(Rect::sized(at, wide, high), 0.0, theme.ink);
        ui.backend.text(at.moved(across, down), &words, None);
    }
}
