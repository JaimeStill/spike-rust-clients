//! A small table: a row of headings over rows of words or keys, ruled, as HTML's `table` lays its columns out.

use crate::{Theme, kbd, kbd_size};
use native_surface::{Job, Laid, Point, Rect, Style};
use native_view::Ui;
use std::hash::Hash;
use std::rc::Rc;

/// What stands in one cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Words to read.
    Words(String),
    /// The keys that do one thing, side by side where there is room, or else below each other.
    Keys(Vec<Cap>),
}

/// One key in a cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cap {
    /// What it is called. One that is held with others, as `Alt+Home`, is parted after a plus where it has no room.
    pub name: String,
    /// The word that says that it does nothing now, where it does nothing.
    pub off: Option<String>,
}

/// A table to show. It says nothing to an accessibility tool: the page declares its rows, or that it is a picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    /// Each column's heading.
    pub head: Vec<String>,
    /// Each row's cells, as many as there are headings.
    pub rows: Vec<Vec<Cell>>,
    /// Whether every other row has a ground of its own.
    pub is_striped: bool,
}

/// A table laid out: how wide each column is, and how high each row, its headings' first.
#[derive(Clone, Debug, PartialEq)]
pub struct TableLaid {
    columns: Vec<f32>,
    rows: Vec<f32>,
    /// The space at each side of a cell's words.
    pad: f32,
}

impl TableLaid {
    /// How wide and high it is.
    pub fn size(&self) -> (f32, f32) {
        (self.columns.iter().sum(), self.rows.iter().sum())
    }

    /// Where each cell is, by its row and then its column, in a table whose corner is at a place; the headings' row
    /// is the first.
    pub fn cells(&self, at: Point) -> Vec<Vec<Rect>> {
        let mut top = at.y;
        let rows = self.rows.iter().map(|high| {
            let mut left = at.x;
            let cells = self.columns.iter().map(|wide| {
                let cell = Rect::sized(Point::new(left, top), *wide, *high);
                left += wide;
                cell
            });
            let cells = cells.collect();
            top += high;
            cells
        });
        rows.collect()
    }
}

/// How words look in a cell, a heading's or another's.
fn style(theme: &Theme, is_head: bool) -> Style {
    let color = if is_head { theme.muted } else { theme.ink };
    let style = Style {
        line: (theme.size.m * theme.leading.body).round(),
        ..theme.reading(color)
    };
    if is_head {
        style.weighing(theme.strong)
    } else {
        style
    }
}

/// How the word beside a key looks.
fn aside(theme: &Theme) -> Style {
    Style {
        size: theme.size.s,
        ..theme.reading(theme.muted)
    }
}

/// A part of a key's cell: a key, or a part of its name, or the word beside it.
struct Piece {
    text: String,
    is_word: bool,
    width: f32,
}

/// The parts of a key's name, each after a plus.
fn parts(name: &str) -> Vec<&str> {
    // A plus that is the key itself has nothing after it.
    name.split_inclusive('+').collect()
}

fn piece<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    text: &str,
    is_word: bool,
) -> Piece {
    let width = match is_word {
        true => ui.words(text, aside(theme)).width,
        false => kbd_size(ui, theme, text).0,
    };
    Piece {
        text: text.to_owned(),
        is_word,
        width,
    }
}

/// The lines that keys take in a cell this wide.
fn lines<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    caps: &[Cap],
    width: f32,
) -> Vec<Vec<Piece>> {
    let gap = theme.space.xs3;
    // A little over, as with words.
    let width = width + 0.5;
    let mut lines: Vec<Vec<Piece>> = Vec::new();
    let mut taken = 0.0;
    for cap in caps {
        let whole = piece(ui, theme, &cap.name, false);
        let mut pieces = match whole.width <= width {
            true => vec![whole],
            false => {
                let parts = parts(&cap.name).into_iter();
                parts.map(|it| piece(ui, theme, it, false)).collect()
            }
        };
        pieces.extend(cap.off.iter().map(|it| piece(ui, theme, it, true)));
        for piece in pieces {
            match lines.last_mut() {
                Some(line) if taken + gap + piece.width <= width => {
                    taken += gap + piece.width;
                    line.push(piece);
                }
                _ => {
                    taken = piece.width;
                    lines.push(vec![piece]);
                }
            }
        }
    }
    lines
}

/// How wide keys are where there is room for no two of their parts beside each other, and all on one line.
fn keys_want<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    caps: &[Cap],
) -> (f32, f32) {
    let widest = |lines: Vec<Vec<Piece>>| {
        let widths = lines.iter().map(|line| {
            let pieces = line.iter().map(|it| it.width).sum::<f32>();
            pieces + theme.space.xs3 * line.len().saturating_sub(1) as f32
        });
        widths.fold(0.0, f32::max)
    };
    let narrow = widest(lines(ui, theme, caps, 0.0));
    (narrow, widest(lines(ui, theme, caps, f32::INFINITY)))
}

/// Shows a piece with the middle of its left edge at a place.
fn show_piece<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    piece: &Piece,
    at: Point,
) {
    let top = |high: f32| Point::new(at.x, (at.y - high / 2.0).round());
    if piece.is_word {
        let word = ui.words(&piece.text, aside(theme));
        ui.backend.text(top(word.height), &word, None);
    } else {
        let high = kbd_size(ui, theme, &piece.text).1;
        kbd(ui, theme, &piece.text, top(high), theme.ink);
    }
}

fn words<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    text: &str,
    style: Style,
    width: f32,
) -> Rc<Laid> {
    let mut job = Job::new(text, style);
    // A little over, so that words laid out at their own width aren't broken by rounding.
    job.width = width + 0.5;
    ui.backend.lay(job)
}

