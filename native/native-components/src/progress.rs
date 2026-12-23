//! How far something is, as a bar that fills. It names nothing to an accessibility tool: the words beside it say the same.

use crate::Theme;
use native_toolkit::{Backend, Rect};

/// How high the bar is, in em.
const HIGH: f32 = 0.5;

/// How high a bar is.
pub fn progress_height(theme: &Theme) -> f32 {
    theme.em(HIGH).round()
}

/// Paints a bar in a place, filled as far as `done` of `all` says, from its left.
pub fn progress(backend: &mut dyn Backend, theme: &Theme, rect: Rect, (done, all): (u64, u64)) {
    let round = rect.height() / 2.0;
    backend.fill(rect, round, theme.bg.raised);
    let share = if all == 0 {
        1.0
    } else {
        (done as f64 / all as f64).min(1.0) as f32
    };
    let filled = Rect {
        right: rect.left + (rect.width() * share).round(),
        ..rect
    };
    if share > 0.0 {
        // Less than its own height wide, its ends would be no arcs.
        let filled = Rect {
            right: filled.right.max(rect.left + rect.height()),
            ..filled
        };
        backend.fill(filled, round, theme.accent.solid);
    }
    backend.edge(rect, round, theme.width.thin, theme.outline);
}
