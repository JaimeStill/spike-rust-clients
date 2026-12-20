//! One block, laid out and painted.

use crate::{Theme, fonts};
use eframe::egui::epaint::text::{FontsView, LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    Color32, FontFamily, FontId, Galley, Painter, Pos2, Rangef, Rect, Stroke, Vec2, pos2, vec2,
};
use native_markdown::{Align, Block, Kind, Look, Speaker, Text};
use std::cell::OnceCell;
use std::ops::Range;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// How far each list and each quote sets its text in.
const LIST: f32 = 26.0;
const QUOTE: f32 = 14.0;
/// Between a table's columns, and above and below the text in a row.
const CELL: Vec2 = vec2(24.0, 7.0);
/// Between code and the edges of its box.
const CODE: f32 = 12.0;
/// How wide a selected line break shows.
const BREAK: f32 = 6.0;

/// A place a pointer is at, as offsets into a text.
#[derive(Clone, Copy)]
pub struct Hit {
    /// The nearest gap between letters.
    pub near: usize,
    /// The start of the letter under the pointer.
    pub under: usize,
}

/// A line as it was wrapped.
struct Line {
    y: Rangef,
    /// Each gap between letters: its offset, and where it is across.
    stops: Vec<(usize, f32)>,
    /// Whether the text itself breaks after it.
    hard: bool,
}

/// A text of the block, its lines, and the space that belongs to it, all from the block's top left.
pub struct Laid {
    galley: Arc<Galley>,
    origin: Vec2,
    area: Rect,
    lines: OnceCell<Vec<Line>>,
}

/// A block's texts, in the order [`Block::texts`] gives them.
#[derive(Default)]
pub struct Shaped {
    pub texts: Vec<Laid>,
    pub height: f32,
    /// Where a table's rows end.
    rules: Vec<f32>,
    left: f32,
    width: f32,
    /// Whether its text has a color that can't be read on the selection's, as a link's can't either.
    tinted: bool,
}

/// Lays texts out. A text laid out before in the same way is taken over as it is.
struct Setter<'a, 'b> {
    fonts: &'a mut FontsView<'b>,
    earlier: std::vec::IntoIter<Laid>,
}

/// Whether a text laid out before looks as it's asked for now. Where it took a single line, it does in
/// any width that has room for the line.
fn fits(earlier: &Galley, job: &LayoutJob) -> bool {
    let before = &earlier.job;
    if before.text != job.text || before.sections != job.sections {
        return false;
    }
    let single = earlier.rows.len() == 1 && earlier.size().x <= job.wrap.max_width;
    single || before.wrap == job.wrap
}

impl Setter<'_, '_> {
    fn set(&mut self, earlier: Option<&Laid>, job: LayoutJob) -> Arc<Galley> {
        match earlier {
            Some(laid) if fits(&laid.galley, &job) => laid.galley.clone(),
            _ => self.fonts.layout_job(job),
        }
    }

    /// Lays a text out, and puts it where it goes.
    fn lay(&mut self, style: &Style, text: &Text, origin: Pos2, width: f32) -> Laid {
        let earlier = self.earlier.next();
        let galley = self.set(earlier.as_ref(), style.job(text, width));
        let lines = match earlier {
            Some(laid) if Arc::ptr_eq(&laid.galley, &galley) => laid.lines,
            _ => OnceCell::new(),
        };
        Laid {
            area: Rect::from_min_size(origin, vec2(width, galley.size().y)),
            origin: origin.to_vec2(),
            galley,
            lines,
        }
    }
}

