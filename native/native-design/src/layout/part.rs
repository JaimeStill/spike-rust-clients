//! A part of a layout, as it is declared.

use super::{Measure, Places, solve};
use native_surface::Job;
use std::fmt::Debug;
use taffy::prelude::{fr, length, minmax};
use taffy::{
    AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, GridTemplateComponent,
    LengthPercentageAuto, Style,
};

/// The size of a part along one side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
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
            Self::Px(length) => Dimension::length(length),
            Self::Share(share) => Dimension::percent(share),
        }
    }

    fn limit(self) -> LengthPercentageAuto {
        match self {
            Self::Px(length) => LengthPercentageAuto::length(length),
            Self::Share(share) => LengthPercentageAuto::percent(share),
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
    Words(Job),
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
    /// What was asked of it that it can't do, which is [said](Self::lay) as it is laid out.
    pub(super) fault: Option<String>,
    /// What it is, for whoever looks at the boxes.
    pub(super) what: &'static str,
}

impl<K> Part<K> {
    /// Its key.
    pub fn name(&self) -> Option<&K> {
        self.key.as_ref()
    }

    fn new(what: &'static str, style: Style, inside: Inside<K>) -> Self {
        Self {
            key: None,
            style,
            inside,
            is_hidden: false,
            fault: None,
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

    /// Parts in one and the same place, which has room for the largest of them: as in CSS a grid whose parts are all told
    /// to be in its first cell.
    pub fn stack() -> Self {
        let style = Style {
            display: Display::Grid,
            grid_template_columns: vec![GridTemplateComponent::Single(minmax(
                length(0.0_f32),
                fr(1.0),
            ))],
            ..Style::default()
        };
        Self::new("stack", style, Inside::Parts(Vec::new()))
    }

    /// A text, its lines broken to fit.
    pub fn words(job: Job) -> Self {
        Self::new("words", Style::default(), Inside::Words(job))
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

    /// Adds parts, or one where there is one. Only a row, a column or a stack holds any.
    pub fn with(mut self, parts: impl IntoIterator<Item = Self>) -> Self {
        if let Inside::Parts(own) = &mut self.inside {
            own.extend(parts);
        } else {
            self.fault = Some(format!("{} holds no parts, and was given some", self.what));
        }
        self
    }

    /// What its place is found by.
    pub fn key(mut self, key: K) -> Self {
        self.key = Some(key);
        self
    }

    /// Keeps its room, and shows nothing there: `visibility: hidden`. Nothing in it shows either, whatever that says, where
    /// CSS lets a part of it be visible again.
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

    /// The room over it. None is less than nothing, as it could be in CSS, so no part is drawn over what stands before it.
    pub fn margin_top(mut self, margin: f32) -> Self {
        self.style.margin.top = length(margin.max(0.0));
        self
    }

    /// The room under it.
    pub fn margin_bottom(mut self, margin: f32) -> Self {
        self.style.margin.bottom = length(margin.max(0.0));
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

    /// `flex-grow`: how many shares it takes of the room that is left where all have theirs, none unless this is said.
    pub fn grow(mut self, shares: f32) -> Self {
        self.style.flex_grow = shares;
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

    /// Has the parts in it stand at the end of the way they follow each other: `justify-content: end`.
    pub fn justify_end(mut self) -> Self {
        self.style.justify_content = AlignContent::END;
        self
    }
}

/// PROBE: makes the parts of a document, given as each thing in it with how deep it is, in its order. `look` makes the part of
/// one from the parts that are in it, which are in their order too: what it says nothing of is laid out as it comes.
pub fn parts_of<K, T>(
    document: impl IntoIterator<Item = (usize, K, T)>,
    mut look: impl FnMut(&K, &T, Vec<Part<K>>) -> Part<K>,
) -> Vec<Part<K>> {
    let mut open: Vec<(K, T, Vec<Part<K>>)> = Vec::new();
    let mut all = Vec::new();
    let mut shut = |open: &mut Vec<(K, T, Vec<Part<K>>)>, depth: usize| {
        while open.len() > depth {
            if let Some((key, own, inside)) = open.pop() {
                let part = look(&key, &own, inside);
                open.last_mut().map_or(&mut all, |it| &mut it.2).push(part);
            }
        }
    };
    for (depth, key, own) in document {
        shut(&mut open, depth);
        open.push((key, own, Vec::new()));
    }
    shut(&mut open, 0);
    all
}

impl<K: Clone + PartialEq + Debug> Part<K> {
    /// Finds the place of each part, from the top left corner down, where all of it is this wide. It is as high as it
    /// comes to be.
    ///
    /// `page` is what has to have a place, in the page's order: the controls that the page has here, by whoever owns which
    /// there are. One that was given no place, or none that shows, gets one beneath all the others, as wide as the layout:
    /// a person sees it, reaches it and presses it there. That is a fault of the program's all the same, and
    /// [kept](Places::faults) with the others: a part whose key another has, or that the page has in another order, one
    /// that is [named](Self::named) and that `with` knows nothing of, a part put in what holds none, and a width that is
    /// no number of units.
    ///
    /// # Panics
    ///
    /// In a debug build, over the first of these faults, and so in every test that comes by.
    pub fn lay(self, page: &[K], with: &mut impl Measure<K>, width: f32) -> Places<K> {
        let places = self.lay_as_released(page, with, width);
        if cfg!(debug_assertions)
            && let Some(first) = places.faults().first()
        {
            panic!("layout: {first}");
        }
        places
    }

    /// What [`Self::lay`] does in a release, where nothing panics: for the tests of that.
    #[doc(hidden)]
    pub fn lay_as_released(self, page: &[K], with: &mut impl Measure<K>, width: f32) -> Places<K> {
        let is_fine = width.is_finite();
        let across = if is_fine { width.max(0.0) } else { 0.0 };
        let mut places = solve::lay(self.width(across), with);
        if !is_fine {
            places.fault(format!("it was to be {width} wide"));
        }
        places.hold(page, with, across);
        places
    }
}
