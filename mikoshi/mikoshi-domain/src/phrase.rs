//! Where a search's words stand in a text, as a list of results marks them.

use std::ops::Range;

use crate::search::Query;

/// A query as one phrase: its words in order with one space between them, in capital letters or small ones. An accent is
/// part of its letter, as in the web client.
///
/// It says where the words stand, and not why a text was found: one that was found by its meaning may have them nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase(Vec<char>);

impl Phrase {
    /// The phrase of `query`.
    pub fn new(query: &Query) -> Self {
        Self::of(query.as_str())
    }

    /// The phrase of these words.
    pub(crate) fn of(words: &str) -> Self {
        Self(collapsed(words))
    }

    /// Every place it stands in `text`, in bytes, from the first on, and none within another.
    pub fn places_in(&self, text: &str) -> Vec<Range<usize>> {
        let letters: Vec<(usize, char)> = text.char_indices().collect();
        let start = |index: usize| letters.get(index).map_or(text.len(), |(at, _)| *at);
        let mut places = Vec::new();
        let mut from = 0;
        while let Some(rest) = letters.get(from..)
            && let Some(at) = self.first_in(rest, |(_, letter)| *letter)
        {
            let end = from + at + self.0.len();
            places.push(start(from + at)..start(end));
            from = end;
        }
        places
    }

    /// The place of the first in `letters`.
    pub(crate) fn first_in<T>(&self, letters: &[T], letter: impl Fn(&T) -> char) -> Option<usize> {
        // No query makes an empty one, but it would stand everywhere, and whoever goes on after it would never end.
        if self.0.is_empty() {
            return None;
        }
        let mut windows = letters.windows(self.0.len());
        windows.position(|window| {
            let mut pairs = window.iter().zip(&self.0);
            pairs.all(|(one, own)| is_same(letter(one), *own))
        })
    }

    /// How many letters it has.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}

/// The letters of `text`, with one space for each gap between its words.
pub(crate) fn collapsed(text: &str) -> Vec<char> {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().collect()
}

fn is_same(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase()) || a.to_uppercase().eq(b.to_uppercase())
}
