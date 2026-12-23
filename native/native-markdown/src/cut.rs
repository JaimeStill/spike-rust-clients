//! Cuts a long block into pieces, each a block of its own, so that no more of it has to be laid out than shows.
//!
//! A piece ends where a line or a row does, or at the end of a word, and says how the next goes on from it ([`Joint`]).
//! Where it ends follows from what stands before that and a few letters after, so what has arrived stays where it is as
//! more does. This is the last thing done to what was read: a handle that is cited is a link before anything is cut.

use crate::builder::Rooted;
use crate::text::Text;
use crate::{Block, Joint, Kind, Longest, Piece};
use std::cmp::Reverse;
use std::ops::Range;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// How many bytes of a block stay together: what a frame lays out in some 2 ms, on either backend. A piece goes on to the
/// end of the word after that.
pub const MOST: usize = 4 << 10;
/// How many more bytes a word's end is looked for in, before the word is cut.
const OVER: usize = 256;
/// How many lines or rows stay together.
pub const TOGETHER: usize = 32;
/// How many of a column's longest cells, and of those with its longest words, are measured beside its first ones.
const LONGEST: usize = 6;

/// Cuts those that are long. What isn't stays as it is.
pub fn cut(found: Vec<Rooted>) -> Vec<Rooted> {
    if !found.iter().any(|(_, block)| is_long(block)) {
        return found;
    }
    let mut cut = Vec::with_capacity(found.len());
    for (root, block) in found {
        if is_long(&block) {
            cut.extend(pieces(block).into_iter().map(|piece| (root, piece)));
        } else {
            cut.push((root, block));
        }
    }
    cut
}

fn size<'a>(texts: impl IntoIterator<Item = &'a Text>) -> usize {
    texts.into_iter().map(|text| text.as_str().len()).sum()
}

fn is_long(block: &Block) -> bool {
    match &block.kind {
        Kind::Paragraph(text) => text.as_str().len() > MOST,
        Kind::Code { lines, .. } | Kind::Lines(lines) => {
            lines.len() > TOGETHER || size(lines) > MOST
        }
        Kind::Table { rows, .. } => rows.len() > TOGETHER || size(rows.iter().flatten()) > MOST,
        Kind::Title(_) | Kind::Heading(..) | Kind::Image { .. } | Kind::Rule => false,
    }
}

fn pieces(block: Block) -> Vec<Block> {
    let Block {
        kind,
        marker,
        depth,
        quotes,
        close,
        source,
        ..
    } = block;
    let kinds: Vec<(Joint, Kind)> = match kind {
        Kind::Paragraph(text) => {
            let texts = split(text).into_iter();
            texts
                .map(|(joint, text)| (joint, Kind::Paragraph(text)))
                .collect()
        }
        Kind::Code { language, lines } => {
            let code = |lines| Kind::Code {
                language: language.clone(),
                lines,
            };
            let packed = pack(split_lines(lines), |line| size([line])).into_iter();
            packed.map(|(joint, lines)| (joint, code(lines))).collect()
        }
        Kind::Lines(lines) => {
            let packed = pack(split_lines(lines), |line| size([line])).into_iter();
            packed
                .map(|(joint, lines)| (joint, Kind::Lines(lines)))
                .collect()
        }
        Kind::Table { columns, rows, .. } => {
            let rows = rows.into_iter().map(|row| (Joint::Line, row));
            let packed = pack(rows, |row| size(row));
            let longest = longest(&packed);
            let mut above = 0;
            let mut piece = |(joint, rows): (Joint, Vec<Vec<Text>>)| {
                let first = above;
                above += rows.len();
                let kind = Kind::Table {
                    columns: columns.clone(),
                    rows,
                    above: first,
                    longest: Some(longest.clone()),
                };
                (joint, kind)
            };
            packed.into_iter().map(&mut piece).collect()
        }
        kind => vec![(Joint::Apart, kind)],
    };
    let after: Vec<Joint> = kinds.iter().skip(1).map(|(joint, _)| *joint).collect();
    let mut marker = marker;
    let whole = kinds.into_iter().enumerate();
    whole
        .map(|(number, (joint, kind))| {
            let is_first = number == 0;
            let mut piece = Block {
                kind,
                marker: marker.take(),
                depth,
                quotes,
                close: close || !is_first,
                source,
                piece: Piece {
                    number,
                    before: if is_first { Joint::Apart } else { joint },
                    after: after.get(number).copied().unwrap_or_default(),
                },
            };
            if !is_first {
                let first = piece.texts().next().map(Text::start);
                piece.source = first.unwrap_or(source);
            }
            piece
        })
        .collect()
}

/// Puts what goes on in a line of its own together, as many as may be. What goes on within a line starts a piece.
fn pack<T>(
    all: impl IntoIterator<Item = (Joint, T)>,
    size: impl Fn(&T) -> usize,
) -> Vec<(Joint, Vec<T>)> {
    let mut packed: Vec<(Joint, Vec<T>)> = Vec::new();
    let mut bytes = 0;
    for (joint, one) in all {
        let own = size(&one);
        match packed.last_mut() {
            Some((_, last))
                if joint == Joint::Line && last.len() < TOGETHER && bytes + own <= MOST =>
            {
                last.push(one);
                bytes += own;
            }
            _ => {
                packed.push((joint, vec![one]));
                bytes = own;
            }
        }
    }
    packed
}

