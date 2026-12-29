//! One row of a list, whatever the list holds: a name, directly after it what sets it apart from the others, and under it a
//! quiet line of what else there is to say. Where the list holds things of several kinds, an icon before the name tells them
//! apart.
//!
//! A thin line ends it, from one edge of the list to the other. A row of a tree has none, since its indent and its marker tell
//! it from the next. What a person chose, has the keyboard on, or points at is filled from edge to edge, and what they chose has
//! a bar at its left edge too: in some palettes the tint is nearly the color of a row that is pointed at, and a color alone tells
//! some people nothing. Nothing of a row moves for any of that.

use crate::{Marked, Theme};
use native_design::glyph::glyph;
use native_interface::{Control, Kind};
use native_surface::{Backend, Color, Job, Laid, Point, Rect, Segment, Style};
use native_view::{Ui, width_inside};
use std::hash::Hash;
use std::rc::Rc;

/// How much room the words have at the least beside an icon, of the text's size. A list with less has no icons.
const NAME: f32 = 9.6;
/// How large the place of an icon is, and the icon in it, of the text's size: layout, not a token.
const ICON: (f32, f32) = (2.3, 1.25);
/// How large the dot before what sets a row apart is, of that word's size.
const DOT: f32 = 0.6;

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
    /// To take care: it isn't whole, or waits for them.
    Care,
    /// To act: it failed.
    Action,
}

impl Asks {
    /// The color that says so. Its word says it too, or the sentence that has it.
    pub fn color(self, theme: &Theme) -> Color {
        match self {
            Self::Nothing => theme.muted,
            Self::Notice => theme.accent.ink,
            Self::Care => theme.warning.ink,
            Self::Action => theme.danger.ink,
        }
    }
}

