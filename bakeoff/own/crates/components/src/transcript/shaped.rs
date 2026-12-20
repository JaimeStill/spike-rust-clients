//! One block of Markdown, laid out and painted.

use crate::theme::{ERROR, LINK, QUIET, TEXT, TOKENS, Theme};
use own_markdown::{Align, Block, Kind, Look, Place, Text};
use own_text::{Face, Fonts, Ink, Paragraph, Style};
use own_tree::widget::{Painter, Point, Rect, RoundedRect, Vec2};
use std::ops::Range;

/// How far each list and each quote sets its text in.
const LIST: f64 = 26.0;
const QUOTE: f64 = 16.0;
/// Between a table's columns, and above and below the text in a row.
const CELL: Vec2 = Vec2::new(20.0, 5.0);
const CODE: f64 = 12.0;

/// A text of the block: its lines, where they start, and the space that belongs to them, all from the
/// block's top left corner.
pub struct Laid {
    pub paragraph: Paragraph,
    pub origin: Point,
    pub area: Rect,
}

/// A block's texts, in the order [`Block::texts`] gives them.
pub struct Shaped {
    pub texts: Vec<Laid>,
    pub height: f64,
    /// Where it starts in the source.
    pub start: Option<Place>,
    /// Where its parts begin and end down the block, for the lines of a table.
    rules: Vec<f64>,
    left: f64,
    width: f64,
}

impl Shaped {
    /// Shapes a block's letters. What an earlier form of the block, still growing, has in common with
    /// it isn't shaped again.
    pub fn new(
        fonts: &mut Fonts,
        block: &Block,
        refusal: bool,
        earlier: Option<(Block, Self)>,
    ) -> Self {
        let mut earlier: Vec<_> = match earlier {
            Some((old, shaped)) if old == *block => return shaped,
            Some((old, shaped)) => {
                let styles = (0..).map(|index| base(&old, index, refusal));
                let texts = old.texts().cloned().zip(styles);
                texts.zip(shaped.texts.into_iter().map(Some)).collect()
            }
            None => Vec::new(),
        };
        let texts = block
            .texts()
            .enumerate()
            .map(|(index, text)| {
                let style = base(block, index, refusal);
                let same = earlier
                    .get_mut(index)
                    .filter(|((old, worn), _)| old == text && *worn == style)
                    .and_then(|(_, laid)| laid.take());
                same.unwrap_or_else(|| Laid {
                    paragraph: shape(fonts, text, style),
                    origin: Point::ORIGIN,
                    area: Rect::ZERO,
                })
            })
            .collect();
        Self {
            texts,
            height: 0.0,
            start: block.texts().next().map(|text| text.place(0)),
            rules: Vec::new(),
            left: 0.0,
            width: 0.0,
        }
    }

    /// Breaks its lines for a width, and places everything.
    pub fn wrap(&mut self, block: &Block, width: f64) {
        self.rules.clear();
        self.width = width;
        self.left = LIST * block.depth as f64 + QUOTE * block.quotes as f64;
        let room = (width - self.left).max(1.0);
        let mut texts = self.texts.as_mut_slice();
        if block.marker.is_some() {
            let (marker, rest) = texts.split_at_mut(1);
            marker[0].place(Point::new(self.left - LIST, 0.0), LIST);
            texts = rest;
        }
        self.height = match &block.kind {
            Kind::Heading(..) | Kind::Paragraph(_) => texts
                .first_mut()
                .map_or(0.0, |text| text.place(Point::new(self.left, 0.0), room)),
            Kind::Code { .. } => {
                let mut y = CODE;
                for line in texts {
                    let origin = Point::new(self.left + CODE, y);
                    y += line.place(origin, (room - 2.0 * CODE).max(1.0));
                }
                y + CODE
            }
            Kind::Table { columns, rows } => {
                let widths = column_widths(rows, texts, room);
                let mut y = 0.0;
                for row in rows {
                    let (cells, rest) = texts.split_at_mut(row.len());
                    texts = rest;
                    let mut tallest = 0.0;
                    let mut x = self.left;
                    for (index, (cell, width)) in cells.iter_mut().zip(&widths).enumerate() {
                        let origin = Point::new(x, y + CELL.y);
                        tallest = cell.place(origin, *width).max(tallest);
                        let slack = width - cell.paragraph.size().width;
                        cell.origin.x += match columns.get(index) {
                            Some(Align::Center) => slack / 2.0,
                            Some(Align::Right) => slack,
                            _ => 0.0,
                        };
                        x += width + CELL.x;
                    }
                    y += tallest + 2.0 * CELL.y;
                    self.rules.push(y);
                }
                y
            }
            Kind::Rule => 9.0,
        };
        // A marker stands on the first line of what it marks, however tall that is.
        self.height = self
            .texts
            .iter()
            .map(|text| text.area.y1)
            .fold(self.height, f64::max);
    }

