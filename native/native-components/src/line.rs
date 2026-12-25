//! A text on one line, whatever it says.

use crate::Theme;
use crate::button::hint_width;
use crate::field::cut;
use native_surface::{Job, Rect, Style};
use native_view::{Hint, Ui};
use std::hash::Hash;

/// Shows what stands for a control on one line, `words`, ended by an ellipsis where it has no room. All of it is its hint then, no wider
/// than the line is, nor than is easy to read.
pub fn line<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (id, words): (&I, &str),
    (rect, style): (Rect, Style),
) {
    ui.place(id, rect);
    let shown = cut(ui, words, style.clone(), rect.width());
    ui.backend.text(rect.corner(), &shown, None);
    if ui.words(words, style.clone()).width <= rect.width() {
        return;
    }
    let width = hint_width(&style, rect.width());
    let mut job = Job::new(
        words,
        Style {
            color: theme.bg.base,
            ..style
        },
    );
    job.width = width;
    let hint = Hint {
        words: ui.backend.lay(job),
        ground: theme.ink,
        pad: (theme.space.xs2, theme.space.xs3),
        gap: theme.space.xs3,
        waits: true,
    };
    ui.hint(id, rect, hint);
}
