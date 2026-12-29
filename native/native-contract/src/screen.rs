//! What came out on the screen, against what was asked for.

use super::cover::{self, STRAY};
use super::{Driver, Mark, Painted, Seen, behind, contrast, over};
use native_frame::App;
use native_interaction::Part;
use native_interface::Kind;
use native_interface::aria::Role;
use native_surface::{Color, Family, Generic, Path, Point, Rect, Style};
use std::collections::HashMap;
use std::fmt::Debug;
use std::rc::Rc;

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
    /// A path, filled or stroked, as the triangles that cover it.
    Path(Area),
    /// A picture, over all of a box.
    Picture(Rect),
}

/// What a path covers, as whatever draws it is told: triangles, each in the path's color, let through by how much of
/// its pixels the path covers.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// The triangles. Where two in one color lie over each other, they cover once.
    pub triangles: Rc<[([Point; 3], Color)]>,
}

/// Letters that look alike.
#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    /// Each, and where it starts, on its baseline. What has no ink, such as a space, may be among them or not. It's
    /// the letter that is drawn, whatever was asked for, or `None` for a shape that stands for no letter alone.
    pub all: Vec<(Option<char>, Point)>,
    /// Their size.
    pub size: f32,
    /// Their color.
    pub color: Color,
    /// The family of the face they were drawn in, as the font names itself.
    pub family: String,
    /// The weight they were drawn at, 100 to 900.
    pub weight: u16,
    /// Whether they are italic.
    pub italic: bool,
}

/// How far off a letter or a box may be.
const NEAR: f32 = 0.6;

/// Finds each mark on the screen, in order, and returns which of what came out it is. What came out besides is let
/// be, but for a path: a field is the backend's own, and so is the line under a text. Of a path that has a fill and a
/// line, it's the last that is returned.
pub fn placed(marks: &[Mark], screen: &[Out], window: &Rect) -> Result<Vec<usize>, String> {
    let mut next = 0;
    let mut places = Vec::with_capacity(marks.len());
    for mark in marks {
        if let Mark::Path(path, paint, clip) = mark {
            let parts = (path, cover::parts(paint));
            next = path_from(next, parts, clip, (screen, window))?;
            places.push(next.saturating_sub(1));
            continue;
        }
        let mut left = match mark {
            Mark::Text(text) => wanted(text),
            _ => Vec::new(),
        };
        let is_seen = match mark {
            Mark::Fill(rect, _) => is_there(rect),
            Mark::Edge(rect, _, _, clip) => is_there(&rect.cut(clip)),
            Mark::Text(_) => !left.is_empty(),
            Mark::Picture(rect, clip) => is_there(&rect.cut(clip)),
            Mark::Path(..) => false,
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
            Mark::Picture(rect, clip) => {
                matches!(&out.what, Ink::Picture(own)
                    if is_same(own, rect) && is_same(&out.clip, clip))
            }
            Mark::Path(..) => false,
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
                (Mark::Picture(rect, _), _) => format!("a picture at {rect:?} didn't come out"),
                _ => "an edge didn't come out".to_owned(),
            });
        };
        no_stray(&screen[next..next + found], window)?;
        next += found;
        places.push(next);
        next += 1;
    }
    no_stray(&screen[next..], window)?;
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
    /// The families it may be drawn in, any of the stack's that a backend has, or any for a generic; its weight;
    /// and whether it's italic.
    family: Family,
    weight: u16,
    italic: bool,
    /// Whether its style's letters on its line are laid evenly, where that can be told.
    even: Option<bool>,
}

