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

/// What stands between the parts of its quiet line.
const BETWEEN: &str = " \u{b7} ";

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
    /// What else there is to say, quietly, under the name, a part for each thing.
    pub more: Vec<Marked>,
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

    /// Lays it out in a list this wide with its scroll bar, whose words keep `inset` off its edges.
    pub fn lay_in(
        &self,
        backend: &mut dyn Backend,
        theme: &Theme,
        (whole, inset): (f32, f32),
    ) -> RowLaid {
        let width = width_inside(whole);
        // The bar's room is part of what they keep at the right, and they never touch it.
        let right = (inset - (whole - width)).max(theme.space.xs3);
        self.lay(backend, theme, width, (inset, right))
    }

    /// Lays it out in a place this wide with buttons of these sizes at its end, on the line of its name, and room over and
    /// under them, so that those of one row and the next stand apart.
    pub fn lay_with(
        &self,
        backend: &mut dyn Backend,
        theme: &Theme,
        width: f32,
        buttons: &[(f32, f32)],
    ) -> RowLaid {
        let across = width_beside(theme, width, buttons);
        let mut laid = self.lay(backend, theme, across, (0.0, 0.0));
        let line = theme.reading(theme.ink).line + 2.0 * theme.space.xs3;
        let high = buttons.iter().map(|size| size.1).fold(0.0, f32::max);
        let around = if buttons.is_empty() {
            0.0
        } else {
            let more = high + 2.0 * theme.space.xs3 - line;
            (more / 2.0).max(0.0).round()
        };
        laid.own = laid.own.moved(0.0, around);
        laid.height += 2.0 * around;
        let mut left = across;
        for (wide, high) in buttons {
            left += theme.space.xs2;
            let at = Point::new(left, around + ((line - high) / 2.0).round());
            laid.buttons.push(Rect::sized(at, *wide, *high));
            left += wide;
        }
        laid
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
        if !self.more.is_empty() {
            let more = &Marked::joined(&self.more, BETWEEN);
            let mut job = more.job(&theme.small(theme.muted), theme.ink);
            job.width = inner + 0.5;
            let laid = backend.lay(job);
            let at = Point::new(left, end);
            behind(more, &laid, at);
            end += laid.height;
            words.push((at, laid));
        }
        let height = (end + top).ceil();
        RowLaid {
            words,
            boxes,
            own: Rect::new(0.0, 0.0, width, height),
            buttons: Vec::new(),
            height,
            does: self.tone != Tone::Note,
        }
    }
}

/// Where a row's words go, from the corner of its own place, and how high it is.
#[derive(Clone, Debug, Default)]
pub struct RowLaid {
    words: Vec<(Point, Rc<Laid>)>,
    /// The boxes behind what is marked.
    boxes: Vec<Rect>,
    /// Its own place, beside its buttons: what a person points at, and the keyboard goes to.
    pub own: Rect,
    /// The places of the buttons at its end.
    pub buttons: Vec<Rect>,
    /// How high it is, with its buttons.
    pub height: f32,
    /// Whether a person can do something with it.
    does: bool,
}

/// How wide a row's own place is in one this wide, with buttons of these sizes at its end.
pub fn width_beside(theme: &Theme, width: f32, buttons: &[(f32, f32)]) -> f32 {
    let taken = buttons.iter().map(|(wide, _)| wide + theme.space.xs2);
    (width - taken.sum::<f32>()).max(1.0)
}

impl RowLaid {
    /// How far under the top of its own place the line of its name begins.
    pub fn name_top(&self) -> f32 {
        self.words.first().map_or(0.0, |(at, _)| at.y)
    }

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
/// are at by the pointer or the keyboard.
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
}

/// The edge of the row that has the keyboard, within it, so that it lies over no other. A fill alone is too faint to be found
/// by.
pub fn row_ring<I>(ui: &mut Ui<'_, I>, theme: &Theme, place: Rect) {
    let ring = place.inset(theme.width.thin, theme.width.thin);
    let (wide, color) = (theme.width.thick, theme.primary.ink);
    ui.backend.edge(ring, 0.0, wide, color);
}
