//! A part of a layout, as it is declared.

use super::{Measure, Places, fault, solve};
use native_toolkit::Job;
use std::fmt::Debug;
use taffy::prelude::{TaffyFitContent, fr, length, line, minmax, percent};
use taffy::{
    AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, GridTemplateComponent,
    LengthPercentageAuto, Style, TrackSizingFunction,
};

/// The size of a part along one side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    /// What the rules make of it.
    Auto,
    /// This much.
    Px(f32),
    /// This share of the part around it, where 1 is all.
    Share(f32),
}

impl From<f32> for Length {
    fn from(length: f32) -> Self {
        Self::Px(length)
    }
}

impl Length {
    fn size(self) -> Dimension {
        match self {
            Self::Auto => Dimension::auto(),
            Self::Px(length) => Dimension::length(length),
            Self::Share(share) => Dimension::percent(share),
        }
    }

    fn limit(self) -> LengthPercentageAuto {
        match self {
            Self::Auto => LengthPercentageAuto::auto(),
            Self::Px(length) => LengthPercentageAuto::length(length),
            Self::Share(share) => LengthPercentageAuto::percent(share),
        }
    }
}

/// How wide a column of a grid is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// This wide.
    Px(f32),
    /// As wide as what is in it, but no wider than this share of the grid: `fit-content(33%)`.
    FitContent(f32),
    /// This many shares of what the others leave: `minmax(0, 1fr)`. What is in it can't make it wider, as it could with
    /// CSS's plain `1fr`.
    Fr(f32),
}

impl Track {
    fn sizing(self) -> TrackSizingFunction {
        match self {
            Self::Px(width) => length(width),
            Self::FitContent(share) => TrackSizingFunction::fit_content(percent(share)),
            Self::Fr(shares) => minmax(length(0.0_f32), fr(shares)),
        }
    }
}

/// Where parts stand across the way they follow each other: `align-items` and `align-self`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// At the start.
    Start,
    /// In the middle.
    Center,
    /// At the end.
    End,
    /// From start to end.
    Stretch,
}

impl Align {
    fn items(self) -> AlignItems {
        match self {
            Self::Start => AlignItems::START,
            Self::Center => AlignItems::CENTER,
            Self::End => AlignItems::END,
            Self::Stretch => AlignItems::STRETCH,
        }
    }
}

/// Where parts stand along the way they follow each other: `justify-content`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    /// At the end.
    End,
    /// The first at the start, the last at the end, and the room shared between them.
    SpaceBetween,
}

/// The width that a part is asked its size for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Room {
    /// As little as it can do with.
    MinContent,
    /// As much as it would like.
    MaxContent,
    /// This much.
    Px(f32),
}

impl Room {
    /// The width in which to break lines.
    pub fn width(self) -> f32 {
        match self {
            Self::MinContent => 1.0,
            Self::MaxContent => f32::INFINITY,
            Self::Px(width) => width.max(1.0),
        }
    }
}

/// What is in a part.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Inside<K> {
    Parts(Vec<Part<K>>),
    /// A text, and whether it stays on one line.
    Words(Job, bool),
    /// Its size is asked for by its key as it is laid out.
    Named,
    Sized(f32, f32),
}

/// A part of a layout: its key, its style, and what is in it. It is plain data, which holds nothing of the screen it is
/// for. `K` is what a screen finds its place by.
#[derive(Clone, Debug, PartialEq)]
pub struct Part<K> {
    pub(super) key: Option<K>,
    pub(super) style: Style,
    pub(super) inside: Inside<K>,
    pub(super) is_hidden: bool,
    /// What it is, for whoever looks at the boxes.
    pub(super) what: &'static str,
}

impl<K> Part<K> {
    fn new(what: &'static str, style: Style, inside: Inside<K>) -> Self {
        Self {
            key: None,
            style,
            inside,
            is_hidden: false,
            what,
        }
    }

    fn flex(what: &'static str, flex_direction: FlexDirection) -> Self {
        let style = Style {
            display: Display::Flex,
            flex_direction,
            ..Style::default()
        };
        Self::new(what, style, Inside::Parts(Vec::new()))
    }

    /// Parts from left to right.
    pub fn row() -> Self {
        Self::flex("row", FlexDirection::Row)
    }

    /// Parts from the top down.
    pub fn column() -> Self {
        Self::flex("column", FlexDirection::Column)
    }

    /// Parts in rows of these columns, which every row shares. They fill it row by row.
    pub fn grid(columns: impl IntoIterator<Item = Track>) -> Self {
        let columns = columns.into_iter().map(Track::sizing);
        let style = Style {
            display: Display::Grid,
            grid_template_columns: columns.map(GridTemplateComponent::Single).collect(),
            ..Style::default()
        };
        Self::new("grid", style, Inside::Parts(Vec::new()))
    }

    /// Parts in one and the same place, which has room for the largest of them: a grid with each in its first cell.
    pub fn stack(parts: impl IntoIterator<Item = Self>) -> Self {
        let parts = parts.into_iter().map(|mut part| {
            part.style.grid_row.start = line(1);
            part.style.grid_column.start = line(1);
            part
        });
        let mut stack = Self::grid([Track::Fr(1.0)]).with(parts);
        stack.what = "stack";
        stack
    }

    /// A text, its lines broken to fit.
    pub fn words(job: Job) -> Self {
        Self::new("words", Style::default(), Inside::Words(job, false))
    }

    /// Keeps a [text](Self::words) on one line, which ends in an ellipsis where it has no room: `white-space: nowrap` with
    /// `text-overflow: ellipsis`. All of it is still to be had somewhere, which is the screen's to see to.
    pub fn nowrap(mut self) -> Self {
        if let Inside::Words(_, is_one_line) = &mut self.inside {
            *is_one_line = true;
            self.style.min_size.width = LengthPercentageAuto::length(0.0);
        } else {
            fault(|| format!("{} is no text, and was told to stay on one line", self.what));
        }
        self
    }