impl Wanted {
    fn is_in(&self, letters: &Letters) -> bool {
        let is_here = |(letter, at): &(Option<char>, Point)| {
            // Some fonts have other shapes for signs, by what stands beside them, and some name those by a private
            // character, as Inter does the plus between capitals.
            let known = letter.filter(|it| !('\u{e000}'..='\u{f8ff}').contains(it));
            let is_it = known.map_or(!self.letter.is_ascii_alphanumeric(), |it| it == self.letter);
            let is_near = (at.x - self.left).abs() < NEAR;
            is_it && is_near && at.y > self.line.0 && at.y < self.line.1
        };
        is_of(&letters.family, &self.family)
            && is_spaced_as(letters, &self.family, self.even)
            && is_heavy(letters.weight) == is_heavy(self.weight)
            && letters.italic == self.italic
            && (letters.size - self.size).abs() < 0.1
            && is_like(letters.color, self.color)
            && letters.all.iter().any(is_here)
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
        let even = evenness(text, &line.stops);
        // The last stop is the line's end.
        for ends in line.stops.windows(2) {
            let [(offset, x), (end, next)] = ends else {
                continue;
            };
            let (from, to) = (text.rect.left + x.min(*next), text.rect.left + x.max(*next));
            if to <= text.clip.left || from >= text.clip.right {
                continue;
            }
            // A letter with a mark may be drawn as one shape, which a font names as it likes.
            let mut own = text.text[*offset..*end].chars();
            let (Some(letter), None) = (own.next(), own.next()) else {
                continue;
            };
            let mut styles = text.styles.iter();
            let style = styles.find(|(range, _)| range.contains(offset));
            let is_plain = |style: &Style| {
                // The font for code joins signs, such as two dashes, into one that stands in for both.
                letter.is_ascii_alphanumeric()
                    || letter.is_ascii_graphic() && !style.family.is_monospace()
            };
            let at = text
                .styles
                .iter()
                .position(|(range, _)| range.contains(offset));
            let Some((_, style)) = style.filter(|(_, style)| is_plain(style)) else {
                continue;
            };
            all.push(Wanted {
                letter,
                left: text.rect.left + x,
                line: (top, bottom),
                size: style.size,
                color: text.color.unwrap_or(style.color),
                family: style.family.clone(),
                weight: style.weight.get(),
                italic: style.italic,
                even: at.and_then(|it| even.get(&it).copied()),
            });
        }
    }
    all
}

/// Finds each part of a painted path on the screen from a place on, in turn and with no other path before it, and
/// returns the place after the last.
fn path_from(
    next: usize,
    (path, parts): (&Path, impl Iterator<Item = cover::Part>),
    clip: &Rect,
    (screen, window): (&[Out], &Rect),
) -> Result<usize, String> {
    let shown = clip.cut(window);
    let mut next = next;
    for part in parts {
        // As good as nothing of it shows, so it may be left out, and any other that shows as little would pass for it.
        if part.shows(path, &shown) <= STRAY {
            continue;
        }
        let found = screen[next..].iter().position(|out| {
            matches!(&out.what, Ink::Path(area)
                if is_same(&out.clip, clip) && part.is_painted(area, path, &shown))
        });
        let Some(found) = found else {
            let (color, place) = (part.color, path.bounds());
            return Err(format!("{color:?} of a path in {place:?} didn't come out"));
        };
        no_stray(&screen[next..next + found], window)?;
        next += found + 1;
    }
    Ok(next)
}

/// Refuses a path among what came out unasked.
fn no_stray(besides: &[Out], window: &Rect) -> Result<(), String> {
    let stray = besides.iter().find_map(|out| match &out.what {
        Ink::Path(area) if cover::stray(area, &out.clip.cut(window)) > STRAY => cover::around(area),
        _ => None,
    });
    stray.map_or(Ok(()), |place| {
        Err(format!("a path came out unasked at {place:?}"))
    })
}

/// Whether a face's family is one a style asks for: one its stack names, or any where the stack ends in a generic,
/// since a backend falls back along the stack, and what a generic is drawn in is the system's to say.
fn is_of(face: &str, family: &Family) -> bool {
    match family {
        Family::Generic(_) => true,
        Family::Stack(names) => names
            .iter()
            .any(|it| it.eq_ignore_ascii_case(face) || Generic::from_css(it).is_some()),
    }
}

/// Whether letters drawn in a face that a generic stood for are spaced as that generic is: evenly for a monospace
/// one, else not. A face the stack names is the family asked for, whatever its spacing.
fn is_spaced_as(letters: &Letters, family: &Family, is_even: Option<bool>) -> bool {
    let is_named = family
        .names()
        .iter()
        .any(|it| it.eq_ignore_ascii_case(&letters.family));
    is_named || is_even.is_none_or(|it| it == family.is_monospace())
}

