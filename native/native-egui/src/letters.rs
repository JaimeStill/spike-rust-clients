//! Letters of several characters, for egui, whose keys go by character: a key that takes a letter comes to it as often as
//! the letter has characters. An arrow goes over a whole letter, and what is erased is the toolkit's to say.

use eframe::egui::{Event, Key, Modifiers};
use native_toolkit::taken_back;
use std::ops::Range;
use unicode_segmentation::GraphemeCursor;

fn is_plain(modifiers: Modifiers) -> bool {
    !(modifiers.alt || modifiers.ctrl || modifiers.command || modifiers.mac_cmd)
}

/// A field as it stands between one event and the next, by bytes.
struct Field {
    text: String,
    /// Where the selection began, and where the caret is.
    from: usize,
    at: usize,
}

impl Field {
    fn selected(&self) -> Range<usize> {
        self.from.min(self.at)..self.from.max(self.at)
    }

    fn write(&mut self, range: Range<usize>, text: &str) {
        self.text.replace_range(range.clone(), text);
        self.at = range.start + text.len();
        self.from = self.at;
    }

    /// Where the letter beside the caret begins or ends.
    fn beside(&self, back: bool) -> usize {
        let mut cursor = GraphemeCursor::new(self.at, self.text.len(), true);
        let found = if back {
            cursor.prev_boundary(&self.text, 0)
        } else {
            cursor.next_boundary(&self.text, 0)
        };
        found.ok().flatten().unwrap_or(self.at)
    }

    /// How often egui is to be told of a key that is down, for it to do what a person means. `None` where what comes of
    /// it isn't known here.
    fn press(&mut self, key: Key, modifiers: Modifiers) -> Option<usize> {
        if !is_plain(modifiers) {
            return None;
        }
        let selected = self.selected();
        let count = |text: &str| text.chars().count().max(1);
        match key {
            Key::Backspace | Key::Delete if !selected.is_empty() => {
                self.write(selected, "");
                Some(1)
            }
            Key::Backspace | Key::Delete => {
                let range = if key == Key::Backspace {
                    let letter = &self.text[self.beside(true)..self.at];
                    self.at - taken_back(letter)..self.at
                } else {
                    self.at..self.beside(false)
                };
                let taken = count(&self.text[range.clone()]);
                self.write(range, "");
                Some(taken)
            }
            Key::ArrowLeft | Key::ArrowRight if modifiers.shift || selected.is_empty() => {
                let to = self.beside(key == Key::ArrowLeft);
                let taken = count(&self.text[self.at.min(to)..self.at.max(to)]);
                self.at = to;
                if !modifiers.shift {
                    self.from = to;
                }
                Some(taken)
            }
            Key::ArrowLeft => {
                (self.from, self.at) = (selected.start, selected.start);
                Some(1)
            }
            Key::ArrowRight => {
                (self.from, self.at) = (selected.end, selected.end);
                Some(1)
            }
            _ => None,
        }
    }
}

/// The events of a frame as egui is to have them, for a field with this text and selection, by character: a key that
/// takes a letter comes as often as the letter has characters. After a key whose work only egui knows, the rest come as
/// they are.
pub fn by_letters(
    events: Vec<Event>,
    text: &str,
    (from, at): (usize, usize),
    has_lines: bool,
) -> Vec<Event> {
    let is_key = |event: &Event| matches!(event, Event::Key { pressed: true, .. });
    if !events.iter().any(is_key) {
        return events;
    }
    let byte = |index: usize| text.char_indices().nth(index).map_or(text.len(), |it| it.0);
    let mut known = Some(Field {
        text: text.to_owned(),
        from: byte(from),
        at: byte(at),
    });
    let mut own = Vec::with_capacity(events.len());
    for event in events {
        let mut times = 1;
        if let Some(field) = &mut known {
            match &event {
                Event::Text(text) => field.write(field.selected(), text),
                Event::Paste(text) if has_lines => field.write(field.selected(), text),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => match field.press(*key, *modifiers) {
                    Some(taken) => times = taken,
                    None => known = None,
                },
                Event::Key { .. } => {}
                _ => known = None,
            }
        }
        own.extend(std::iter::repeat_n(event, times));
    }
    own
}
