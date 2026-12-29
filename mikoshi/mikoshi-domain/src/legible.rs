//! What an agent wrote as the arguments of a call, and what a call gave, as a person can read it.
//!
//! It is JSON as a rule, and is set out with each member on a line of its own. Members, their order, those there twice, and
//! numbers stay as they were written, which reading it into values wouldn't keep: a person decides on what the service was
//! sent. A letter that was written by its number shows as the letter. A [character that hides or turns
//! others](crate::hidden) shows by its number, wherever it is, and a run of spaces long enough to put what follows at the start
//! of a line by how many they are: `\u0020{40}`.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt::Write as _;

use crate::hidden::{is_hidden, long_space};
use serde::de::IgnoredAny;
use unicode_segmentation::UnicodeSegmentation as _;

/// How deep a level is set in at most: what a call gave is anyone's text, and thousands of brackets, each further in than
/// the last, would come to far more than what was read.
const DEEPEST: usize = 32;

/// JSON set out by two spaces a level, or `None` where `text` isn't JSON.
pub fn json(text: &str) -> Option<String> {
    let is_json = serde_json::from_str::<IgnoredAny>(text).is_ok();
    is_json.then(|| set_out(text))
}

/// A key that stands twice in one object of `json`, however deep that is. What reads such an object takes either value, or
/// none.
pub(crate) fn twice(json: &str) -> Option<String> {
    let mut open: Vec<HashSet<String>> = Vec::new();
    let mut rest = json;
    while let Some(letter) = rest.chars().next() {
        if letter == '"' {
            let (own, after) = rest.split_at(end_of_word(rest));
            rest = after;
            if after.trim_ascii_start().starts_with(':')
                && let Ok(key) = serde_json::from_str::<String>(own)
                && let Some(known) = open.last_mut()
                && let Some(key) = known.replace(key)
            {
                return Some(key);
            }
            continue;
        }
        match letter {
            // What stands in a list is no key.
            '{' | '[' => open.push(HashSet::new()),
            '}' | ']' => drop(open.pop()),
            _ => {}
        }
        rest = &rest[letter.len_utf8()..];
    }
    None
}

/// `json` without the space between its words, all else as it was written.
pub(crate) fn compact(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let mut rest = json;
    while let Some(letter) = rest.chars().next() {
        let end = if letter == '"' {
            end_of_word(rest)
        } else {
            letter.len_utf8()
        };
        let (own, after) = rest.split_at(end);
        if !letter.is_ascii_whitespace() {
            out.push_str(own);
        }
        rest = after;
    }
    out
}

/// The first `most` letters of a text and how many more there are, or none where that is all of it. A letter is what a person takes
/// for one, with its accents: an extended grapheme cluster of Unicode's.
pub fn first(text: &str, most: usize) -> Option<(&str, usize)> {
    let mut left = text.grapheme_indices(true).skip(most);
    let (end, _) = left.next()?;
    Some((&text[..end], left.count() + 1))
}

/// Any text as it is, with each character that hides or turns others by its number, and each long run of spaces within a
/// line by how many they are.
pub fn plain(text: &str) -> Cow<'_, str> {
    let mut out = String::new();
    // Up to where the text is in `out`, once that differs.
    let mut done = 0;
    let (mut at, mut is_start) = (0, true);
    while let Some(letter) = text[at..].chars().next() {
        let run = long_space(&text[at..]);
        let size = run.unwrap_or(letter.len_utf8());
        // What sets a line in is no line's end.
        let is_long = run.is_some() && !is_start;
        let is_marked = is_hidden(letter) && !matches!(letter, '\n' | '\t');
        if is_long || is_marked {
            out.push_str(&text[done..at]);
            match run {
                Some(count) => by_count(&mut out, count),
                None => by_number(&mut out, letter),
            }
            done = at + size;
        }
        is_start = letter == '\n';
        at += size;
    }
    if done == 0 {
        return text.into();
    }
    out.push_str(&text[done..]);
    out.into()
}

/// Writes a run of spaces by the number of the space and how many there are.
fn by_count(out: &mut String, count: usize) {
    // Writing to a text doesn't fail.
    let _ = write!(out, "\\u0020{{{count}}}");
}

/// Writes a character as JSON does by its number.
fn by_number(out: &mut String, letter: char) {
    for unit in letter.encode_utf16(&mut [0; 2]) {
        // Writing to a text doesn't fail.
        let _ = write!(out, "\\u{unit:04x}");
    }
}

/// Writes a word of JSON, quotes and all, by its letters.
fn word(out: &mut String, written: &str) {
    let Ok(read) = serde_json::from_str::<String>(written) else {
        // Half of a pair is no letter, and stays as it was written.
        out.push_str(&plain(written));
        return;
    };
    out.push('"');
    let mut rest = read.as_str();
    while let Some(letter) = rest.chars().next() {
        if let Some(count) = long_space(rest) {
            by_count(out, count);
            rest = &rest[count..];
            continue;
        }
        rest = &rest[letter.len_utf8()..];
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            letter if is_hidden(letter) => by_number(out, letter),
            letter => out.push(letter),
        }
    }
    out.push('"');
}

/// How long the word is that `text` starts with, its quotes counted.
fn end_of_word(text: &str) -> usize {
    let mut is_escaped = false;
    for (at, letter) in text.char_indices().skip(1) {
        match letter {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return at + 1,
            _ => {}
        }
    }
    text.len()
}

fn set_out(json: &str) -> String {
    let mut out = String::with_capacity(json.len() * 2);
    let mut depth = 0_usize;
    let line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth.min(DEEPEST)));
    };
    let mut rest = json;
    while let Some(letter) = rest.chars().next() {
        if letter == '"' {
            let (own, after) = rest.split_at(end_of_word(rest));
            word(&mut out, own);
            rest = after;
            continue;
        }
        rest = &rest[letter.len_utf8()..];
        match letter {
            '{' | '[' => {
                out.push(letter);
                let inside = rest.trim_ascii_start();
                if let Some(end) = inside.chars().next().filter(|it| matches!(it, '}' | ']')) {
                    out.push(end);
                    rest = &inside[1..];
                } else {
                    depth += 1;
                    line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth);
                out.push(letter);
            }
            ',' => {
                out.push(letter);
                line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            letter if letter.is_ascii_whitespace() => {}
            letter => out.push(letter),
        }
    }
    out
}