/// Whether each style's letters on a line are laid evenly, by how far a narrow letter and a wide one each reach to
/// the next, spaces counted; `None` for a style with no such pair on the line.
fn evenness(text: &Painted, stops: &[(usize, f32)]) -> HashMap<usize, bool> {
    let mut seen: HashMap<usize, (Option<f32>, Option<f32>)> = HashMap::new();
    for pair in stops.windows(2) {
        let [(offset, x), (_, next)] = pair else {
            continue;
        };
        let Some(letter) = text.text[*offset..].chars().next() else {
            continue;
        };
        let Some(style) = text
            .styles
            .iter()
            .position(|(range, _)| range.contains(offset))
        else {
            continue;
        };
        let (narrow, wide) = seen.entry(style).or_default();
        if "il.,:;'|!".contains(letter) {
            *narrow = Some(next - x);
        } else if "mwMW".contains(letter) {
            *wide = Some(next - x);
        }
    }
    let even = |(narrow, wide): (Option<f32>, Option<f32>)| Some(narrow? + 1.0 >= wide?);
    seen.into_iter()
        .filter_map(|(style, it)| Some((style, even(it)?)))
        .collect()
}

/// Whether a weight is drawn heavy: a face may only have a regular and a bold, so a weight is told apart only on
/// which side of 600 it falls.
const fn is_heavy(weight: u16) -> bool {
    weight >= 600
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
    let mut both = one.parts().into_iter().zip(other.parts());
    both.all(|(one, other)| one.abs_diff(other) <= 2)
}

/// The least contrast of a glyph that names a button with what is behind it (WCAG 1.4.11).
const GLYPH: f32 = 3.0;
/// How far a text may reach out of the place of what it names.
const SLACK: f32 = 2.0;

/// What is painted at a place in a control's own way: a glyph that lies in its place, as whether a person sees it. It
/// is cut off by nothing but what cuts off the control, and has the least contrast of a glyph (WCAG 1.4.11) with what
/// was painted there before it. One in the part of the control that is scrolled out of view is as it should be, and one of
/// which nothing shows where the control does, as what is scrolled away under a dialog's foot, isn't the control's: `None`.
fn glyph(marks: &[Mark], (index, mark): (usize, &Mark), rect: &Rect, shown: &Rect) -> Option<bool> {
    let Mark::Path(path, paint, clip) = mark else {
        return None;
    };
    let whole = path.bounds().filter(|own| is_in(own, rect))?;
    let own = whole.cut(shown);
    if !is_there(&own) {
        // As much of the button shows as has no glyph in it.
        return Some(true);
    }
    if !is_there(&own.cut(clip)) {
        return None;
    }
    let ink = paint.fill.or(paint.stroke.map(|it| it.color));
    let ground = behind(&marks[..index], own.center());
    let is_told = ink
        .zip(ground)
        .is_some_and(|(ink, ground)| contrast(over(ink, ground), ground) >= GLYPH);
    Some(is_told && is_same(&own.cut(clip), &own))
}

fn is_in(inner: &Rect, outer: &Rect) -> bool {
    inner.left >= outer.left - SLACK
        && inner.top >= outer.top - SLACK
        && inner.right <= outer.right + SLACK
        && inner.bottom <= outer.bottom + SLACK
}

/// A control that a person uses somewhere else than where they see it. Its name, or what of it is painted, has to
/// lie in its place, and a field has its edge there. A glyph of a button is seen, whatever words stand beside it.
pub(super) fn apart<A: App<Id: Debug>>(window: &impl Driver<A>) -> Option<String> {
    let app = window.app();
    let page = window.used();
    let is_framed = |it: &Seen<A::Id>| {
        let mut marks = app.marks.iter();
        marks.any(|mark| matches!(mark, Mark::Edge(edge, ..) if is_in(edge, &it.rect) && is_in(&it.rect, edge)))
    };
    let is_away = |it: &&Seen<A::Id>| {
        let Some(control) = page.find(&it.id) else {
            return false;
        };
        let name = match (&it.part, &control.kind) {
            (Part::Whole, kind) if kind.takes_text() => return !is_framed(it),
            // As a field does, a choice may show its frame alone, with its value in it.
            (Part::Whole, Kind::Choice { .. } | Kind::Select { .. }) if is_framed(it) => {
                return false;
            }
            // The tabs say by themselves what they are, and their name is for a tool.
            (Part::Whole, Kind::Choice { .. }) if control.aria_role() == Role::TabList => {
                return false;
            }
            // A slider shows its thumb, and is told by its name. Where the page's edge cuts it, what is left of the thumb has
            // another shape.
            (Part::Whole, Kind::Slider(_)) => {
                let is_whole = it.shown.height() > it.rect.height() - SLACK;
                return is_whole && !has_thumb(&app.marks, &it.rect);
            }
            (Part::Whole, Kind::Inert) | (Part::Key(_) | Part::List, _) => return false,
            (Part::Option(index), Kind::Choice { options, .. }) => options[*index].0.as_str(),
            (Part::Option(index), Kind::Select { options, .. } | Kind::Menu { options }) => {
                options[*index].name.as_str()
            }
            _ => &*control.name,
        };
        let mut texts = app.marks.iter().filter_map(|mark| match mark {
            Mark::Text(text) => Some(text),
            _ => None,
        });
        // A button may show a glyph instead, and is told by its name.
        let is_button = matches!(
            (&it.part, &control.kind),
            (
                Part::Whole,
                Kind::Button(_) | Kind::Link(_) | Kind::Check { .. } | Kind::Menu { .. }
            )
        );
        let marks = app.marks.iter().enumerate().filter(|_| is_button);
        let glyphs = marks.filter_map(|mark| glyph(&app.marks, mark, &it.rect, &it.shown));
        let glyphs: Vec<bool> = glyphs.collect();
        // Over one that a dialog covers lie the dialog's own, so of those it is enough that one is seen.
        if page.covers(&it.id) {
            if glyphs.contains(&true) {
                return false;
            }
        } else if !glyphs.is_empty() {
            return glyphs.contains(&false);
        }
        !texts.any(|text| named(text, name).iter().any(|own| is_in(own, &it.rect)))
    };
    let seen = app.drawn.iter().filter(|it| it.shown.height() > 1.0);
    let away = seen.into_iter().find(is_away)?;
    let (id, rect) = (&away.id, away.rect);
    Some(format!(
        "{id:?} is used at {rect:?}, and isn't painted there to be seen"
    ))
}

