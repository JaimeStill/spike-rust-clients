//! A field of text with its name above it.

use crate::line::cut_told;
use crate::{Theme, kbd, kbd_size};
use native_interface::Short;
use native_surface::{Field, Job, Laid, Point, Rect, Style, text_place};
use native_view::Ui;
use std::hash::Hash;
use std::rc::Rc;

/// How high a field of this many lines is, with its name.
pub fn field_height(theme: &Theme, lines: u16, is_named: bool) -> f32 {
    let name = if is_named {
        theme.notes().line + theme.space.xs3
    } else {
        0.0
    };
    // Each line after the first is a line of text.
    let more = theme.words(theme.ink).line * f32::from(lines.max(1) - 1);
    name.ceil() + one_line(theme) + more
}

/// The name of a field or a choice as it stands above one this wide, broken where it has no room on one line.
pub(crate) fn name_above<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    width: f32,
) -> Rc<Laid> {
    let mut job = Job::new(name, theme.notes());
    job.width = width.max(1.0);
    ui.backend.lay(job)
}

/// How high a field of this many lines is with this name above it, in a place as wide as this. [`field_height`] is the same
/// where the name has room on one line.
pub fn named_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (name, width): (&str, f32),
    lines: u16,
) -> f32 {
    let name = name_above(ui, theme, name, width).height + theme.space.xs3;
    name.ceil() + field_height(theme, lines, false)
}

/// How high a field of one line is: as a button, which often stands beside it.
fn one_line(theme: &Theme) -> f32 {
    let around = 2.0 * (theme.space.xs3 + theme.width.thin);
    (theme.control(theme.ink).line + around).ceil()
}

/// How high a field with no name above it is that grows with its text, a line at a time, and has `most` at the most.
/// What is longer scrolls in it.
pub fn area_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    text: &str,
    width: f32,
    most: u16,
) -> f32 {
    let style = theme.words(theme.ink);
    let mut job = Job::new(text, style.clone());
    job.width = text_place(Rect::new(0.0, 0.0, width, style.line), style.line, true)
        .width()
        .max(1.0);
    let count = ui.backend.lay(job).lines().len();
    let lines = u16::try_from(count).unwrap_or(most).clamp(1, most.max(1));
    field_height(theme, lines, false)
}

/// Lays a text out on one line this wide, and ends it early where it has no room.
pub(crate) fn cut<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    text: &str,
    style: Style,
    width: f32,
) -> Rc<Laid> {
    let whole = ui.words(text, style.clone());
    if whole.width <= width {
        return whole;
    }
    let dots = ui.words("\u{2026}", style.clone()).width;
    let stops = whole.lines().first().map_or(&[][..], |line| &line.stops);
    let fits = stops.iter().rfind(|(_, x)| x + dots + 1.0 <= width);
    let end = fits.map_or(0, |(offset, _)| *offset);
    ui.words(&format!("{}\u{2026}", text[..end].trim_end()), style)
}

/// How many letters of a name a person knows it by.
const KNOWN_BY: usize = 8;

/// Lays out what a closed select shows on one line this wide. Where that has no room the name gives up its middle, so that two
/// names which differ only at an end still differ. What stands around the name is never cut, but what is after it goes where it
/// [yields](Short::yields) and fewer letters of the name were left than a person [knows it by](KNOWN_BY).
///
/// As many letters are kept as fit, by trying: letters that run from right to left, or join otherwise once others are gone,
/// have other places in a part of a text than in the whole.
pub(crate) fn cut_within<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    short: &Short,
    style: Style,
    width: f32,
) -> Rc<Laid> {
    let whole = ui.words(&short.to_string(), style.clone());
    if whole.width <= width {
        return whole;
    }
    let Short {
        before,
        name,
        after,
        yields,
    } = short;
    let own = ui.words(name, style.clone());
    let lines = own.lines();
    let mut starts: Vec<usize> = lines
        .first()
        .map_or(&[][..], |line| &line.stops)
        .iter()
        .map(|(offset, _)| *offset)
        .collect();
    starts.extend([0, name.len()]);
    starts.sort_unstable();
    starts.dedup();
    let letters = starts.len() - 1;
    let mut with = |kept: usize| {
        let head = name[..starts[kept.div_ceil(2)]].trim_end();
        let tail = name[starts[letters - kept / 2]..].trim_start();
        ui.words(
            &format!("{before}{head}\u{2026}{tail}{after}"),
            style.clone(),
        )
    };
    let mut best = with(0);
    let (mut fits, mut over) = (0, letters);
    while over - fits > 1 {
        let kept = usize::midpoint(fits, over);
        let laid = with(kept);
        if laid.width <= width {
            (fits, best) = (kept, laid);
        } else {
            over = kept;
        }
    }
    if *yields && fits < KNOWN_BY.min(letters) {
        let short = Short {
            after: String::new(),
            yields: false,
            ..short.clone()
        };
        return cut_within(ui, &short, style, width);
    }
    best
}

