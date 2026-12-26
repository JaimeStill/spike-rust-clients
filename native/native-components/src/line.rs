//! A text on one line, whatever it says, and all that is said of something as its hint.

use crate::Theme;
use crate::button::hint_width;
use crate::field::cut;
use native_surface::{Job, Laid, Rect, Style};
use native_view::{Hint, Ui};
use std::hash::Hash;
use std::rc::Rc;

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
        hint_all(ui, theme, id, rect);
    }
}

/// Lays words out in lines of this width, at most `most` of them, and says whether they are all there. The last line ends in
/// an ellipsis after a whole letter where they aren't, and what stands for a control gives [all that is said of it](hint_all)
/// as its hint then.
pub fn in_lines<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    words: &str,
    (style, width): (Style, f32),
    most: usize,
) -> (Rc<Laid>, bool) {
    let lay = |ui: &mut Ui<'_, I>, words: String| {
        let mut job = Job::new(words, style.clone());
        job.width = width;
        ui.backend.lay(job)
    };
    let whole = lay(ui, words.to_owned());
    if whole.lines().len() <= most {
        return (whole, true);
    }
    let stops = whole.lines().get(most.max(1) - 1);
    let stops = stops.map_or(&[][..], |last| &last.stops);
    let dots = ui.words("\u{2026}", style.clone()).width;
    let fits = stops.iter().rfind(|(_, x)| x + dots + 1.0 <= width);
    // Where the last line has room for no letter beside the ellipsis, the lines before it stand whole.
    let mut end = fits.or(stops.first()).map_or(0, |(offset, _)| *offset);
    loop {
        let shown = lay(ui, format!("{}\u{2026}", words[..end].trim_end()));
        // The ellipsis may break off, where a line has room for little more than a letter: one letter less, then.
        let letters = whole.lines().iter().take(most).flat_map(|it| &it.stops);
        let before = letters.map(|(offset, _)| *offset).filter(|it| *it < end);
        match before.max() {
            Some(before) if shown.lines().len() > most => end = before,
            _ => return (shown, false),
        }
    }
}

/// Gives what shows in a place all that is [said of its control](native_interface::Control::said) as its hint, no
/// wider than the place is, nor than is easy to read.
pub fn hint_all<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    rect: Rect,
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    hint_words(ui, theme, id, (rect, &control.said()));
}

/// Lays `words` out on one line of a control that stands in `around`, ended by an ellipsis where they have no room. All of
/// them are its hint then: a line that is cut can be read. A control has one hint, so only one of its lines comes by here.
pub(crate) fn cut_told<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (id, around): (&I, Rect),
    words: &str,
    (style, width): (Style, f32),
) -> Rc<Laid> {
    if ui.words(words, style.clone()).width > width {
        hint_words(ui, theme, id, (around, words));
    }
    cut(ui, words, style, width)
}

/// Gives a control these words as its hint, no wider than its place is, nor than is easy to read.
pub(crate) fn hint_words<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, words): (Rect, &str),
) {
    let style = theme.small(theme.bg.base);
    let width = hint_width(&style, rect.width());
    let mut job = Job::new(words, style);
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