impl Shaped {
    /// Lays a block out for a width. `earlier` is what it or an earlier form of it was laid out as.
    pub fn new(
        fonts: &mut FontsView<'_>,
        theme: &Theme,
        speaker: Speaker,
        block: &Block,
        width: f32,
        earlier: Self,
    ) -> Self {
        let mut setter = Setter {
            fonts,
            earlier: earlier.texts.into_iter(),
        };
        let (code, cell) = (theme.scaled(CODE), CELL * theme.scaled(1.0));
        let left = indent(theme, block);
        let room = (width - left - if block.quotes > 0 { code } else { 0.0 }).max(1.0);
        let mut shaped = Self {
            left,
            width,
            tinted: speaker == Speaker::Refusal || matches!(block.kind, Kind::Image { .. }),
            ..Self::default()
        };
        let style = |index| Style::of(theme, speaker, block, index);
        let mut index = 0;
        if let Some(marker) = &block.marker {
            let list = theme.scaled(LIST);
            let at = pos2(left - list, 0.0);
            shaped.texts.push(setter.lay(&style(0), marker, at, list));
            index = 1;
        }
        let bottom = match &block.kind {
            Kind::Heading(_, text) | Kind::Paragraph(text) => {
                let laid = setter.lay(&style(index), text, pos2(left, 0.0), room);
                let bottom = laid.area.bottom();
                shaped.texts.push(laid);
                bottom
            }
            Kind::Code { lines, .. } => {
                let style = style(index);
                let mut y = code;
                for line in lines {
                    let room = (room - 2.0 * code).max(1.0);
                    let laid = setter.lay(&style, line, pos2(left + code, y), room);
                    y = laid.area.bottom();
                    shaped.texts.push(laid);
                }
                y + code
            }
            Kind::Image { words, .. } => {
                let room = (room - 2.0 * code).max(1.0);
                let at = pos2(left + code, code);
                let laid = setter.lay(&style(index), words, at, room);
                let bottom = laid.area.bottom();
                shaped.texts.push(laid);
                bottom + code
            }
            Kind::Table { columns, rows } => {
                let earlier: Vec<_> = setter.earlier.by_ref().collect();
                let count = rows.first().map_or(1, Vec::len).max(1);
                let whole: Vec<_> = rows
                    .iter()
                    .flatten()
                    .enumerate()
                    .map(|(cell, text)| {
                        let job = style(index + cell).job(text, f32::INFINITY);
                        setter.set(earlier.get(cell), job)
                    })
                    .collect();
                let widths = column_widths(rows, &whole, room, cell.x);
                let mut y = 0.0;
                for (row, cells) in rows.iter().enumerate() {
                    let mut tallest: f32 = 0.0;
                    let mut x = left;
                    for (column, (text, width)) in cells.iter().zip(&widths).enumerate() {
                        let number = row * count + column;
                        let galley = if whole[number].size().x <= *width {
                            whole[number].clone()
                        } else {
                            let job = style(index + number).job(text, *width);
                            setter.set(earlier.get(number), job)
                        };
                        tallest = tallest.max(galley.size().y);
                        let slack = width - galley.size().x;
                        let shift = match columns.get(column) {
                            Some(Align::Center) => slack / 2.0,
                            Some(Align::Right) => slack,
                            _ => 0.0,
                        };
                        let height = galley.size().y;
                        shaped.texts.push(Laid {
                            galley,
                            origin: vec2(x + shift, y + cell.y),
                            area: Rect::from_min_size(pos2(x, y + cell.y), vec2(*width, height)),
                            lines: OnceCell::new(),
                        });
                        x += width + cell.x;
                    }
                    y += tallest + 2.0 * cell.y;
                    shaped.rules.push(y);
                }
                shaped.width = left + widths.iter().sum::<f32>() + cell.x * (count as f32 - 1.0);
                y
            }
            Kind::Rule => theme.scaled(9.0),
        };
        // A marker stands on the first line of what it marks, however tall that is.
        let texts = shaped.texts.iter().map(|text| text.area.bottom());
        shaped.height = texts.fold(bottom, f32::max).ceil();
        shaped
    }