fn split_lines(lines: Vec<Text>) -> impl Iterator<Item = (Joint, Text)> {
    lines.into_iter().flat_map(|line| {
        // Most are short, and there may be very many.
        let (short, mut parts) = if line.as_str().len() <= MOST {
            (Some((Joint::Line, line)), Vec::new())
        } else {
            (None, split(line))
        };
        if let Some((joint, _)) = parts.first_mut() {
            *joint = Joint::Line;
        }
        short.into_iter().chain(parts)
    })
}

/// A text as pieces, and how each goes on from the one before it.
fn split(mut text: Text) -> Vec<(Joint, Text)> {
    let letters = text.as_str();
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some((end, next)) = end_of(&letters[from..]) {
        parts.push(from..from + end);
        from += next;
    }
    if parts.is_empty() {
        return vec![(Joint::Apart, text)];
    }
    parts.push(from..letters.len());
    let starts: Vec<usize> = parts.iter().skip(1).map(|part| part.start).collect();
    text.cut_links(&starts);
    let mut end = 0;
    let parts = parts.into_iter().map(|part| {
        let joint = if part.start == end {
            Joint::Within
        } else {
            Joint::Line
        };
        end = part.end;
        (joint, text.slice(part))
    });
    parts.collect()
}

/// Whether a line may break after it, as it may not after a space that keeps two words together.
fn is_space(letter: char) -> bool {
    letter.is_whitespace() && !matches!(letter, '\u{a0}' | '\u{202f}' | '\u{2007}')
}

/// Whether a letter starts there, and none goes on that is made of several code points.
fn is_between_letters(letters: &str, at: usize) -> bool {
    letters.is_char_boundary(at)
        && GraphemeCursor::new(at, letters.len(), true).is_boundary(letters, 0) == Ok(true)
}

/// Where the first piece of some letters ends and the next starts, if there is more than one: at the first end of a word
/// after [`MOST`]. That is where the last line that shows of a text ends as it arrives, so that no letter of it moves when
/// more comes. A line break there stands between the two, and in neither.
fn end_of(letters: &str) -> Option<(usize, usize)> {
    if letters.len() <= MOST {
        return None;
    }
    let start = letters.ceil_char_boundary(MOST);
    let limit = letters.floor_char_boundary(MOST + OVER);
    let mut before = letters[..start].chars().next_back();
    for (at, letter) in letters[start..].char_indices() {
        let at = start + at;
        if at > limit {
            break;
        }
        if before.is_some_and(is_space) && !is_space(letter) && is_between_letters(letters, at) {
            let spaces = letters[..at].trim_end_matches(is_space).len();
            let line = letters[spaces..at].rfind('\n').map(|line| spaces + line);
            // A break that all of this starts with has nothing before it to be the piece that it ends.
            let line = line.filter(|line| *line > 0);
            return Some(line.map_or((at, at), |line| (line, line + 1)));
        }
        before = Some(letter);
    }
    if letters.len() <= MOST + OVER {
        // The word may end yet.
        return None;
    }
    // Between two words that have no space between them, as in Chinese, or else between two letters.
    let first = (start..=limit).find(|at| is_between_letters(letters, *at));
    let Some(first) = first else {
        let mut cursor = GraphemeCursor::new(limit, letters.len(), true);
        let next = cursor.next_boundary(letters, 0).ok().flatten()?;
        return (next < letters.len()).then_some((next, next));
    };
    let words = letters[first..limit].split_word_bound_indices().skip(1);
    let words = words.map(|(at, _)| first + at);
    let end = words.filter(|at| is_between_letters(letters, *at)).last();
    let end = end.or_else(|| {
        (first..=limit)
            .rev()
            .find(|at| is_between_letters(letters, *at))
    })?;
    Some((end, end))
}

/// Of each column, the cells that say how wide it is: those of the first piece, which show together before there is a
/// second, and of all others the longest, and those with the longest words. How long is a guess, since no font is known
/// here, so a cell may prove a little wider than all of these.
fn longest(pieces: &[(Joint, Vec<Vec<Text>>)]) -> Longest {
    let mut rows = pieces.iter().map(|(_, rows)| rows);
    let first = rows.next().map_or(&[][..], Vec::as_slice);
    let columns = first.first().map_or(0, Vec::len);
    let column = |column: usize| {
        let cell = |row: &Vec<Text>| row.get(column).cloned();
        let mut cells: Vec<Text> = first.iter().filter_map(cell).collect();
        for length in [breadth as fn(&str) -> usize, longest_word] {
            let mut most: Vec<(usize, &Text)> = Vec::new();
            for text in rows.clone().flatten().filter_map(|row| row.get(column)) {
                let long = length(text.as_str());
                let is_full = most.len() == LONGEST;
                if is_full && most.last().is_some_and(|(least, _)| long <= *least)
                    || most.iter().any(|(_, own)| own.as_str() == text.as_str())
                {
                    continue;
                }
                most.push((long, text));
                most.sort_by_key(|(long, _)| Reverse(*long));
                most.truncate(LONGEST);
            }
            cells.extend(most.into_iter().map(|(_, text)| text.clone()));
        }
        cells
    };
    (0..columns).map(column).collect()
}

/// About how wide letters are, in quarters of a usual one.
fn breadth(letters: &str) -> usize {
    let one = |letter: char| match letter {
        'f' | 'i' | 'j' | 'l' | 'r' | 't' | '1' | 'I' | ' ' | '.' | ',' | ':' | ';' | '\''
        | '|' | '!' | '(' | ')' | '[' | ']' => 2,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 6,
        'A'..='Z' => 5,
        '\u{1100}'.. => 8,
        _ => 4,
    };
    letters.chars().map(one).sum()
}

fn longest_word(letters: &str) -> usize {
    letters.split_whitespace().map(breadth).max().unwrap_or(0)
}