impl Table {
    /// Every row, the headings' first.
    fn all(&self) -> impl Iterator<Item = (bool, Vec<Cell>)> {
        let head = self.head.iter().cloned().map(Cell::Words).collect();
        let rows = self.rows.iter().cloned().map(|row| (false, row));
        std::iter::once((true, head)).chain(rows)
    }

    /// Lays it out as CSS's automatic table layout does: each column as wide as its words, or narrower down to its
    /// longest word where the whole is wider than `most`; and at least `least` wide in all, each column with its
    /// share of what is over. Where even its longest words are wider than `most`, which a page of the web would scroll
    /// across, it first gives up the space around them, and only then breaks them.
    pub fn lay<I: Clone + PartialEq + Hash>(
        &self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        least: f32,
        most: f32,
    ) -> TableLaid {
        let mut wants = vec![(0.0_f32, 0.0_f32); self.head.len()];
        for (is_head, row) in self.all() {
            let style = style(theme, is_head);
            for (want, cell) in wants.iter_mut().zip(row) {
                let (narrow, whole) = match cell {
                    Cell::Keys(caps) => keys_want(ui, theme, &caps),
                    Cell::Words(text) => {
                        let each = text.split_whitespace();
                        let each = each.map(|it| ui.words(it, style.clone()).width);
                        let narrow = each.fold(0.0, f32::max);
                        (narrow, ui.words(&text, style.clone()).width)
                    }
                };
                *want = (want.0.max(narrow.ceil()), want.1.max(whole.ceil()));
            }
        }
        let thin = theme.width.thin;
        let least_words = wants.iter().map(|it| it.0 + thin).sum::<f32>();
        let sides = 2.0 * wants.len().max(1) as f32;
        let pad = ((most - least_words) / sides).clamp(theme.space.xs3 / 2.0, theme.space.xs);
        let around = 2.0 * pad + thin;
        for want in &mut wants {
            *want = (want.0 + around, want.1 + around);
        }
        let (narrow, whole) = wants
            .iter()
            .fold((0.0, 0.0), |sum, it| (sum.0 + it.0, sum.1 + it.1));
        let columns: Vec<f32> = if whole <= most {
            let over = (least.min(most) / whole.max(1.0)).max(1.0);
            wants.iter().map(|it| it.1 * over).collect()
        } else if narrow <= most {
            let share = (most - narrow) / (whole - narrow).max(1.0);
            wants
                .iter()
                .map(|it| it.0 + (it.1 - it.0) * share)
                .collect()
        } else {
            let share = most / narrow.max(1.0);
            wants.iter().map(|it| it.0 * share).collect()
        };
        let mut rows = Vec::new();
        for (is_head, row) in self.all() {
            let line = style(theme, is_head).line;
            let mut high = line;
            for (width, cell) in columns.iter().zip(row) {
                let inner = (width - around).max(1.0);
                high = high.max(match cell {
                    Cell::Words(text) => words(ui, &text, style(theme, is_head), inner).height,
                    Cell::Keys(caps) => line * lines(ui, theme, &caps, inner).len() as f32,
                });
            }
            rows.push((high + 2.0 * theme.space.xs3 + theme.width.thin).round());
        }
        TableLaid { columns, rows, pad }
    }

    /// Shows it as it was laid out, with its top left corner at a place.
    pub fn show<I: Clone + PartialEq + Hash>(
        &self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        laid: &TableLaid,
        at: Point,
    ) {
        let (width, height) = laid.size();
        let thin = theme.width.thin;
        let around = 2.0 * laid.pad + thin;
        let mut top = at.y;
        for (index, ((is_head, row), high)) in self.all().zip(&laid.rows).enumerate() {
            let place = Rect::sized(Point::new(at.x, top), width, *high);
            if is_head {
                ui.backend.fill(place, 0.0, theme.bg.control);
            } else if self.is_striped && index % 2 == 0 {
                ui.backend.fill(place, 0.0, theme.bg.raised);
            }
            let mut left = at.x;
            for (width, cell) in laid.columns.iter().zip(row) {
                let inside = left + laid.pad + thin;
                let middle = place.center().y;
                match cell {
                    Cell::Keys(caps) => {
                        let lines = lines(ui, theme, &caps, (width - around).max(1.0));
                        let line = style(theme, is_head).line;
                        let mut middle = middle - line * lines.len().saturating_sub(1) as f32 / 2.0;
                        for pieces in lines {
                            let mut left = inside;
                            for piece in pieces {
                                show_piece(ui, theme, &piece, Point::new(left, middle));
                                left += piece.width + theme.space.xs3;
                            }
                            middle += line;
                        }
                    }
                    Cell::Words(text) => {
                        let inner = (width - around).max(1.0);
                        let words = words(ui, &text, style(theme, is_head), inner);
                        let at = Point::new(inside, (middle - words.height / 2.0).round());
                        ui.backend.text(at, &words, None);
                    }
                }
                left += width;
            }
            ui.backend.fill(
                Rect {
                    bottom: top + thin,
                    ..place
                },
                0.0,
                theme.rule,
            );
            top += high;
        }
        // The rules between the columns, and around it all.
        let mut left = at.x;
        for column in laid
            .columns
            .iter()
            .take(laid.columns.len().saturating_sub(1))
        {
            left += column;
            let x = left.round();
            ui.backend
                .fill(Rect::new(x, at.y, x + thin, at.y + height), 0.0, theme.rule);
        }
        ui.backend
            .edge(Rect::sized(at, width, height), 0.0, thin, theme.rule);
    }
}