    /// The text nearest to a point, and the place in it.
    pub fn hit(&self, block: &Block, point: Pos2) -> Option<(usize, Hit)> {
        let distance = |laid: &Laid| {
            let off = |range: Rangef, at: f32| (range.min - at).max(at - range.max).max(0.0);
            (
                off(laid.area.y_range(), point.y),
                off(laid.area.x_range(), point.x),
            )
        };
        let (index, (laid, text)) = self.texts.iter().zip(block.texts()).enumerate().min_by(
            |(_, (a, _)), (_, (b, _))| {
                let (a, b) = (distance(a), distance(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            },
        )?;
        Some((index, laid.hit(text.as_str(), point)?))
    }

    /// The boxes around a range of a text, one to a line.
    pub fn rects(&self, block: &Block, index: usize, range: &Range<usize>) -> Vec<Rect> {
        match (self.texts.get(index), block.texts().nth(index)) {
            (Some(laid), Some(text)) => laid.rects(text.as_str(), range, false),
            _ => Vec::new(),
        }
    }

    /// The space a text has.
    pub fn area(&self, index: usize) -> Option<Rect> {
        self.texts.get(index).map(|laid| laid.area)
    }

    /// Paints it at `origin`. `selected` says which range of a text is selected, and whether the break
    /// after the text is too.
    pub fn paint(
        &self,
        painter: &Painter,
        theme: &Theme,
        origin: Pos2,
        block: &Block,
        selected: impl Fn(usize) -> Option<(Range<usize>, bool)>,
    ) {
        let colors = theme.colors;
        let offset = origin.to_vec2();
        let across = |y: f32| {
            let y = (origin.y + y).round();
            let x = origin.x + self.left;
            Rect::from_min_max(pos2(x, y - 1.0), pos2(origin.x + self.width, y))
        };
        let corner = pos2(self.left, 0.0);
        let boxed = Rect::from_min_max(corner, pos2(self.width, self.height)).translate(offset);
        let quoted = block.quotes > 0;
        match &block.kind {
            Kind::Code { .. } => {
                let color = if quoted {
                    colors.background
                } else {
                    colors.raised
                };
                painter.rect_filled(boxed, 6.0, color);
            }
            Kind::Image { .. } => {
                let edge = Stroke::new(1.0, colors.line);
                let kind = eframe::egui::StrokeKind::Inside;
                painter.rect_stroke(boxed, 6.0, edge, kind);
            }
            Kind::Table { .. } => {
                for y in self.rules.iter().rev().skip(1) {
                    painter.rect_filled(across(*y), 0.0, colors.line);
                }
            }
            Kind::Rule => {
                painter.rect_filled(across(self.height / 2.0), 0.0, colors.border);
            }
            Kind::Heading(..) | Kind::Paragraph(_) => {}
        }
        let clip = painter.clip_rect();
        for (index, (laid, text)) in self.texts.iter().zip(block.texts()).enumerate() {
            let shown = laid.area.translate(offset).y_range();
            if !shown.intersects(clip.y_range()) {
                continue;
            }
            let letters = text.as_str();
            for (range, look) in text.spans().iter().filter(|(_, look)| look.code) {
                let color = if quoted || look.link.is_some() {
                    colors.background
                } else {
                    colors.raised
                };
                for rect in laid.rects(letters, range, false) {
                    let back = rect.translate(offset).expand2(vec2(3.0, -1.0));
                    painter.rect_filled(back, 3.0, color);
                }
            }
            let marked = selected(index).map_or_else(Vec::new, |(range, broken)| {
                laid.rects(letters, &range, broken)
            });
            let marked = marked.into_iter().map(|rect| rect.translate(offset));
            let marked: Vec<Rect> = marked.collect();
            for rect in &marked {
                painter.rect_filled(*rect, 0.0, colors.selection);
            }
            let at = pos2(laid.origin.x, laid.origin.y) + offset;
            painter.galley(at, laid.galley.clone(), colors.text);
            let linked = || text.spans().iter().any(|(_, look)| look.link.is_some());
            for rect in marked.iter().filter(|_| self.tinted || linked()) {
                let painter = painter.with_clip_rect(rect.intersect(clip));
                let galley = laid.galley.clone();
                painter.galley_with_override_text_color(at, galley, colors.text);
            }
        }
    }
}

impl Laid {
    fn lines(&self, text: &str) -> &[Line] {
        self.lines.get_or_init(|| lines(&self.galley, text))
    }

    fn hit(&self, text: &str, point: Pos2) -> Option<Hit> {
        let point = point - self.origin;
        let off = |line: &Line| {
            let y = line.y;
            (y.min - point.y).max(point.y - y.max).max(0.0)
        };
        let line = self
            .lines(text)
            .iter()
            .min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let away = |stop: &(usize, f32)| (stop.1 - point.x).abs();
        let near = line
            .stops
            .iter()
            .min_by(|a, b| away(a).total_cmp(&away(b)))?;
        let last = line.stops.len().saturating_sub(2);
        let letters = line.stops[..=last].iter().rev();
        let under = letters.clone().find(|stop| stop.1 <= point.x);
        Some(Hit {
            near: near.0,
            under: under.or(line.stops.first())?.0,
        })
    }

    /// The boxes around a range, one to a line, with a narrow one for each line break in it. `broken`
    /// says that the range goes on past the text's end.
    fn rects(&self, text: &str, range: &Range<usize>, broken: bool) -> Vec<Rect> {
        let mut rects = Vec::new();
        let lines = self.lines(text);
        for (index, line) in lines.iter().enumerate() {
            let (Some(first), Some(last)) = (line.stops.first(), line.stops.last()) else {
                continue;
            };
            let (from, to) = (range.start.max(first.0), range.end.min(last.0));
            let breaks = if index + 1 == lines.len() {
                broken
            } else {
                line.hard && range.contains(&last.0)
            };
            let across = |offset: usize| {
                let after = line.stops.partition_point(|stop| stop.0 < offset);
                line.stops.get(after).unwrap_or(last).1
            };
            if from < to {
                let x = Rangef::new(across(from), across(to));
                rects.push(Rect::from_x_y_ranges(x, line.y).translate(self.origin));
            }
            if breaks {
                let x = Rangef::new(last.1, last.1 + BREAK);
                rects.push(Rect::from_x_y_ranges(x, line.y).translate(self.origin));
            }
        }
        rects
    }
}

/// The gaps between the letters of each line. egui lays out characters; a letter can be several.
fn lines(galley: &Galley, text: &str) -> Vec<Line> {
    let mut starts = text.grapheme_indices(true).map(|(at, _)| at).peekable();
    let mut letters = text.char_indices().peekable();
    let mut lines: Vec<Line> = Vec::with_capacity(galley.rows.len());
    for placed in &galley.rows {
        let mut stops = Vec::with_capacity(placed.row.glyphs.len() + 1);
        let mut end = placed.pos.x;
        for glyph in &placed.row.glyphs {
            let x = placed.pos.x + glyph.pos.x;
            end = end.max(x + glyph.advance_width);
            // A glyph that stands for no character of its own belongs to the one before.
            let Some((at, _)) = letters.next_if(|(_, letter)| *letter == glyph.chr) else {
                continue;
            };
            if starts.next_if_eq(&at).is_some() {
                stops.push((at, x));
            }
        }
        let at = letters.peek().map_or(text.len(), |(at, _)| *at);
        stops.push((at, end));
        if placed.ends_with_newline {
            letters.next();
            starts.next();
        }
        lines.push(Line {
            y: placed.rect().y_range(),
            stops,
            hard: placed.ends_with_newline,
        });
    }
    if let Some(stop) = lines.last_mut().and_then(|line| line.stops.last_mut()) {
        stop.0 = text.len();
    }
    lines
}

/// How far lists set their text in.
pub fn list_indent(theme: &Theme, depth: usize) -> f32 {
    theme.scaled(LIST) * depth as f32
}

fn indent(theme: &Theme, block: &Block) -> f32 {
    list_indent(theme, block.depth) + theme.scaled(QUOTE) * block.quotes as f32
}

/// The width of each column: what its longest cell needs, or where there is no room for that, its
/// longest word and a share of what is left.
fn column_widths(rows: &[Vec<Text>], cells: &[Arc<Galley>], room: f32, gap: f32) -> Vec<f32> {
    let count = rows.first().map_or(0, Vec::len);
    let room = (room - gap * (count as f32 - 1.0)).max(1.0);
    let widest: Vec<f32> = (0..count)
        .map(|column| {
            let cells = cells.iter().skip(column).step_by(count);
            cells.map(|cell| cell.size().x).fold(1.0, f32::max)
        })
        .collect();
    let all: f32 = widest.iter().sum();
    if all <= room {
        return widest;
    }
    let narrowest: Vec<f32> = (0..count)
        .map(|column| {
            let cells = cells.iter().skip(column).step_by(count);
            cells.map(|cell| longest_word(cell)).fold(1.0, f32::max)
        })
        .collect();
    let least: f32 = narrowest.iter().sum();
    if least >= room {
        return shares(&narrowest, room);
    }
    let share = (room - least) / (all - least);
    let pairs = narrowest.iter().zip(&widest);
    pairs
        .map(|(narrow, wide)| narrow + (wide - narrow) * share)
        .collect()
}

/// Divides the room among columns that all need more than there is. Those that need less than an even
/// share get what they need, and the rest share what is left.
fn shares(needs: &[f32], room: f32) -> Vec<f32> {
    let mut order: Vec<usize> = (0..needs.len()).collect();
    order.sort_by(|a, b| needs[*a].total_cmp(&needs[*b]));
    let mut given = vec![0.0; needs.len()];
    let mut left = room;
    for (done, column) in order.into_iter().enumerate() {
        given[column] = needs[column].min(left / (needs.len() - done) as f32);
        left -= given[column];
    }
    given
}

fn longest_word(galley: &Galley) -> f32 {
    let glyphs = galley.rows.iter().flat_map(|row| &row.row.glyphs);
    let (mut start, mut longest) = (None, 0.0_f32);
    for glyph in glyphs {
        if glyph.chr.is_whitespace() {
            start = None;
        } else {
            let start = *start.get_or_insert(glyph.pos.x);
            longest = longest.max(glyph.pos.x + glyph.advance_width - start);
        }
    }
    longest.ceil() + 1.0
}

/// How a text of a block looks where nothing marks it.
struct Style<'a> {
    theme: &'a Theme,
    size: f32,
    /// The height of a line, over the size of its letters.
    leading: f32,
    strong: bool,
    code: bool,
    color: Color32,
}

impl<'a> Style<'a> {
    fn of(theme: &'a Theme, speaker: Speaker, block: &Block, index: usize) -> Self {
        let marker = block.marker.is_some() && index == 0;
        let index = index - usize::from(block.marker.is_some() && index > 0);
        let style = Self {
            theme,
            size: theme.text,
            leading: 1.45,
            strong: false,
            code: false,
            color: match speaker {
                Speaker::Refusal => theme.colors.danger,
                _ => theme.colors.text,
            },
        };
        if marker {
            return style;
        }
        match &block.kind {
            Kind::Heading(level, _) => Self {
                size: theme
                    .scaled(match level {
                        1 => 22.0,
                        2 => 19.0,
                        _ => 16.0,
                    })
                    .round(),
                leading: 1.3,
                strong: true,
                ..style
            },
            Kind::Code { .. } => Self {
                size: theme.scaled(13.0).round(),
                code: true,
                ..style
            },
            Kind::Table { rows, .. } => Self {
                strong: rows.first().is_some_and(|head| index < head.len()),
                ..style
            },
            Kind::Image { .. } => Self {
                color: theme.colors.muted,
                ..style
            },
            Kind::Paragraph(_) | Kind::Rule => style,
        }
    }