    /// Something that is asked how large it is as it is laid out, once for each room that the rules try it in
    /// ([`Measure::size`]).
    pub fn named(key: K) -> Self {
        Self::new("named", Style::default(), Inside::Named).key(key)
    }

    /// Something this wide and high, which gives way across where it must.
    pub fn sized(key: K, (width, height): (f32, f32)) -> Self {
        Self::new("sized", Style::default(), Inside::Sized(width, height)).key(key)
    }

    /// Something with no size of its own, such as what scrolls by itself.
    pub fn open(key: K) -> Self {
        Self::sized(key, (0.0, 0.0))
    }

    /// Adds parts, or one where there is one. Only a row, a column, a grid or a stack holds any.
    pub fn with(mut self, parts: impl IntoIterator<Item = Self>) -> Self {
        if let Inside::Parts(own) = &mut self.inside {
            own.extend(parts);
        } else {
            fault(|| format!("{} holds no parts, and was given some", self.what));
        }
        self
    }

    /// What its place is found by.
    pub fn key(mut self, key: K) -> Self {
        self.key = Some(key);
        self
    }

    /// Keeps its room, and shows nothing there: `visibility: hidden`.
    pub fn hidden(mut self, is_hidden: bool) -> Self {
        self.is_hidden = is_hidden;
        self
    }

    /// The room between the parts in it, down and across.
    pub fn gap(mut self, gap: f32) -> Self {
        self.style.gap.width = length(gap);
        self.style.gap.height = length(gap);
        self
    }

    /// The room around what is in it: at its sides, and over and under it.
    pub fn padding(mut self, across: f32, down: f32) -> Self {
        let (across, down) = (length(across), length(down));
        self.style.padding = taffy::Rect {
            left: across,
            right: across,
            top: down,
            bottom: down,
        };
        self
    }

    /// The room over it. An [`f32::INFINITY`] is `auto`, which takes all there is. None is less than nothing, as it could be
    /// in CSS, so no part is drawn over what stands before it.
    pub fn margin_top(mut self, margin: f32) -> Self {
        self.style.margin.top = margin_of(margin);
        self
    }

    /// The room under it.
    pub fn margin_bottom(mut self, margin: f32) -> Self {
        self.style.margin.bottom = margin_of(margin);
        self
    }

    /// Goes on in another row where there is no room: `flex-wrap: wrap`.
    pub fn wrap(mut self) -> Self {
        self.style.flex_wrap = FlexWrap::Wrap;
        self
    }

    /// `flex: SHARES`, with a basis of nothing: it takes so many shares of what the others leave, whatever is in it.
    pub fn flex_share(mut self, shares: f32) -> Self {
        self.style.flex_basis = Dimension::length(0.0);
        self.style.flex_grow = shares;
        self.style.flex_shrink = 1.0;
        self
    }

    /// `flex-shrink`: how much it gives way where room is short, 1 unless this is said.
    pub fn shrink(mut self, shares: f32) -> Self {
        self.style.flex_shrink = shares;
        self
    }

    /// How wide it is.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.style.size.width = width.into().size();
        self
    }

    /// How high it is.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.style.size.height = height.into().size();
        self
    }

    /// How wide it is at least. In a row that is as wide as what is in it, unless this is said.
    pub fn min_width(mut self, width: impl Into<Length>) -> Self {
        self.style.min_size.width = width.into().limit();
        self
    }

    /// How high it is at least. In a column that is as high as what is in it, unless this is said.
    pub fn min_height(mut self, height: impl Into<Length>) -> Self {
        self.style.min_size.height = height.into().limit();
        self
    }

    /// How high it is at the most. Where the least is more, that holds.
    pub fn max_height(mut self, height: impl Into<Length>) -> Self {
        self.style.max_size.height = height.into().limit();
        self
    }

    /// Where the parts in it stand across the way they follow each other.
    pub fn align_items(mut self, align: Align) -> Self {
        self.style.align_items = align.items();
        self
    }

    /// Where it stands itself, whatever the part around it says of all.
    pub fn align_self(mut self, align: Align) -> Self {
        self.style.align_self = Some(align.items());
        self
    }

    /// Where the parts in it stand along the way they follow each other.
    pub fn justify_content(mut self, justify: Justify) -> Self {
        self.style.justify_content = match justify {
            Justify::End => AlignContent::END,
            Justify::SpaceBetween => AlignContent::SPACE_BETWEEN,
        };
        self
    }
}

impl<K: Clone + PartialEq + Debug> Part<K> {
    /// Finds the place of each part, from the top left corner down, where all of it is this wide. It is as high as it
    /// comes to be.
    ///
    /// `page` is what has to have a place: the controls that the page has here, by whoever owns which there are. This says
    /// which was left out, and adds none.
    ///
    /// # Panics
    ///
    /// In a debug build, if one of `page` has no place or doesn't show, if two parts have one key, or if `with` knows
    /// nothing of a part that is [named](Self::named).
    pub fn lay(self, page: &[K], with: &mut impl Measure<K>, width: f32) -> Places<K> {
        let places = solve::lay(self.width(width.max(0.0)), with);
        if cfg!(debug_assertions) {
            places.hold(page);
        }
        places
    }
}

fn margin_of(margin: f32) -> LengthPercentageAuto {
    if margin.is_finite() {
        LengthPercentageAuto::length(margin.max(0.0))
    } else {
        LengthPercentageAuto::auto()
    }
}
