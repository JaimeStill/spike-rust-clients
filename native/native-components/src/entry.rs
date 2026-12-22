//! One entry of a list of things: its name and how it stands, over a quiet line of what else there is to say of it, as a
//! button that opens it.

use crate::{Theme, ring};
use native_toolkit::{Color, Job, Laid, Point, Rect, Style, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// How much room a name has at the least beside how it stands, of the text's size, before that goes on a line of its own.
const NAME: f32 = 9.6;

/// What an entry says.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its name, broken onto lines to fit.
    pub name: String,
    /// How it stands, at the end of the name's line, and in which color.
    pub status: (String, Color),
    /// What else there is to say, side by side in rows.
    pub parts: Vec<String>,
}

/// Where its words go, from its corner, and how high it is.
struct Lines {
    words: Vec<(Point, Rc<Laid>)>,
    height: f32,
}

fn lay<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    entry: &Entry,
    width: f32,
) -> Lines {
    let (gap, between) = (theme.space.xs3, theme.space.xs);
    let edge = theme.width.thin;
    let (left, top) = (theme.space.s + edge, theme.space.xs3 + edge);
    let inner = (width - 2.0 * left).max(1.0);
    let sized = |size: f32, color| Style {
        size,
        line: (size * theme.leading.ui).round(),
        ..theme.words(color)
    };
    let strong = sized(theme.size.m, theme.ink).weighing(theme.strong);
    let status = ui.words(&entry.status.0, sized(theme.size.xs, entry.status.1));
    let whole = ui.words(&entry.name, strong.clone()).width.ceil();
    let beside = inner - status.width.ceil() - between;
    let is_beside = beside >= whole.min(NAME * theme.size.m);
    let mut name = Job::new(&entry.name, strong);
    // A little over, so that a name laid out at its own width isn't broken by rounding.
    name.width = if is_beside { beside } else { inner } + 0.5;
    let name = ui.backend.lay(name);
    let mut end = top + name.height;
    // On the name's first line: the letters of both stand on it.
    let first = (theme.size.m * theme.leading.ui).round();
    let down = if is_beside {
        ((first - status.height) / 2.0).round()
    } else {
        name.height + gap
    };
    let at = Point::new((width - left - status.width).max(left), top + down);
    if !is_beside {
        end = at.y + status.height;
    }
    let mut words = vec![(Point::new(left, top), name), (at, status)];
    let quiet = sized(theme.size.s, theme.muted);
    let parts: Vec<_> = entry
        .parts
        .iter()
        .map(|part| {
            let mut job = Job::new(part, quiet.clone());
            job.width = inner + 0.5;
            ui.backend.lay(job)
        })
        .collect();
    // Side by side as far as they fit, each from its row's top: one that takes several lines starts beside the others.
    let mut at = Point::new(left, end + gap);
    for part in parts {
        let wide = part.width.ceil();
        if at.x > left && at.x + wide > left + inner {
            at = Point::new(left, end + gap);
        }
        end = end.max(at.y + part.height);
        words.push((at, part));
        at.x += wide + between;
    }
    Lines {
        words,
        height: (end + top).ceil(),
    }
}

/// How high an entry is in a place as wide as this.
pub fn entry_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    entry: &Entry,
    width: f32,
) -> f32 {
    lay(ui, theme, entry, width).height
}

/// Shows a control of the page as an entry, in a place of [`entry_height`].
pub fn entry<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (entry, place): (&Entry, Rect),
) {
    ui.place(id, place);
    let (fill, edge) = if ui.pointer_on(id).is_some() {
        (theme.bg.hover, theme.primary.stroke)
    } else {
        (theme.bg.control, theme.outline)
    };
    ui.backend.fill(place, theme.radius.s, fill);
    ui.backend
        .edge(place, theme.radius.s, theme.width.thin, edge);
    for (at, words) in lay(ui, theme, entry, place.width()).words {
        ui.backend
            .text(at.moved(place.left, place.top), &words, None);
    }
    if ui.is_marked(id) {
        ring(ui, theme, place);
    }
}