    fn job(&self, text: &Text, width: f32) -> LayoutJob {
        let mut job = LayoutJob {
            wrap: TextWrapping {
                max_width: width,
                ..TextWrapping::default()
            },
            ..LayoutJob::default()
        };
        let letters = text.as_str();
        let plain = Look::default();
        let mut at = 0;
        for (range, look) in text.spans() {
            if at < range.start {
                job.append(&letters[at..range.start], 0.0, self.format(&plain));
            }
            job.append(&letters[range.clone()], 0.0, self.format(look));
            at = range.end;
        }
        if at < letters.len() || letters.is_empty() {
            job.append(&letters[at..], 0.0, self.format(&plain));
        }
        job
    }

    fn format(&self, look: &Look) -> TextFormat {
        let code = self.code || look.code;
        let size = if look.code && !self.code {
            (self.size * 0.88).round()
        } else {
            self.size
        };
        let family = if code {
            FontFamily::Monospace
        } else {
            FontFamily::Proportional
        };
        let color = if look.link.is_some() {
            self.theme.colors.link
        } else {
            self.color
        };
        let mut format = TextFormat::simple(FontId::new(size, family), color);
        if self.strong || look.strong {
            format.coords = fonts::strong();
        }
        format.line_height = Some((self.size * self.leading).round());
        format.italics = look.emphasis;
        if look.link.is_some() {
            format.underline = Stroke::new(1.0, color);
        }
        if look.strike {
            format.strikethrough = Stroke::new(1.0, color);
        }
        format
    }
}
