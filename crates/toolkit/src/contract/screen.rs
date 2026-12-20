//! What came out on the screen, against what was asked for.

use super::{Mark, Painted};
use crate::{Color, Point, Rect, Style};

/// Something on the screen, as whatever draws it is told.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    /// What of the window it shows in.
    pub clip: Rect,
    /// What it is.
    pub what: Ink,
}

/// What is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    /// A filled box.
    Fill(Rect, Color),
    /// A box's edge, and how wide it is.
    Edge(Rect, f32, Color),
    /// Letters.
    Letters(Letters),
}

/// Letters that look alike.
#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    /// Where each starts, on its baseline. What has no ink, such as a space, may be among them or not.
    pub starts: Vec<Point>,
    /// Their size.
    pub size: f32,
    /// Their color.
    pub color: Color,
    /// Whether every one is as wide as the next.
    pub code: bool,
    /// Whether they are heavy.
    pub strong: bool,
    /// Whether they lean.
    pub lean: bool,
}

/// How far off a letter or a box may be.
const NEAR: f32 = 0.6;

/// Finds each mark on the screen, in order, and returns which of what came out it is. What came out besides is let
/// be: a field is the backend's own, and so is the line under a text.
pub fn placed(marks: &[Mark], screen: &[Out]) -> Result<Vec<usize>, String> {
    let mut next = 0;
    let mut places = Vec::with_capacity(marks.len());
    for mark in marks {
        let mut left = match mark {
            Mark::Text(text) => wanted(text),
            _ => Vec::new(),
        };
        let is_seen = match mark {
            Mark::Fill(rect, _) => is_there(rect),
            Mark::Edge(rect, _, _, clip) => is_there(&rect.cut(clip)),
            Mark::Text(_) => !left.is_empty(),
        };
        if !is_seen {
            places.push(next);
            continue;
        }
        let found = screen[next..].iter().position(|out| match mark {
            Mark::Fill(rect, color) => {
                matches!(&out.what, Ink::Fill(own, ink)
                    if is_same(&own.cut(&out.clip), rect) && is_like(*ink, *color))
            }
            Mark::Edge(rect, width, color, clip) => {
                matches!(&out.what, Ink::Edge(own, wide, ink)
                    if is_same(own, rect) && is_same(&out.clip, clip)
                        && (wide - width).abs() < 0.1 && is_like(*ink, *color))
            }
            Mark::Text(text) => {
                if let Ink::Letters(letters) = &out.what
                    && is_same(&out.clip, &text.clip)
                {
                    left.retain(|letter| !letter.is_in(letters));
                }
                left.is_empty()
            }
        });
        let Some(found) = found else {
            return Err(match (mark, left.first()) {
                (Mark::Text(text), Some(letter)) => format!(
                    "{} of the letters of {:?} didn't come out, the first of them {:?} at {letter:?}",
                    left.len(),
                    text.text,
                    letter.letter
                ),
                (Mark::Fill(rect, color), _) => format!("{color:?} at {rect:?} didn't come out"),
                _ => "an edge didn't come out".to_owned(),
            });
        };
        next += found;
        places.push(next);
        next += 1;
    }
    Ok(places)
}

/// A letter that has to be on the screen.
#[derive(Debug)]
struct Wanted {
    letter: char,
    /// Where it starts, and the line it's in.
    left: f32,
    line: (f32, f32),
    size: f32,
    color: Color,
    /// Whether it's code, strong, and lean.
    looks: [bool; 3],
}

impl Wanted {
    fn is_in(&self, letters: &Letters) -> bool {
        let looks = [letters.code, letters.strong, letters.lean];
        let is_here = |at: &Point| {
            (at.x - self.left).abs() < NEAR && at.y > self.line.0 && at.y < self.line.1
        };
        looks == self.looks
            && (letters.size - self.size).abs() < 0.1
            && is_like(letters.color, self.color)
            && letters.starts.iter().any(is_here)
    }
}

/// The letters of a text that show at all. A text whose letters aren't all Latin may take them from a font that
/// has only one look, and from one that joins them, so only where they are is asked of those.
fn wanted(text: &Painted) -> Vec<Wanted> {
    let mut all = Vec::new();
    for line in &text.lines {
        let (top, bottom) = (text.rect.top + line.top, text.rect.top + line.bottom);
        if bottom <= text.clip.top || top >= text.clip.bottom {
            continue;
        }
        // The last stop is the line's end.
        let stops = line.stops.split_last().map_or(&[][..], |(_, stops)| stops);
        for (offset, x) in stops {
            let Some(letter) = text.text[*offset..].chars().next() else {
                continue;
            };
            let mut styles = text.styles.iter();
            let style = styles.find(|(range, _)| range.contains(offset));
            let is_plain = |style: &Style| {
                // The font for code joins signs, such as two dashes, into one that stands in for both.
                letter.is_ascii_alphanumeric() || letter.is_ascii_graphic() && !style.code
            };
            let Some((_, style)) = style.filter(|(_, style)| is_plain(style)) else {
                continue;
            };
            all.push(Wanted {
                letter,
                left: text.rect.left + x,
                line: (top, bottom),
                size: style.size,
                color: text.color.unwrap_or(style.color),
                looks: [style.code, style.strong, style.lean],
            });
        }
    }
    all
}

fn is_there(rect: &Rect) -> bool {
    rect.width() > 0.0 && rect.height() > 0.0
}

fn is_same(one: &Rect, other: &Rect) -> bool {
    let ends = |it: &Rect| [it.left, it.top, it.right, it.bottom];
    let mut both = ends(one).into_iter().zip(ends(other));
    both.all(|(one, other)| (one - other).abs() < 0.1)
}

/// Colors that are kept multiplied by how much they cover come back a little off.
fn is_like(one: Color, other: Color) -> bool {
    let parts = |it: Color| [it.0, it.1, it.2, it.3];
    let mut both = parts(one).into_iter().zip(parts(other));
    both.all(|(one, other)| one.abs_diff(other) <= 2)
}

/// Two texts that are painted over each other, where nothing lies between them.
pub(super) fn crossed(marks: &[Mark]) -> Option<(String, String)> {
    let mut seen: Vec<(usize, &Painted, Rect)> = Vec::new();
    let mut fills: Vec<(usize, &Rect)> = Vec::new();
    for (place, mark) in marks.iter().enumerate() {
        match mark {
            Mark::Fill(rect, color) if color.3 == 255 => fills.push((place, rect)),
            Mark::Text(text) => {
                let own = text.rect.cut(&text.clip);
                let crosses = |(before, other, rect): &&(usize, &Painted, Rect)| {
                    let shared = own.cut(rect);
                    let is_between = |(fill, over): &(usize, &Rect)| {
                        fill > before && over.cut(&shared) == shared
                    };
                    // What is selected is painted again, in its place.
                    (other.text != text.text || other.rect != text.rect)
                        && shared.width() > 2.0
                        && shared.height() > 4.0
                        && !fills.iter().any(is_between)
                };
                if let Some((_, other, _)) = seen.iter().find(crosses) {
                    return Some((other.text.clone(), text.text.clone()));
                }
                if is_there(&own) {
                    seen.push((place, text, own));
                }
            }
            _ => {}
        }
    }
    None
}
