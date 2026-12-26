//! What a layout comes to.

use super::{Measure, Room};
use native_surface::{Laid, Point, Rect, TextAlign};
use std::fmt::{Debug, Write};
use std::rc::Rc;

/// How high a control is that got its place here, where nobody knows how high it is: what a finger hits.
const LEAST: f32 = 24.0;

/// One part as it came to stand.
pub(super) struct Place<K> {
    pub key: Option<K>,
    pub rect: Rect,
    pub words: Option<Rc<Laid>>,
    pub is_hidden: bool,
    pub what: &'static str,
    /// How many parts it is in.
    pub depth: usize,
}

impl<K> Place<K> {
    /// The text that it is, and where that stands.
    fn laid(&self) -> Option<(Point, Rc<Laid>)> {
        let words = self.words.clone()?;
        let left = match words.job.align {
            TextAlign::Start => 0.0,
            TextAlign::Center => ((self.rect.width() - words.width) / 2.0).max(0.0),
        };
        Some((self.rect.corner().moved(left, 0.0), words))
    }
}

/// A box as an inspector shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// Its key, or what it is where it has none.
    pub name: String,
    /// Where it is.
    pub rect: Rect,
    /// How many boxes it is in.
    pub depth: usize,
}

/// Where each part of a layout is, from its top left corner. A part comes before what is in it, and otherwise in the order
/// they were declared in, which is no order of drawing.
pub struct Places<K> {
    pub(super) all: Vec<Place<K>>,
    /// What is wrong in it.
    faults: Vec<String>,
}

impl<K> Places<K> {
    pub(super) fn new() -> Self {
        Self {
            all: Vec::new(),
            faults: Vec::new(),
        }
    }

    pub(super) fn fault(&mut self, said: String) {
        self.faults.push(said);
    }

    /// What was wrong in the declaration: the program's own faults, and none of a person's doing. A release goes on, and whoever lays out keeps these where the program keeps its others.
    pub fn faults(&self) -> &[String] {
        &self.faults
    }

    /// How high all of it is.
    pub fn height(&self) -> f32 {
        self.all.first().map_or(0.0, |it| it.rect.height())
    }

    /// Those that show and have a key.
    pub fn keyed(&self) -> impl Iterator<Item = (&K, Rect)> {
        let shown = self.all.iter().filter(|it| !it.is_hidden);
        shown.filter_map(|it| Some((it.key.as_ref()?, it.rect)))
    }

    /// The same, each with whether it is a text, which [`words`](Self::words) has laid out.
    pub fn keyed_texts(&self) -> impl Iterator<Item = (&K, Rect, bool)> {
        let shown = self.all.iter().filter(|it| !it.is_hidden);
        shown.filter_map(|it| Some((it.key.as_ref()?, it.rect, it.words.is_some())))
    }

    /// The texts that show, laid out as wide as their places, each with where it stands: at its place's corner, or in the
    /// middle of a wider place where its lines are [centered](TextAlign::Center).
    pub fn words(&self) -> impl Iterator<Item = (Point, Rc<Laid>)> {
        let shown = self.all.iter().filter(|it| !it.is_hidden);
        shown.filter_map(Place::laid)
    }
}

impl<K: PartialEq + Debug> Places<K> {
    /// Where one is, or `None` where it is [hidden](super::Part::hidden) or no part has this key. That every control and text of the
    /// page has a place is [held](super::Part::lay) as it is laid out, and so asked nowhere again.
    pub fn get(&self, key: &K) -> Option<Rect> {
        self.keyed().find(|(own, _)| *own == key).map(|(_, it)| it)
    }

    /// The text that one is, laid out, and where that stands, as [`words`](Self::words) gives it: for whoever draws something
    /// behind its letters. `None` where it is hidden or no text.
    pub fn laid(&self, key: &K) -> Option<(Point, Rc<Laid>)> {
        let mut shown = self.all.iter().filter(|it| !it.is_hidden);
        shown.find(|it| it.key.as_ref() == Some(key))?.laid()
    }

    /// Holds the layout to the page: notes a key that stands twice and an order that isn't the page's, and gives what of the
    /// page has no place one beneath all the others.
    pub(super) fn hold(&mut self, page: &[K], with: &mut impl Measure<K>, width: f32)
    where
        K: Clone,
    {
        let keys: Vec<&K> = self.all.iter().filter_map(|it| it.key.as_ref()).collect();
        let twice = keys.iter().enumerate();
        let twice = twice.filter(|(at, key)| keys[..*at].contains(key));
        let twice: Vec<_> = twice
            .map(|(_, key)| format!("two parts are called {key:?}"))
            .collect();
        self.faults.extend(twice);
        // Parts are drawn in the order they are declared in, row by row and from the top down.
        let order = self.keyed();
        let order: Vec<_> = order
            .filter_map(|(own, _)| page.iter().position(|key| key == own))
            .collect();
        for pair in order.windows(2).filter(|pair| pair[0] > pair[1]) {
            let (first, then) = (&page[pair[0]], &page[pair[1]]);
            self.fault(format!(
                "the layout has {first:?} before {then:?}, and the page after it"
            ));
        }
        for key in page {
            let is_seen = |rect: Rect| rect.width() >= 1.0 && rect.height() >= 1.0;
            if !self.keyed().any(|(own, rect)| own == key && is_seen(rect)) {
                self.fault(format!(
                    "the page has {key:?}, and the layout shows it nowhere"
                ));
                self.mend(key, with, width);
            }
        }
    }

    /// Gives what was left out a place beneath all there is. A text's is blank: the layout has its key alone.
    fn mend(&mut self, key: &K, with: &mut impl Measure<K>, width: f32)
    where
        K: Clone,
    {
        for own in self
            .all
            .iter_mut()
            .filter(|it| it.key.as_ref() == Some(key))
        {
            own.key = None;
        }
        let size = with.size(key, Room::Px(width));
        // A width of nothing is said of what is as wide as its room.
        let (wide, high) = size.map_or((width, LEAST), |(wide, high)| {
            (
                if wide < 1.0 { width } else { wide.min(width) },
                high.max(LEAST),
            )
        });
        let rect = Rect::sized(Point::new(0.0, self.height()), wide.max(1.0), high.ceil());
        if let Some(around) = self.all.first_mut() {
            around.rect.bottom = rect.bottom;
        }
        self.all.push(Place {
            key: Some(key.clone()),
            rect,
            words: None,
            is_hidden: false,
            what: "mended",
            depth: 1,
        });
    }
}

impl<K: Debug> Places<K> {
    /// Every box with its name, for whoever asks why something is where it is.
    pub fn outlines(&self) -> impl Iterator<Item = Outline> {
        self.all.iter().map(|it| Outline {
            name: it
                .key
                .as_ref()
                .map_or_else(|| it.what.to_owned(), |key| format!("{key:?}")),
            rect: it.rect,
            depth: it.depth,
        })
    }

    /// The boxes as a text, each set in beneath the one that it is in.
    pub fn tree(&self) -> String {
        let mut tree = String::new();
        for (it, own) in self.outlines().zip(&self.all) {
            let (at, hides) = (it.rect, if own.is_hidden { ", hidden" } else { "" });
            let _ = writeln!(
                tree,
                "{:indent$}{} {} at {},{} {}x{}{hides}",
                "",
                own.what,
                it.name,
                at.left,
                at.top,
                at.width(),
                at.height(),
                indent = 2 * it.depth,
            );
        }
        tree
    }
}