/// Where a text says a name, or the start of one, on each line that it does.
fn named(text: &Painted, name: &str) -> Vec<Rect> {
    let own = text.text.trim();
    if !own.is_empty() && name.starts_with(own) {
        return vec![text.rect];
    }
    // A row says more than its name, in other words.
    let start = own.split("  ").next().unwrap_or(own);
    let (name, is_start) = if !start.is_empty() && name.starts_with(start) {
        (start, true)
    } else {
        (name, false)
    };
    let mut places = Vec::new();
    for (from, _) in text.text.match_indices(name) {
        let range = from..from + name.len();
        for line in &text.lines {
            let stops = line
                .stops
                .iter()
                .filter(|(at, _)| *at >= range.start && *at <= range.end);
            let across: Vec<f32> = stops.map(|(_, x)| *x).collect();
            if let [first, .., last] = across[..] {
                let at = text.rect.corner();
                places.push(Rect::new(first, line.top, last, line.bottom).moved(at.x, at.y));
            }
        }
        if is_start {
            break;
        }
    }
    places
}

/// Where a text's letters stand, as much of it as shows: each of its lines, where there are several, since another text may
/// follow the last word of a short one.
fn lines_of(text: &Painted) -> Vec<Rect> {
    if text.lines.len() < 2 {
        return vec![text.rect.cut(&text.clip)];
    }
    let lines = text.lines.iter().filter_map(|line| {
        let across = line.stops.iter().map(|(_, x)| *x);
        let left = across.clone().reduce(f32::min)?;
        let right = across.reduce(f32::max)?;
        let place = Rect::new(left, line.top, right, line.bottom);
        Some(place.moved(text.rect.left, text.rect.top).cut(&text.clip))
    });
    lines.collect()
}