/// What a field says of itself while there is no text in it, in place of a name above it or with it.
#[derive(Clone, Copy, Debug)]
pub struct Prompt<'a> {
    /// What it is for. Where it has no room it ends in an ellipsis, and all of it is the field's hint.
    pub words: &'a str,
    /// The name that shows above the field too.
    pub name: Option<&'a str>,
    /// The key that goes to the field, which stands at its end while the keyboard is elsewhere.
    pub key: Option<&'a str>,
    /// Whether what is typed stands in the middle, as a short number's does.
    pub is_centered: bool,
}

/// Shows a control of the page as a field with this text in it. What a person makes of that is the page's command.
/// Its name shows above it. With a `prompt` only accessibility tools have that, and what shows is the prompt's own name, if
/// it has one.
pub fn field<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    rect: Rect,
    (text, prompt): (&str, Option<Prompt<'_>>),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let mut place = rect;
    let name = match &prompt {
        Some(prompt) => prompt.name,
        None => Some(control.name.as_str()),
    };
    if let Some(name) = name {
        let name = name_above(ui, theme, name, rect.width());
        ui.backend.text(rect.corner(), &name, Some(theme.ink));
        place.top += name.height + theme.space.xs3;
    }
    let (width, edge) = if ui.focus() == Some(id) {
        (theme.width.thick, theme.primary.ink)
    } else {
        (theme.width.thin, theme.outline)
    };
    ui.backend.fill(place, theme.radius.s, theme.bg.base);
    ui.backend.edge(place, theme.radius.s, width, edge);
    let lines = control.kind.has_lines();
    let style = if lines {
        theme.words(theme.ink)
    } else {
        theme.control(theme.ink)
    };
    let is_centered = prompt.is_some_and(|it| it.is_centered);
    let prompt = prompt.filter(|_| text.is_empty());
    let key = prompt.and_then(|it| it.key);
    let key = key.filter(|_| ui.focus() != Some(id)).map(|key| {
        let (wide, high) = kbd_size(ui, theme, key);
        let left = place.right - theme.space.xs2 - wide;
        (
            key,
            Point::new(left, (place.center().y - high / 2.0).round()),
        )
    });
    if let Some(Prompt { words, .. }) = prompt {
        let mut inside = Rect {
            top: place.top + theme.width.thin,
            bottom: place.bottom - theme.width.thin,
            ..text_place(place, style.line, lines)
        };
        if let Some((_, at)) = key {
            inside.right = (at.x - theme.space.xs3).max(inside.left);
        }
        let line = (theme.words(theme.muted), inside.width());
        let words = cut_told(ui, theme, (id, place), words, line);
        let at = inside
            .corner()
            .moved(0.0, (inside.height() - words.height) / 2.0);
        ui.within(inside, |ui| ui.backend.text(at, &words, None));
    }
    let field = Field {
        text: &mut text.to_owned(),
        rect: place,
        style,
        marks: (theme.primary.tint, theme.primary.ink),
        lines,
        is_centered,
    };
    ui.edit(id, field);
    if let Some((key, at)) = key {
        kbd(ui, theme, key, at, theme.ink);
    }
}
