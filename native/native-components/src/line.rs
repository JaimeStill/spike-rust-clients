//! A text on one line, whatever it says.

use crate::Theme;
use crate::field::cut;
use native_toolkit::{Hint, Job, Rect, Style, Ui};
use std::hash::Hash;

/// Shows what a control says on one line, ended by an ellipsis where it has no room. All of it is its hint then, no wider
/// than the line is.
pub fn line<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, style): (Rect, Style),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    ui.place(id, rect);
    let words = cut(ui, &control.name, style.clone(), rect.width());
    ui.backend.text(rect.corner(), &words, None);
    if ui.words(&control.name, style.clone()).width <= rect.width() {
        return;
    }
    let mut job = Job::new(
        &control.name,
        Style {
            color: theme.bg.base,
            ..style
        },
    );
    job.width = rect.width();
    let hint = Hint {
        words: ui.backend.lay(job),
        ground: theme.ink,
        pad: (theme.space.xs2, theme.space.xs3),
        gap: theme.space.xs3,
        waits: true,
    };
    ui.hint(id, rect, hint);
}
