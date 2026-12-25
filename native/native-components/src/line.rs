//! A text on one line, whatever it says, and all that is said of something as its hint.

use crate::Theme;
use crate::button::hint_width;
use crate::field::cut;
use native_surface::{Job, Rect, Style};
use native_view::{Hint, Ui};
use std::hash::Hash;

/// Shows what stands for a control on one line, `words`, ended by an ellipsis where it has no room. [All that is said of
/// it](hint_all) is its hint, where that is more than shows.
pub fn line<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (id, words): (&I, &str),
    (rect, style): (Rect, Style),
) {
    ui.place(id, rect);
    let shown = cut(ui, words, style.clone(), rect.width());
    ui.backend.text(rect.corner(), &shown, None);
    let is_whole = ui.words(words, style.clone()).width <= rect.width();
    let has_more = ui.control(id).is_some_and(|it| it.about.is_some());
    if !is_whole || has_more {
        hint_all(ui, theme, id, (rect, style));
    }
}

/// Gives what shows in a place all that is [said of its control](native_interface::Control::said) as its hint, in this style,
/// no wider than the place is, nor than is easy to read.
pub fn hint_all<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, style): (Rect, Style),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let words = control.said();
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
