//! One row of a list, whatever the list holds: a name, under it a quiet line of what else there is to say, and at its end what
//! sets it apart from the others.
//!
//! It has no frame, and there is no gap to the next. What a person chose, has the keyboard on, or points at is filled from one
//! edge of the list to the other, and nothing of a row moves for that: a name looks the same whatever is filled.

use crate::{Marked, Theme};
use native_interface::{Control, Kind};
use native_surface::{Backend, Job, Laid, Point, Rect, Style};
use native_view::{Ui, width_inside};
use std::hash::Hash;
use std::rc::Rc;

/// How much room a name has at the least beside what stands at the row's end, of the text's size, before that goes on a line
/// of its own.
const NAME: f32 = 9.6;

/// What a row is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// One of the things that are listed.
    #[default]
    Thing,
    /// The way to what isn't read yet.
    More,
    /// A word about what isn't there, such as that it's being read, or why it can't be. Nobody can do anything with it, so it
    /// doesn't answer the pointer.
    Note,
    /// What went wrong, for a person to try it again.
    Trouble,
}

/// How much what sets a row apart asks of a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asks {
    /// Nothing: it is another kind of thing.
    Nothing,
    /// To know that it is still going on, or that they marked it.
    Notice,
    /// To take care: it isn't whole.
    Care,
    /// To act: it failed, or waits for them.
    Action,
}

/// What a row says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Its name, broken onto lines to fit.
    pub name: Marked,
    /// What it is.
    pub tone: Tone,
    /// What sets it apart from the others, at the end of the name's line. What is so of nearly all of them is no mark, and a
    /// tool alone is told of it.
    pub mark: Option<(String, Asks)>,
    /// What else there is to say, quietly, under the name.
    pub more: Option<Marked>,
}