/// A word as it stands by itself: it begins with a capital letter.
fn begun(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// What a row says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Its name, broken onto lines to fit.
    pub name: Marked,
    /// What it is.
    pub tone: Tone,
    /// What sets it apart from the others, directly after the name. What is so of nearly all of them is no mark, and a tool
    /// alone is told of it.
    pub mark: Option<(String, Asks)>,
    /// What else there is to say, quietly, under the name, a part for each thing.
    pub more: Vec<Marked>,
    /// What kind of thing it is, where the list holds several: every row there has one then, and in any other list none has. It
    /// adds nothing that the row doesn't say in words, which is all that a tool is told.
    pub icon: Option<&'static [Segment]>,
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
        let mut laid = self.lay_out(backend, theme, width, (inset, right), theme.space.xs2);
        laid.has_line = true;
        laid.height += theme.width.thin;
        laid.own.bottom = laid.height;
        laid
    }

    /// Lays it out in a place this wide with buttons of these sizes at its end, on the line of its name, and room over and
    /// under them, so that those of one row and the next stand apart. The [line](row_line) that ends it is left to whoever has
    /// more to show of the thing beneath the row.
    pub fn lay_with(
        &self,
        backend: &mut dyn Backend,
        theme: &Theme,
        width: f32,
        buttons: &[(f32, f32)],
    ) -> RowLaid {
        let across = width_beside(theme, width, buttons);
        let pad = theme.space.xs2;
        let mut laid = self.lay_out(backend, theme, across, (0.0, 0.0), pad);
        let line = theme.reading(theme.ink).line + 2.0 * pad;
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

    /// Lays it out as a row of a tree, this wide, whose words keep this far from its left and its right.
    pub fn lay(
        &self,
        backend: &mut dyn Backend,
        theme: &Theme,
        width: f32,
        inset: (f32, f32),
    ) -> RowLaid {
        self.lay_out(backend, theme, width, inset, theme.space.xs3)
    }

    /// The same with this much room over and under the words.
    fn lay_out(
        &self,
        backend: &mut dyn Backend,
        theme: &Theme,
        width: f32,
        (left, right): (f32, f32),
        top: f32,
    ) -> RowLaid {
        let gap = theme.space.xs;
        let inner = (width - left - right).max(1.0);
        let (place, large) = (theme.em(ICON.0).round(), theme.em(ICON.1).round());
        let icon = self
            .icon
            .filter(|_| inner - place - gap >= theme.em(NAME))
            .map(|icon| Icon {
                icon,
                place: Rect::sized(Point::new(left, top), place, place),
                large,
                color: self
                    .mark
                    .as_ref()
                    .map_or(theme.muted, |it| it.1.color(theme)),
            });
        let set_in = icon.as_ref().map_or(0.0, |_| place + gap);
        let (left, inner) = (left + set_in, inner - set_in);
        let style = theme.reading(match self.tone {
            Tone::Thing => theme.ink,
            Tone::More => theme.primary.ink,
            Tone::Note => theme.muted,
            Tone::Trouble => theme.danger.ink,
        });
        // A little over, so that a name laid out at its own width isn't broken by rounding.
        let mut job = Job::new(self.name.text(), style.clone());
        job.width = inner + 0.5;
        let own = backend.lay(job);
        let mut end = top + own.height;
        let mut boxes = Vec::new();
        let mut behind = |marked: &Marked, laid: &Laid, at: Point| {
            let each = marked.boxes(laid).into_iter();
            boxes.extend(each.map(|it| it.moved(at.x, at.y)));
        };
        behind(&self.name, &own, Point::new(left, top));
        // Where the name's last word ends.
        let last = own.lines().last().map_or((0.0, 0.0), |line| {
            let ends = line.stops.iter().map(|(_, x)| *x);
            (ends.fold(0.0, f32::max), line.top)
        });
        let mut words = vec![(Point::new(left, top), own)];
        let mut dot = None;
        if let Some((said, asks)) = &self.mark {
            let color = asks.color(theme);
            let small = theme.small(color);
            let large = (small.size * DOT).round();
            let before = large + theme.space.xs3;
            // On the line of the name, whose letters are larger.
            let quiet = Style {
                line: style.line,
                ..small
            };
            let mut job = Job::new(begun(said), quiet);
            job.width = (inner - before).max(1.0);
            let laid = backend.lay(job);
            // Whole after the last word, or whole on the next line.
            let after = last.0 + gap;
            let at = if after + before + laid.width <= inner {
                Point::new(left + after.ceil(), top + last.1)
            } else {
                Point::new(left, end)
            };
            let down = ((style.line - large) / 2.0).round();
            let place = Rect::sized(at.moved(0.0, down), large, large);
            dot = Some((place, color));
            end = end.max(at.y + laid.height);
            words.push((at.moved(before, 0.0), laid));
        }
        let quiet = end;
        if !self.more.is_empty() {
            let (more, laid) = self.lay_more(backend, theme, inner + 0.5);
            let at = Point::new(left, end);
            behind(&more, &laid, at);
            end += laid.height;
            words.push((at, laid));
        }
        // In the middle of the name and the line under it, however many lines follow.
        let icon = icon.map(|it| {
            let lines = style.line + theme.small(theme.muted).line;
            let down = ((end - top).min(lines) - place) / 2.0;
            let place = it.place.moved(0.0, down.max(0.0).round());
            Icon { place, ..it }
        });
        let end = icon.as_ref().map_or(end, |it| end.max(it.place.bottom));
        let height = (end + top).ceil();
        RowLaid {
            words,
            boxes,
            dot,
            icon,
            has_line: false,
            ends: end,
            own: Rect::new(0.0, 0.0, width, height),
            more: if self.more.is_empty() { height } else { quiet },
            buttons: Vec::new(),
            height,
            does: self.tone != Tone::Note,
        }
    }
}

impl Row {
    /// Its quiet words, this wide. What stands between two parts stands on a line with both: a part that begins a line has
    /// nothing before it, nor is anything left at the end of the line above.
    fn lay_more(&self, backend: &mut dyn Backend, theme: &Theme, width: f32) -> (Marked, Rc<Laid>) {
        let mut begins = vec![false; self.more.len()];
        loop {
            let between = |index: usize| if begins[index] { "\n" } else { BETWEEN };
            let more = Marked::joined(&self.more, between);
            let mut job = more.job(&theme.small(theme.muted), theme.ink);
            job.width = width;
            let laid = backend.lay(job);
            let mut from = 0;
            let mut found = Vec::new();
            for (index, part) in self.more.iter().enumerate() {
                if index > 0 && !begins[index] {
                    // The line is broken at one of its spaces, before what stands between them or after it.
                    let broken = from + 1..=from + BETWEEN.len();
                    let lines = laid.lines().iter().skip(1);
                    let mut starts = lines.filter_map(|line| line.stops.first());
                    if starts.any(|(at, _)| broken.contains(at)) {
                        found.push(index);
                    }
                }
                from += if index > 0 { between(index).len() } else { 0 } + part.text().len();
            }
            // Each time around at least one more begins a line, so this ends.
            if found.is_empty() {
                return (more, laid);
            }
            for index in found {
                begins[index] = true;
            }
        }
    }
}