/// Two texts that are painted over each other, where nothing lies between them.
pub(super) fn crossed(marks: &[Mark]) -> Option<(String, String)> {
    let mut seen: Vec<(usize, &Painted, Vec<Rect>)> = Vec::new();
    let mut fills: Vec<(usize, &Rect)> = Vec::new();
    for (place, mark) in marks.iter().enumerate() {
        match mark {
            Mark::Fill(rect, color) if color.parts()[3] == 255 => fills.push((place, rect)),
            Mark::Text(text) => {
                let own = lines_of(text);
                let crosses = |(before, other, lines): &&(usize, &Painted, Vec<Rect>)| {
                    // What is selected is painted again, in its place.
                    if other.text == text.text && other.rect == text.rect {
                        return false;
                    }
                    let shared = own
                        .iter()
                        .flat_map(|own| lines.iter().map(|it| own.cut(it)));
                    let mut shared = shared.filter(|it| it.width() > 2.0 && it.height() > 4.0);
                    shared.any(|shared| {
                        let is_between = |(fill, over): &(usize, &Rect)| {
                            fill > before && over.cut(&shared) == shared
                        };
                        !fills.iter().any(is_between)
                    })
                };
                if let Some((_, other, _)) = seen.iter().find(crosses) {
                    return Some((other.text.clone(), text.text.clone()));
                }
                if own.iter().any(is_there) {
                    seen.push((place, text, own));
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether a slider's thumb is painted in its place. That is round, and at least twice as high as all of the track, or upright, as
/// high as the slider and less than a third as wide. It is measured by the track, since a slider is as high as a finger needs, however
/// small the letters are. A track may be of many parts, some of them round, as the dots of a silence are. An upright in the color that
/// the slider stands on is a gap in its track, and no thumb.
fn has_thumb(marks: &[Mark], place: &Rect) -> bool {
    let fills: Vec<&Rect> = marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Fill(fill, _) if is_in(fill, place) => Some(fill),
            _ => None,
        })
        .collect();
    let is_own = |mark: &Mark| matches!(mark, Mark::Fill(fill, _) if is_in(fill, place));
    let first = marks.iter().position(is_own).unwrap_or(marks.len());
    let ground = behind(&marks[..first], place.center());
    let is_seen = |it: &Rect| {
        let is_it = |mark: &Mark| matches!(mark, Mark::Fill(fill, color) if fill == it && Some(*color) != ground);
        marks.iter().any(is_it)
    };
    let is_upright = |it: &Rect| {
        it.height() >= place.height() - 1.0
            && it.width() > 0.0
            && it.width() * 3.0 < it.height()
            && is_seen(it)
    };
    let is_disc = |it: &Rect| {
        // What is around the thumb, as while it is held, has the same middle.
        let is_around = |other: &Rect| {
            let off = (other.center().x - it.center().x).abs();
            off < 0.5 && other.height() > it.height()
        };
        let others = fills.iter().filter(|other| **other != it);
        let mut track = others.filter(|other| !is_around(other)).peekable();
        let has_track = track.peek().is_some();
        is_round(it) && has_track && track.all(|other| it.height() >= 2.0 * other.height())
    };
    fills.iter().any(|it| is_upright(it) || is_disc(it))
}

/// Whether a fill is as wide as it is high, but for what its place takes of that by rounding.
fn is_round(fill: &Rect) -> bool {
    (fill.width() - fill.height()).abs() < 0.01
}

#[cfg(test)]
mod tests {
    use super::{Area, Ink, Out, crossed, has_thumb, is_round, placed};
    use crate::{Mark, Painted};
    use native_surface::{Color, FillRule, Line, Paint, Path, Point, Rect};

    /// A text with these lines, each as wide as this.
    fn text(said: &str, at: Point, lines: &[f32]) -> Mark {
        let wide = lines.iter().copied().fold(0.0, f32::max);
        let high = 20.0 * lines.len() as f32;
        let line = |(index, wide): (usize, &f32)| {
            let top = 20.0 * index as f32;
            Line {
                top,
                bottom: top + 20.0,
                stops: vec![(0, 0.0), (1, *wide)],
                hard: false,
            }
        };
        Mark::Text(Painted {
            text: said.to_owned(),
            rect: Rect::sized(at, wide, high),
            clip: Rect::new(0.0, 0.0, 400.0, 400.0),
            lines: lines.iter().enumerate().map(line).collect(),
            color: None,
            styles: Vec::new(),
            inks: Vec::new(),
        })
    }

    /// A word may follow the last word of a text that goes on over several lines, and stand over none of them.
    #[test]
    fn a_text_is_as_wide_on_each_line_as_its_letters_are() {
        let name = || text("a long name", Point::new(10.0, 10.0), &[200.0, 60.0]);
        for (left, top, is_over) in [
            (80.0, 30.0, false),
            (60.0, 30.0, true),
            (80.0, 10.0, true),
            (80.0, 50.0, false),
        ] {
            let status = text("Failed", Point::new(left, top), &[40.0]);
            let found = crossed(&[name(), status]);
            assert_eq!(found.is_some(), is_over, "at {left}, {top}");
        }
    }

    /// Two shapes scrolled away but for a sliver, and one of them left out, which a backend may do. What is drawn between
    /// them is found still.
    #[test]
    fn a_sliver_that_is_left_out_is_not_taken_for_the_next_one() {
        let ink = Color::new(0, 0, 0);
        let clip = Rect::new(0.0, 0.0, 100.0, 100.0);
        // A box that shows an eighth of a pixel high.
        let corners = |left: f32| {
            let (right, top, bottom) = (left + 6.0, -9.85, 0.15);
            [(left, top), (right, top), (right, bottom), (left, bottom)]
                .map(|(x, y)| Point::new(x, y))
        };
        let sliver = |left: f32| {
            let [a, b, c, d] = corners(left);
            let path = Path::new()
                .move_to(a)
                .line_to(b)
                .line_to(c)
                .line_to(d)
                .close();
            Mark::Path(path, Paint::fill(ink, FillRule::NonZero), clip)
        };
        let ground = Rect::new(20.0, 0.0, 40.0, 8.0);
        let marks = [sliver(0.0), Mark::Fill(ground, ink), sliver(20.0)];
        let [a, b, c, d] = corners(20.0);
        let second = Area {
            triangles: [([a, b, c], ink), ([a, c, d], ink)].into(),
        };
        let out = |what| Out { clip, what };
        let screen = [out(Ink::Fill(ground, ink)), out(Ink::Path(second))];
        assert_eq!(placed(&marks, &screen, &clip).map(|it| it.len()), Ok(3));
    }

    #[test]
    fn a_thumb_is_round_wherever_it_stands() {
        let at = |left: f32, high: f32| Rect::sized(Point::new(left, 0.37), 15.0, high);
        for step in 0..1000 {
            let left = step as f32 * 1.237;
            assert!(
                is_round(&at(left, 15.0)) && !is_round(&at(left, 6.0)),
                "{left}"
            );
        }
    }

    /// Of a slider 200 wide and 30 high, with the middle of each part at 15.
    #[test]
    fn a_thumb_stands_over_its_track() {
        let place = Rect::new(0.0, 0.0, 200.0, 30.0);
        let part = |middle: f32, wide: f32, high: f32| {
            let corner = Point::new(middle - wide / 2.0, 15.0 - high / 2.0);
            Mark::Fill(Rect::sized(corner, wide, high), Color::new(9, 9, 9))
        };
        let track = || part(100.0, 184.0, 6.0);
        let row = |heights: [f32; 3]| (0..48).map(move |it| (it, heights[it % 3]));
        let bars = |heights| row(heights).map(|(it, high)| part(8.0 + it as f32 * 4.0, 2.0, high));
        let dots = [2.0, 2.0, 2.0];
        let sound = [2.0, 9.0, 27.0];
        let with = |track: Vec<Mark>, thumb: Vec<Mark>| -> Vec<Mark> {
            track.into_iter().chain(thumb).collect()
        };
        let white = Color::new(255, 255, 255);
        let page = || Mark::Fill(place.inset(-50.0, -50.0), white);
        let gap = || Mark::Fill(Rect::new(56.0, 0.0, 64.0, 30.0), white);
        let cases: [(&str, bool, Vec<Mark>); 13] = [
            ("a disc", true, vec![track(), part(60.0, 16.0, 16.0)]),
            ("half way", true, vec![track(), part(100.0, 16.0, 16.0)]),
            (
                "one that is held",
                true,
                vec![track(), part(60.0, 24.0, 24.0), part(60.0, 16.0, 16.0)],
            ),
            (
                "an upright over a sound",
                true,
                with(bars(sound).collect(), vec![part(60.0, 5.0, 30.0)]),
            ),
            (
                "one over a silence",
                true,
                with(bars(dots).collect(), vec![part(60.0, 5.0, 30.0)]),
            ),
            ("nothing", false, vec![]),
            ("a track alone", false, vec![track()]),
            (
                "a disc no higher than the track",
                false,
                vec![track(), part(60.0, 6.0, 6.0)],
            ),
            ("a silence alone", false, bars(dots).collect()),
            ("a sound alone, with its dots", false, bars(sound).collect()),
            (
                "an upright as high as a bar",
                false,
                with(bars(sound).collect(), vec![part(60.0, 5.0, 27.0)]),
            ),
            (
                "a gap in the sound, without a thumb in it",
                false,
                with(vec![page()], with(bars(sound).collect(), vec![gap()])),
            ),
            (
                "one with its thumb",
                true,
                with(
                    vec![page()],
                    with(bars(sound).collect(), vec![gap(), part(60.0, 5.0, 30.0)]),
                ),
            ),
        ];
        for (case, is_there, marks) in cases {
            assert_eq!(has_thumb(&marks, &place), is_there, "{case}");
        }
    }
}
