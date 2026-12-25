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
    /// One key.
    Key(String),
    /// One key that does nothing now, and the word that says so.
    KeyOff(String, String),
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

/// Shows a key with the middle of its left edge at a place.
fn key<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    at: Point,
) -> Rect {
    let high = kbd_size(ui, theme, name).1;
    let at = Point::new(at.x, (at.y - high / 2.0).round());
    kbd(ui, theme, name, at, theme.ink)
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
                    Cell::Key(name) => {
                        let wide = kbd_size(ui, theme, &name).0;
                        (wide, wide)
                    }
                    Cell::KeyOff(name, word) => {
                        let word = ui.words(&word, aside(theme)).width;
                        let wide = kbd_size(ui, theme, &name).0 + theme.space.xs3 + word;
                        (wide, wide)
                    }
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
                if let Cell::Words(text) = cell {
                    let inner = (width - around).max(1.0);
                    high = high.max(words(ui, &text, style(theme, is_head), inner).height);
                }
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
                    Cell::Key(name) => {
                        key(ui, theme, &name, Point::new(inside, middle));
                    }
                    Cell::KeyOff(name, word) => {
                        let right = key(ui, theme, &name, Point::new(inside, middle)).right;
                        let word = ui.words(&word, aside(theme));
                        let at = Point::new(
                            right + theme.space.xs3,
                            (middle - word.height / 2.0).round(),
                        );
                        ui.backend.text(at, &word, None);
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
