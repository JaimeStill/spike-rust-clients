//! What a layout comes to.

use native_toolkit::{Laid, Point, Rect};
use std::fmt::{Debug, Write};
use std::rc::Rc;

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
}

impl<K> Places<K> {
    /// How high all of it is.
    pub fn height(&self) -> f32 {
        self.all.first().map_or(0.0, |it| it.rect.height())
    }

    /// Those that show and have a key.
    pub fn keyed(&self) -> impl Iterator<Item = (&K, Rect)> {
        let shown = self.all.iter().filter(|it| !it.is_hidden);
        shown.filter_map(|it| Some((it.key.as_ref()?, it.rect)))
    }

    /// The texts that show, laid out as wide as their places, each at its corner.
    pub fn words(&self) -> impl Iterator<Item = (Point, Rc<Laid>)> {
        let shown = self.all.iter().filter(|it| !it.is_hidden);
        shown.filter_map(|it| Some((it.rect.corner(), it.words.clone()?)))
    }
}

impl<K: PartialEq> Places<K> {
    /// Where one is, if it shows.
    pub fn get(&self, key: &K) -> Option<Rect> {
        self.keyed().find(|(own, _)| *own == key).map(|it| it.1)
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