    /// The text nearest to a point.
    pub fn text_at(&self, point: Point) -> Option<usize> {
        let distance = |laid: &Laid| {
            let area = laid.area;
            let x = (area.x0 - point.x).max(point.x - area.x1).max(0.0);
            let y = (area.y0 - point.y).max(point.y - area.y1).max(0.0);
            (y, x)
        };
        (0..self.texts.len()).min_by(|a, b| {
            let (a, b) = (distance(&self.texts[*a]), distance(&self.texts[*b]));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
    }

    /// Paints it at `origin`, with a range of each text selected.
    pub fn paint(
        &self,
        painter: &mut Painter<'_>,
        theme: &Theme,
        origin: Point,
        block: &Block,
        selected: impl Fn(usize) -> Option<Range<usize>>,
    ) {
        for quote in 0..block.quotes {
            let x = origin.x + QUOTE * quote as f64;
            let bar = Rect::new(x, origin.y, x + 3.0, origin.y + self.height);
            painter.fill_rect(bar, theme.edge);
        }
        let across = |y: f64| Rect::new(origin.x + self.left, y, origin.x + self.width, y + 1.0);
        match &block.kind {
            Kind::Code { .. } => {
                let back = Rect::new(self.left, 0.0, self.width, self.height) + origin.to_vec2();
                painter
                    .fill(RoundedRect::from_rect(back, 6.0), theme.raised)
                    .draw();
            }
            Kind::Table { .. } => {
                for (row, y) in self.rules.iter().enumerate() {
                    let color = if row == 0 { theme.edge } else { theme.line };
                    painter.fill_rect(across((origin.y + y).round() - 1.0), color);
                }
            }
            Kind::Rule => painter.fill_rect(across((origin.y + 4.0).round()), theme.edge),
            Kind::Heading(..) | Kind::Paragraph(_) => {}
        }
        for (index, (laid, text)) in self.texts.iter().zip(block.texts()).enumerate() {
            let origin = laid.origin + origin.to_vec2();
            for (range, look) in text.spans() {
                if look.code {
                    for rect in laid.paragraph.highlight(range.clone()) {
                        let back = (rect + origin.to_vec2()).inflate(2.0, -2.0);
                        painter
                            .fill(RoundedRect::from_rect(back, 3.0), theme.raised)
                            .draw();
                    }
                }
            }
            laid.paragraph.paint(painter, origin, &|ink| theme.ink(ink));
            if let Some(range) = selected(index) {
                let rects = laid.paragraph.highlight(range);
                crate::field::paint_selected(painter, theme, &rects, origin, |painter, color| {
                    laid.paragraph.paint(painter, origin, &|_| color);
                });
            }
        }
    }
}

impl Laid {
    /// Puts the text in a space of a width, and returns the height it takes there.
    fn place(&mut self, origin: Point, width: f64) -> f64 {
        self.paragraph.wrap(width);
        let height = self.paragraph.size().height;
        self.origin = origin;
        self.area = Rect::new(origin.x, origin.y, origin.x + width, origin.y + height);
        height
    }
}

/// The width of each column: what its longest cell needs, or where there is no room for that, its
/// longest word and a share of what is left.
fn column_widths(rows: &[Vec<Text>], cells: &[Laid], room: f64) -> Vec<f64> {
    let count = rows.first().map_or(0, Vec::len);
    let room = (room - CELL.x * (count as f64 - 1.0)).max(1.0);
    let most = |width: fn(&Paragraph) -> f64| -> Vec<f64> {
        (0..count)
            .map(|column| {
                let cells = cells.iter().skip(column).step_by(count);
                cells.map(|cell| width(&cell.paragraph)).fold(1.0, f64::max)
            })
            .collect()
    };
    let (narrowest, widest) = (most(Paragraph::narrowest), most(Paragraph::widest));
    let (least, all): (f64, f64) = (narrowest.iter().sum(), widest.iter().sum());
    if all <= room {
        return widest;
    }
    if least >= room {
        return narrowest.iter().map(|width| width * room / least).collect();
    }
    let share = (room - least) / (all - least);
    narrowest
        .iter()
        .zip(&widest)
        .map(|(narrow, wide)| narrow + (wide - narrow) * share)
        .collect()
}

/// The style of a text of the block where nothing marks it.
fn base(block: &Block, index: usize, refusal: bool) -> Style {
    let ink = match (refusal, block.quotes) {
        (true, _) => ERROR,
        (false, 0) => TEXT,
        (false, _) => QUIET,
    };
    let style = Style::new(15.0, ink);
    if block.marker.is_some() && index == 0 {
        return Style {
            ink: QUIET,
            ..style
        };
    }
    match &block.kind {
        Kind::Heading(level, _) => Style {
            size: match level {
                1 => 23.0,
                2 => 19.0,
                _ => 16.0,
            },
            weight: 650.0,
            leading: 1.3,
            ..style
        },
        Kind::Code { .. } => Style {
            face: Face::Code,
            size: 13.0,
            ..style
        },
        Kind::Table { rows, .. } => Style {
            size: 14.0,
            weight: match rows.first() {
                Some(head) if index < head.len() => 650.0,
                _ => 400.0,
            },
            ..style
        },
        Kind::Paragraph(_) | Kind::Rule => style,
    }
}

fn shape(fonts: &mut Fonts, text: &Text, base: Style) -> Paragraph {
    let spans: Vec<_> = text
        .spans()
        .iter()
        .map(|(range, look)| (range.clone(), marked(&base, look)))
        .collect();
    Paragraph::new(fonts, text.as_str(), &base, &spans)
}

fn marked(base: &Style, look: &Look) -> Style {
    let mut style = *base;
    if look.strong {
        style.weight = 700.0;
    }
    if look.code {
        style.face = Face::Code;
        style.size = (base.size * 0.88).round();
    }
    if look.link.is_some() {
        style.ink = LINK;
        style.underline = true;
    }
    if let Some(token) = look.token {
        style.ink = Ink(TOKENS + token as u8);
    }
    style.italic = look.emphasis;
    style.strike = look.strike;
    style
}

/// What stands between a text and the one before it when both are copied.
pub fn separator(block: &Block, index: usize) -> String {
    let marked = usize::from(block.marker.is_some());
    if index > 0 && index == marked {
        return " ".to_owned();
    }
    if index > 0 {
        return match &block.kind {
            Kind::Table { rows, .. } => {
                let count = rows.first().map_or(1, Vec::len).max(1);
                let first = (index - marked).is_multiple_of(count);
                if first { "\n" } else { "\t" }.to_owned()
            }
            _ => "\n".to_owned(),
        };
    }
    let lines = if block.close { "\n" } else { "\n\n" };
    let indent = block.depth - usize::from(block.marker.is_some()).min(block.depth);
    lines.to_owned() + &"  ".repeat(indent)
}

/// The space above a block, under another.
pub fn space_above(block: &Block) -> f64 {
    match &block.kind {
        Kind::Heading(1..=2, _) => 22.0,
        Kind::Heading(..) => 16.0,
        _ if block.close => 4.0,
        _ => 12.0,
    }
}