impl Row {
    /// One of the things that are listed, of which only its name is said.
    pub fn new(name: impl Into<Marked>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// What stands where a thing would.
    pub fn of(tone: Tone, words: impl Into<Marked>) -> Self {
        Self {
            tone,
            ..Self::new(words)
        }
    }

    /// Lays it out in a row this wide, whose words keep this far from its left and its right.
    pub fn lay(
        &self,
        backend: &mut dyn Backend,
        theme: &Theme,
        width: f32,
        (left, right): (f32, f32),
    ) -> RowLaid {
        let gap = theme.space.xs;
        let inner = (width - left - right).max(1.0);
        let style = theme.reading(match self.tone {
            Tone::Thing => theme.ink,
            Tone::More => theme.primary.ink,
            Tone::Note => theme.muted,
            Tone::Trouble => theme.danger.ink,
        });
        let mark = self.mark.as_ref().map(|(words, asks)| {
            let color = match asks {
                Asks::Nothing => theme.muted,
                Asks::Notice => theme.accent.ink,
                Asks::Care => theme.warning.ink,
                Asks::Action => theme.danger.ink,
            };
            // On the line of the name, whose letters are larger.
            let quiet = Style {
                line: style.line,
                ..theme.small(color)
            };
            let mut job = Job::new(words, quiet);
            job.width = inner;
            backend.lay(job)
        });
        // A little over, so that a name laid out at its own width isn't broken by rounding.
        let mut name = |width: f32| {
            let mut job = Job::new(self.name.text(), style.clone());
            job.width = width + 0.5;
            backend.lay(job)
        };
        let beside = mark.as_ref().map(|it| inner - it.width.ceil() - gap);
        let mut own = name(beside.unwrap_or(inner).max(1.0));
        let least = NAME * theme.size.m;
        let is_beside =
            beside.is_none_or(|room| room >= least || own.lines().len() <= 1 && room > 0.0);
        if !is_beside {
            own = name(inner);
        }
        let top = theme.space.xs3;
        let mut end = top + own.height;
        let mut boxes = Vec::new();
        let mut behind = |marked: &Marked, laid: &Laid, at: Point| {
            let each = marked.boxes(laid).into_iter();
            boxes.extend(each.map(|it| it.moved(at.x, at.y)));
        };
        behind(&self.name, &own, Point::new(left, top));
        let mut words = vec![(Point::new(left, top), own)];
        if let Some(mark) = mark {
            let down = if is_beside { top } else { end };
            let from = if is_beside {
                left + inner - mark.width.ceil()
            } else {
                left
            };
            end = end.max(down + mark.height);
            words.push((Point::new(from, down), mark));
        }
        if let Some(more) = &self.more {
            let mut job = more.job(&theme.small(theme.muted), theme.ink);
            job.width = inner + 0.5;
            let laid = backend.lay(job);
            let at = Point::new(left, end);
            behind(more, &laid, at);
            end += laid.height;
            words.push((at, laid));
        }
        RowLaid {
            words,
            boxes,
            height: (end + top).ceil(),
            does: self.tone != Tone::Note,
        }
    }
}

/// Where a row's words go, from its corner, and how high it is.
#[derive(Clone, Debug, Default)]
pub struct RowLaid {
    words: Vec<(Point, Rc<Laid>)>,
    /// The boxes behind what is marked.
    boxes: Vec<Rect>,
    /// How high it is.
    pub height: f32,
    /// Whether a person can do something with it.
    does: bool,
}

/// How far a row's words keep from its left and its right, in a list this wide whose words keep `inset` off its edges, where a
/// row has the width beside the scroll bar. The bar's room is part of what they keep at the right, and they never touch it.
pub fn row_inset(theme: &Theme, (whole, inset): (f32, f32)) -> (f32, f32) {
    let bar = whole - width_inside(whole);
    (inset, (inset - bar).max(theme.space.xs3))
}

impl RowLaid {
    /// Shows it in its place. The one that a person chose is filled in the accent's tint, and the one that they are at in a
    /// quieter color, from one edge of the list to the other, which is at `right`: its scroll bar stands over that.
    pub fn show<I: Clone + PartialEq + Hash>(
        &self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (id, place, right): (&I, Rect, f32),
        is_chosen: bool,
    ) {
        // A list's own rows aren't found here, and are told by what they say.
        let does = |it: &Control<()>| !matches!(it.kind, Kind::Inert);
        let does = self.does && ui.control(id).is_none_or(does);
        let is_at = ui.is_marked(id) || does && ui.pointer_on(id).is_some();
        row_back(ui, theme, Rect { right, ..place }, (is_chosen, is_at));
        for behind in &self.boxes {
            let place = behind.moved(place.left, place.top);
            ui.backend.fill(place, 0.0, theme.mark);
        }
        for (at, words) in &self.words {
            ui.backend
                .text(at.moved(place.left, place.top), words, None);
        }
        if ui.is_marked(id) {
            row_ring(ui, theme, place);
        }
    }
}

/// What lies behind a row, from one edge of the list to the other: nothing, but for the one that a person chose, or that they
/// are at by the pointer or the keyboard. The chosen one has a [bar](chosen_bar) too: in some palettes its tint is nearly the
/// color of a row that is pointed at, and a color alone tells some people nothing.
pub fn row_back<I>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    place: Rect,
    (is_chosen, is_at): (bool, bool),
) {
    let color = match (is_chosen, is_at) {
        (true, _) => theme.accent.tint,
        (false, true) => theme.bg.hover,
        (false, false) => return,
    };
    ui.backend.fill(place, 0.0, color);
    if is_chosen {
        ui.backend
            .fill(chosen_bar(theme, place), 0.0, theme.accent.ink);
    }
}

/// Where the bar stands that says that the row in this place is the chosen one: at its left, within the [ring](row_ring) that it
/// may have too, and before its words, which it moves nowhere.
fn chosen_bar(theme: &Theme, place: Rect) -> Rect {
    let (thin, thick) = (theme.width.thin, theme.width.thick);
    // The ring's inner edge, and above and below the bar a line of the row's color between them.
    let ring = thin + thick;
    let within = place.inset(ring, ring + thin);
    Rect {
        right: within.left + thin + thick,
        ..within
    }
}

/// The edge of the row that has the keyboard, within it, so that it lies over no other. A fill alone is too faint to be found
/// by.
pub fn row_ring<I>(ui: &mut Ui<'_, I>, theme: &Theme, place: Rect) {
    let ring = place.inset(theme.width.thin, theme.width.thin);
    let (wide, color) = (theme.width.thick, theme.primary.ink);
    ui.backend.edge(ring, 0.0, wide, color);
}
