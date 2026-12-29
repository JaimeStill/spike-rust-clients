//! What was said, on one line and without the marks that Markdown and an answer's citations are written with, for a list.

use native_markdown::{Conversation, Speaker};

/// Where a passage goes on beyond what it holds.
pub(super) const CUT: char = '\u{2026}';

/// How many letters of a passage are looked at. The service sends about 200.
const MOST: usize = 1_000;

/// The marks that stand around words in pairs, a longer one before one that is a part of it.
const PAIRS: [&str; 4] = ["**", "__", "~~", "`"];

/// `markdown` on one line, without its marks.
pub(super) fn unmarked(markdown: &str) -> String {
    let mut read = Conversation::default();
    let answer = read.add(Speaker::Answer);
    read.push(answer, markdown);
    let plain = read.ends().map(|ends| read.copy(ends)).unwrap_or_default();
    joined(plain.split_whitespace())
}

/// The words of a `passage` that the service has cut out of a message and put on one line, with [`CUT`] where it cut. What
/// Markdown says by where a line begins isn't one there, and of what stands around words a half may be all there is.
pub(super) fn passage(passage: &str) -> String {
    let end = passage.char_indices().nth(MOST);
    let (passage, is_longer) = match end {
        Some((end, _)) => (&passage[..end], true),
        None => (passage, false),
    };
    let (text, goes_before) = match passage.strip_prefix(CUT) {
        Some(rest) => (rest, true),
        None => (passage, false),
    };
    let (text, goes_after) = match text.strip_suffix(CUT) {
        Some(rest) => (rest, true),
        None => (text, is_longer),
    };
    let text = uncited(text, goes_before, goes_after);
    let words = text.split_whitespace().filter(|it| !is_of_a_line(it));
    let mut text = whole_links(&joined(words), goes_before, goes_after);
    for mark in PAIRS {
        text = whole_pairs(text, mark, goes_before, goes_after);
    }
    let cut = |goes_on: bool| if goes_on { "\u{2026}" } else { "" };
    format!("{}{}{}", cut(goes_before), unmarked(&text), cut(goes_after))
}

fn joined<'a>(words: impl Iterator<Item = &'a str>) -> String {
    words.collect::<Vec<_>>().join(" ")
}

/// Whether a word is only what Markdown begins a line with, or parts a table's cells by: of a heading, of a fence, or of a
/// table. A hyphen, a star and a number may be a person's own.
fn is_of_a_line(word: &str) -> bool {
    let is_of = |signs: &str| word.chars().all(|it| signs.contains(it));
    is_of("#") && word.len() <= 6
        || is_of("|:-") && word.contains('|')
        || is_of("-") && word.len() > 2
        || word.starts_with("```") && !word[3..].contains('`')
}

/// Whether `text` is handles as an answer cites by them, such as `h1, h12`. Of a cut one a part may be left.
fn is_handles(text: &str, may_be_cut: bool) -> bool {
    let is_handle = |it: &str| {
        let number = it.strip_prefix('h');
        let is_number = |it: &str| it.bytes().all(|it| it.is_ascii_digit());
        number.is_some_and(|it| is_number(it) && (may_be_cut || !it.is_empty()))
    };
    let handles = text.split(',').map(str::trim);
    let mut handles = handles
        .filter(|it| !may_be_cut || !it.is_empty())
        .peekable();
    handles.peek().is_some() && handles.all(is_handle)
}

/// Leaves out what an answer cites, `[h1, h2]`, with the space before it.
fn uncited(text: &str, goes_before: bool, goes_after: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    if goes_before
        && let Some((cited, after)) = rest.split_once(']')
        && is_handles(cited, true)
    {
        rest = after;
    }
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        let (cited, next) = match after.split_once(']') {
            Some((cited, next)) => (is_handles(cited, false), next),
            None => (goes_after && is_handles(after, true), ""),
        };
        if cited {
            out.truncate(out.trim_end().len());
            rest = next;
        } else {
            out.push('[');
            rest = after;
        }
    }
    out + rest
}

/// Leaves out what is left of a link where one end of it was cut off, but for its words.
fn whole_links(text: &str, goes_before: bool, goes_after: bool) -> String {
    let mut text = text.to_owned();
    if goes_before
        && let Some(middle) = text.find("](")
        && !text[..middle].contains('[')
    {
        let end = text[middle..].find(')').map(|it| middle + it + 1);
        text.replace_range(middle..end.unwrap_or(text.len()), "");
    }
    if goes_after && let Some(start) = text.rfind('[') {
        let middle = text[start..].find("](").map(|it| start + it);
        match middle {
            Some(middle) if !text[middle..].contains(')') => text.truncate(middle),
            None if !text[start..].contains(']') => {}
            _ => return text,
        }
        text.remove(start);
    }
    text
}

/// Leaves out a `mark` whose other half was cut off: the first where it ends something, and the last where it begins it.
fn whole_pairs(mut text: String, mark: &str, goes_before: bool, goes_after: bool) -> String {
    let is_apart = |it: Option<char>| it.is_none_or(|it| !it.is_alphanumeric());
    let begins = |text: &str, at: usize| {
        let after = text[at + mark.len()..].chars().next();
        is_apart(text[..at].chars().next_back()) && after.is_some_and(|it| !it.is_whitespace())
    };
    let ends = |text: &str, at: usize| {
        let before = text[..at].chars().next_back();
        is_apart(text[at + mark.len()..].chars().next())
            && before.is_none_or(|it| !it.is_whitespace())
    };
    if goes_before
        && let Some(at) = text.find(mark)
        && ends(&text, at)
        && !begins(&text, at)
    {
        text.replace_range(at..at + mark.len(), "");
    }
    if goes_after
        && let Some(at) = text.rfind(mark)
        && begins(&text, at)
        && !ends(&text, at)
    {
        text.replace_range(at..at + mark.len(), "");
    }
    text
}