/// The icon of a row.
#[derive(Clone, Debug)]
struct Icon {
    icon: &'static [Segment],
    /// The place it stands in the middle of, and how large it is.
    place: Rect,
    large: f32,
    color: Color,
}

/// Where a row's words go, from the corner of its own place, and how high it is.
#[derive(Clone, Debug, Default)]
pub struct RowLaid {
    words: Vec<(Point, Rc<Laid>)>,
    /// The boxes behind what is marked.
    boxes: Vec<Rect>,
    /// The dot before what sets it apart.
    dot: Option<(Rect, Color)>,
    icon: Option<Icon>,
    /// Whether the line that ends it is its own.
    has_line: bool,
    /// Where its words end.
    ends: f32,
    /// Its own place, beside its buttons: what a person points at, and the keyboard goes to.
    pub own: Rect,
    /// Where its quiet line begins, from the top of that place, or where that place ends.
    pub more: f32,
    /// The places of the buttons at its end.
    pub buttons: Vec<Rect>,
    /// How high it is, with its buttons.
    pub height: f32,
    /// Whether a person can do something with it.
    pub does: bool,
}

/// How wide a row's own place is in one this wide, with buttons of these sizes at its end.
pub fn width_beside(theme: &Theme, width: f32, buttons: &[(f32, f32)]) -> f32 {
    let taken = buttons.iter().map(|(wide, _)| wide + theme.space.xs2);
    (width - taken.sum::<f32>()).max(1.0)
}

impl RowLaid {
    /// Makes room for this much more beneath its words, and says how far under its top that begins. Whoever shows the row draws it,
    /// over what lies behind all of the row.
    pub fn hold(&mut self, high: f32) -> f32 {
        self.height = (self.height + high).ceil();
        self.own.bottom = self.height;
        self.ends
    }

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
        let whole = Rect { right, ..place };
        row_back(ui, theme, whole, (is_chosen, is_at));
        if self.has_line {
            row_line(ui, theme, whole);
        }
        if is_chosen {
            // Over its own line, and the row before it ends above it, so that no line cuts it.
            ui.backend
                .fill(chosen_bar(theme, place), 0.0, theme.accent.ink);
        }
        for behind in &self.boxes {
            let place = behind.moved(place.left, place.top);
            ui.backend.fill(place, 0.0, theme.mark);
        }
        if let Some(it) = &self.icon {
            let tile = it.place.moved(place.left, place.top);
            ui.backend.fill(tile, theme.radius.m, theme.bg.control);
            let inset = (tile.width() - it.large) / 2.0;
            let at = tile.corner().moved(inset, inset);
            glyph(ui.backend, it.icon, at, it.large, it.color);
        }
        if let Some((dot, color)) = self.dot {
            let dot = dot.moved(place.left, place.top);
            ui.backend.fill(dot, dot.width() / 2.0, color);
        }
        for (at, words) in &self.words {
            ui.backend
                .text(at.moved(place.left, place.top), words, None);
        }
        if ui.is_marked(id) {
            let left = if is_chosen {
                chosen_bar(theme, place).right
            } else {
                place.left
            };
            row_ring(ui, theme, Rect { left, ..place });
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

/// Where the bar stands that says that the row in this place is the chosen one: along all of its left edge, before its words.
fn chosen_bar(theme: &Theme, place: Rect) -> Rect {
    Rect {
        right: place.left + 2.0 * theme.width.thick,
        ..place
    }
}

/// The line that ends a row, along the bottom of this place.
pub fn row_line<I>(ui: &mut Ui<'_, I>, theme: &Theme, place: Rect) {
    let line = Rect {
        top: place.bottom - theme.width.thin,
        ..place
    };
    ui.backend.fill(line, 0.0, theme.rule);
}

/// The edge of the row that has the keyboard, within it, so that it lies over no other. A fill alone is too faint to be found
/// by.
pub fn row_ring<I>(ui: &mut Ui<'_, I>, theme: &Theme, place: Rect) {
    let ring = place.inset(theme.width.thin, theme.width.thin);
    let (wide, color) = (theme.width.thick, theme.primary.ink);
    ui.backend.edge(ring, 0.0, wide, color);
}
