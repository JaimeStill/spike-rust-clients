//! What a theme looks like, on a small made-up card: a heading, a link, code, keys, buttons, a field, and a striped
//! table, as the web's settings show it beside their rows. It is a picture: nothing in it can be used, and an
//! accessibility tool isn't told of it, as the web's is `inert`.

use crate::table::{Cell, Table, TableLaid};
use crate::{Theme, kbd, kbd_size};
use native_surface::{Job, Laid, Point, Rect, Style};
use native_view::Ui;
use std::hash::Hash;
use std::rc::Rc;

/// A run of the card's sentence that no line break divides.
enum Run {
    Words(Rc<Laid>),
    Key(&'static str),
}

/// The card laid out: each part with where it stands from the card's corner.
struct Card {
    title: Rc<Laid>,
    runs: Vec<(Point, Run)>,
    buttons: Vec<(Rect, Rc<Laid>, bool)>,
    label: (Point, Rc<Laid>),
    field: (Rect, Rc<Laid>),
    table: (Point, TableLaid),
    height: f32,
}

fn table() -> Table {
    let row = |cells: [&str; 3]| cells.map(|it| Cell::Words(it.to_owned())).into();
    Table {
        head: ["Run", "Status", "Time"].map(str::to_owned).into(),
        rows: vec![
            row(["1204", "passed", "2m 14s"]),
            row(["1205", "failed", "48s"]),
            row(["1206", "queued", "\u{2014}"]),
        ],
        is_striped: true,
    }
}

/// Which look a word of the sentence has.
#[derive(Clone, Copy)]
enum Look {
    Plain,
    Link,
    Code,
    Key,
}

/// The sentence, each run with whether a space goes before it.
const SENTENCE: &[(Look, &str, bool)] = &[
    (Look::Plain, "Read", false),
    (Look::Plain, "the", true),
    (Look::Link, "release notes", true),
    (Look::Plain, ",", false),
    (Look::Plain, "run", true),
    (Look::Code, "mise", true),
    (Look::Code, "run", true),
    (Look::Code, "check", true),
    (Look::Plain, ",", false),
    (Look::Plain, "or", true),
    (Look::Plain, "press", true),
    (Look::Key, "Ctrl", true),
    (Look::Key, "K", true),
    (Look::Plain, "to", true),
    (Look::Plain, "search.", true),
];

fn lay<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, width: f32) -> Card {
    let pad = theme.space.s + theme.width.thin;
    let inner = (width - 2.0 * pad).max(1.0);
    let right = pad + inner;
    let gap = theme.space.xs;
    let read = Style {
        line: (theme.size.m * theme.leading.body).round(),
        ..theme.reading(theme.ink)
    };
    let mut title = Job::new("Nightly build", theme.title(theme.size.xl));
    title.width = inner;
    let title = ui.backend.lay(title);
    let mut top = pad + title.height + gap;

    let mut runs = Vec::new();
    let space = ui.words("n n", read.clone()).width - ui.words("nn", read.clone()).width;
    let mut small = theme.code(theme.ink);
    small.size = theme.text * 0.875;
    // A code face's letters are all as wide as its space.
    let code = ui.words("0", small).width;
    let mut left = pad;
    for (index, (look, text, has_space)) in SENTENCE.iter().enumerate() {
        let style = match look {
            Look::Plain | Look::Key => read.clone(),
            Look::Link => Style {
                underline: true,
                color: theme.primary.ink,
                ..read.clone()
            },
            Look::Code => Style {
                line: read.line,
                size: theme.text * 0.875,
                ..theme.code(theme.success.ink)
            },
        };
        let (run, wide, down) = match look {
            Look::Key => {
                let (wide, high) = kbd_size(ui, theme, text);
                (Run::Key(text), wide, (read.line - high) / 2.0)
            }
            _ => {
                let words = ui.words(text, style);
                let wide = words.width;
                (Run::Words(words), wide, 0.0)
            }
        };
        let is_code =
            |it: Option<&(Look, &str, bool)>| it.is_some_and(|it| matches!(it.0, Look::Code));
        let is_in_code = is_code(Some(&(*look, *text, *has_space)))
            && index
                .checked_sub(1)
                .is_some_and(|it| is_code(SENTENCE.get(it)));
        let space = if is_in_code { code } else { space };
        let before = if *has_space && left > pad { space } else { 0.0 };
        // What follows with no space before it, such as a comma, stays with its word.
        let after = SENTENCE.get(index + 1).filter(|it| !it.2);
        let after = after.map_or(0.0, |it| ui.words(it.1, read.clone()).width);
        if *has_space && left + before + wide + after > right {
            (left, top) = (pad, top + read.line);
        } else {
            left += before;
        }
        runs.push((Point::new(left, (top + down).round()), run));
        left += wide;
    }
    top += read.line + gap;

    let control = theme.control(theme.ink);
    let (across, down) = (
        theme.space.s + theme.width.thin,
        theme.space.xs3 + theme.width.thin,
    );
    let mut buttons = Vec::new();
    let mut left = pad;
    for (text, is_primary) in [("Retry", false), ("Deploy", true)] {
        let ink = if is_primary {
            theme.primary.ink
        } else {
            theme.ink
        };
        let words = ui.words(text, theme.control(ink));
        let (wide, high) = (words.width + 2.0 * across, words.height + 2.0 * down);
        if left > pad && left + wide > right {
            (left, top) = (pad, top + high + theme.space.xs2);
        }
        buttons.push((
            Rect::sized(Point::new(left, top), wide.ceil(), high.ceil()),
            words,
            is_primary,
        ));
        left += wide.ceil() + theme.space.xs2;
    }
    top = buttons.last().map_or(top, |it| it.0.bottom) + gap;

    let label = ui.words("Branch", read);
    let at = Point::new(pad, top);
    top += label.height + theme.space.xs3;
    let value = ui.words("main", control);
    let high = (value.height + 2.0 * down).ceil();
    let field = Rect::sized(Point::new(pad, top), theme.em(15.0).min(inner), high);
    top = field.bottom + gap;
    let laid = table().lay(ui, theme, inner, inner);
    let bottom = top + laid.size().1;
    Card {
        title,
        runs,
        buttons,
        label: (at, label),
        field: (field, value),
        table: (Point::new(pad, top), laid),
        height: (bottom + pad).ceil(),
    }
}

