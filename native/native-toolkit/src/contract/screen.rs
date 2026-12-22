//! What came out on the screen, against what was asked for.

use super::{Mark, Painted, Seen, Watched, behind, contrast, over};
use crate::toolkit::Part;
use crate::{App, Color, Family, Generic, Paint, Path, Point, Rect, Style};
use native_controls::Kind;
use std::collections::HashMap;
use std::fmt::Debug;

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
}

/// What a path covers, as whatever draws it is told: triangles in one color.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// The triangles.
    pub triangles: Vec<[Point; 3]>,
    /// Their color.
    pub color: Color,
}

impl Area {
    /// Whether a place is inside one of its triangles.
    pub fn covers(&self, at: Point) -> bool {
        let side = |a: Point, b: Point| (b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x);
        self.triangles.iter().any(|&[a, b, c]| {
            let sides = [side(a, b), side(b, c), side(c, a)];
            sides.iter().all(|it| *it >= 0.0) || sides.iter().all(|it| *it <= 0.0)
        })
    }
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
            Mark::Path(path, _, clip) => path.bounds().is_some_and(|it| is_there(&it.cut(clip))),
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
            Mark::Path(path, paint, clip) => {
                matches!(&out.what, Ink::Path(area)
                    if is_same(&out.clip, clip) && is_painted(area, path, paint, clip))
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
                (Mark::Path(path, paint, _), _) => {
                    format!("{paint:?} of a path in {:?} didn't come out", path.bounds())
                }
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
        // The last stop is the line's end.
        let even = evenness(text, &line.stops);
        let stops = line.stops.split_last().map_or(&[][..], |(_, stops)| stops);
        for (offset, x) in stops {
            let Some(letter) = text.text[*offset..].chars().next() else {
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

/// How far from an outline a place has to be for a fill to say surely whether it is in or out: a backend smooths
/// an edge over a pixel.
const EDGE: f32 = 0.75;

/// Whether an area is the first part of how a path is painted: its fill where it has one, covering every place the
/// rule says is inside and none it says is outside, away from the edges; else its stroke, covering the outline. Only
/// what the clip shows is asked about.
pub fn is_painted(area: &Area, path: &Path, paint: &Paint, clip: &Rect) -> bool {
    let outlines = path.outlines(0.05);
    let edges = || {
        let each = outlines
            .iter()
            .map(|it| it.iter().zip(it.iter().cycle().skip(1)));
        each.flatten()
    };
    if let Some(color) = paint.fill {
        let Some(bounds) = path.bounds() else {
            return false;
        };
        let far =
            |at: Point| clip.contains(at) && edges().all(|(a, b)| distance(at, *a, *b) > EDGE);
        let steps = 12;
        let at = |i: usize, j: usize| {
            let (x, y) = (i as f32 / steps as f32, j as f32 / steps as f32);
            let across = bounds.left + (bounds.right - bounds.left) * x;
            Point::new(across, bounds.top + (bounds.bottom - bounds.top) * y)
        };
        let grid = (0..=steps).flat_map(|i| (0..=steps).map(move |j| (i, j)));
        let mut places = grid.map(|(i, j)| at(i, j)).filter(|it| far(*it));
        return is_like(area.color, color)
            && places.all(|it| area.covers(it) == path.covers(it, paint.rule));
    }
    let Some(stroke) = paint.stroke else {
        return false;
    };
    // Across the middle of each edge: covered within half the width, and not beyond it, where no other edge is near.
    let half = stroke.width / 2.0;
    let is_seen = |at: Point| clip.contains(at);
    let is_alone = |at: Point| edges().all(|(a, b)| distance(at, *a, *b) > half + 1.0);
    let across = edges().filter_map(|(a, b)| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let long = (dx * dx + dy * dy).sqrt();
        (long > 0.0).then(|| {
            let middle = Point::new(f32::midpoint(a.x, b.x), f32::midpoint(a.y, b.y));
            let off = |by: f32| Point::new(middle.x - dy / long * by, middle.y + dx / long * by);
            let inside = (half - EDGE).max(0.0);
            let outside = half + 2.0 * EDGE;
            (
                [middle, off(inside), off(-inside)],
                [off(outside), off(-outside)],
            )
        })
    });
    let mut across = across.collect::<Vec<_>>().into_iter();
    is_like(area.color, stroke.color)
        && across.all(|(within, beyond)| {
            within.iter().all(|it| !is_seen(*it) || area.covers(*it))
                && beyond
                    .iter()
                    .all(|it| !is_seen(*it) || !is_alone(*it) || !area.covers(*it))
        })
}

/// How far a place is from a line between two others.
fn distance(at: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 {
        (((at.x - a.x) * dx + (at.y - a.y) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (a.x + t * dx - at.x, a.y + t * dy - at.y);
    (x * x + y * y).sqrt()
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
    let parts = |it: Color| [it.0, it.1, it.2, it.3];
    let mut both = parts(one).into_iter().zip(parts(other));
    both.all(|(one, other)| one.abs_diff(other) <= 2)
}

/// The least contrast of a glyph that names a button with what is behind it (WCAG 1.4.11).
const GLYPH: f32 = 3.0;
/// How far a text may reach out of the place of what it names.
const SLACK: f32 = 2.0;

/// What is painted at a place in a control's own way: a glyph that lies in its place, as whether a person sees it. It
/// is cut off by nothing but what cuts off the control, and has the least contrast of a glyph (WCAG 1.4.11) with what
/// was painted there before it. One of which nothing shows, as in a list scrolled part out of view, is `None`.
fn glyph(marks: &[Mark], (index, mark): (usize, &Mark), rect: &Rect, shown: &Rect) -> Option<bool> {
    let Mark::Path(path, paint, clip) = mark else {
        return None;
    };
    let whole = path.bounds().filter(|own| is_in(own, rect))?;
    let own = whole.cut(shown);
    if !is_there(&own) {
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
pub(super) fn apart<A: App<Id: Debug>>(app: &Watched<A>) -> Option<String> {
    let page = app.page();
    let is_away = |it: &&Seen<A::Id>| {
        let Some(control) = page.find(&it.id) else {
            return false;
        };
        let name = match (&it.part, &control.kind) {
            (Part::Whole, Kind::Field { .. } | Kind::Area { .. }) => {
                return !app.marks.iter().any(
                    |mark| matches!(mark, Mark::Edge(edge, ..) if is_in(edge, &it.rect) && is_in(&it.rect, edge)),
                );
            }
            (Part::Whole, Kind::Inert) | (Part::Key(_), _) => return false,
            (Part::Option(index), Kind::Choice { options, .. }) => &options[*index].0,
            _ => &control.name,
        };
        let mut texts = app.marks.iter().filter_map(|mark| match mark {
            Mark::Text(text) => Some(text),
            _ => None,
        });
        // A button may show a glyph instead, and is told by its name.
        let is_button = matches!(
            (&it.part, &control.kind),
            (Part::Whole, Kind::Button(_) | Kind::Link(_))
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