/// How high the card is in a place as wide as this.
pub fn preview_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    width: f32,
) -> f32 {
    lay(ui, theme, width).height
}

/// Shows the card across a place, from its top.
pub fn preview<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, rect: Rect) {
    let card = lay(ui, theme, rect.width());
    let rect = Rect::sized(rect.corner(), rect.width(), card.height);
    let thin = theme.width.thin;
    ui.backend.fill(rect, theme.radius.m, theme.bg.base);
    ui.backend.edge(rect, theme.radius.m, thin, theme.rule);
    let pad = theme.space.s + thin;
    let moved = |at: Point| at.moved(rect.left, rect.top);
    ui.backend
        .text(rect.corner().moved(pad, pad), &card.title, None);
    for (at, run) in &card.runs {
        match run {
            Run::Words(words) => ui.backend.text(moved(*at), words, None),
            Run::Key(name) => drop(kbd(ui, theme, name, moved(*at), theme.ink)),
        }
    }
    for (place, words, is_primary) in &card.buttons {
        let place = place.moved(rect.left, rect.top);
        let edge = if *is_primary {
            theme.primary.stroke
        } else {
            ui.backend.fill(place, theme.radius.s, theme.bg.control);
            theme.outline
        };
        ui.backend.edge(place, theme.radius.s, thin, edge);
        let middle = place.center();
        let at = middle.moved(-words.width / 2.0, -words.height / 2.0);
        ui.backend.text(at, words, None);
    }
    ui.backend.text(moved(card.label.0), &card.label.1, None);
    let field = card.field.0.moved(rect.left, rect.top);
    ui.backend.edge(field, theme.radius.s, thin, theme.outline);
    let at = field
        .corner()
        .moved(theme.space.xs2 + thin, theme.space.xs3 + thin);
    ui.backend.text(at, &card.field.1, None);
    table().show(ui, theme, &card.table.1, moved(card.table.0));
}
