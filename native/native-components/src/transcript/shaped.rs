//! One block, laid out and painted.

use super::lead::leads;
use super::title;
use crate::Theme;
use native_markdown::{Align, Block, Kind, Longest, Look, Piece, Speaker, Text};
use native_toolkit::{Backend, Job, Laid, Line, Lines, Point, Rect, Spot, Style};
use std::ops::Range;
use std::rc::Rc;

/// How wide a selected line break shows, in pixels: a mark of layout, not a token.
const BREAK: f32 = 6.0;

/// A place a pointer is at, as offsets into a text.
#[derive(Clone, Copy)]
pub struct Hit {
    /// The nearest gap between letters.
    pub near: usize,
    /// The start of the letter under the pointer.
    pub under: usize,
}

/// A text of the block, and the space that belongs to it, from the block's top left.
pub struct Set {
    laid: Rc<Laid>,
    origin: Point,
    area: Rect,
}

/// A block's texts, in the order [`Block::texts`] gives them.
#[derive(Default)]
pub struct Shaped {
    pub texts: Vec<Set>,
    pub height: f32,
    /// Where a table's rows end.
    rules: Vec<f32>,
    left: f32,
    width: f32,
    /// How wide what it shows is, from its left edge.
    pub reach: f32,
    /// How far it is set in from the conversation's left edge.
    pub inset: f32,
    /// How far the box it is in is set in, for what a person wrote.
    pub boxed: f32,
    /// What a title was laid out as.
    title: Option<Rc<Laid>>,
    /// Whether its text has a color that can't be read on the selection's, as a link's can't either.
    is_tinted: bool,
}

/// Lays texts out. A text laid out before in the same way is taken over as it is.
struct Setter<'a> {
    backend: &'a mut dyn Backend,
    earlier: std::vec::IntoIter<Set>,
}

/// Whether a text laid out before looks as it's asked for now. Where it took a single line, it does in
/// any width that has room for the line.
fn fits(earlier: &Laid, job: &Job) -> bool {
    let before = &earlier.job;
    let is_same = before.text == job.text && before.styles == job.styles;
    let is_single = earlier.count == 1 && earlier.width <= job.width;
    is_same && (is_single || before.width.to_bits() == job.width.to_bits())
}

impl Setter<'_> {
    fn set(&mut self, earlier: Option<&Set>, job: Job) -> Rc<Laid> {
        match earlier {
            Some(set) if fits(&set.laid, &job) => set.laid.clone(),
            _ => self.backend.lay(job),
        }
    }

    /// Lays a text out, and puts it where it goes.
    fn lay(&mut self, look: &Base<'_>, text: &Text, origin: Point, width: f32) -> Set {
        let earlier = self.earlier.next();
        let laid = self.set(earlier.as_ref(), look.job(text, width));
        Set {
            area: Rect::sized(origin, width, laid.height),
            origin,
            laid,
        }
    }
}

impl Shaped {
    /// Lays a block out for a width. `earlier` is what it or an earlier form of it was laid out as.
    pub fn new(
        backend: &mut dyn Backend,
        theme: &Theme,
        (speaker, is_open): (Speaker, bool),
        block: &Block,
        width: f32,
        (earlier, widths): (Self, &mut Widths),
    ) -> Self {
        let mut setter = Setter {
            backend,
            earlier: earlier.texts.into_iter(),
        };
        let code = theme.space.xs;
        let cell = (theme.space.m, theme.space.xs2);
        let left = indent(theme, block);
        let room = (width - left - if block.quotes > 0 { code } else { 0.0 }).max(1.0);
        let mut shaped = Self {
            left,
            width,
            is_tinted: speaker == Speaker::Refusal || matches!(block.kind, Kind::Image { .. }),
            ..Self::default()
        };
        let style = |index| Base::of(theme, speaker, block, index);
        let mut index = 0;
        if let Some(marker) = &block.marker {
            let list = theme.space.m;
            let at = Point::new(left - list, 0.0);
            shaped.texts.push(setter.lay(&style(0), marker, at, list));
            index = 1;
        }
        let bottom = match &block.kind {
            Kind::Heading(_, text) | Kind::Paragraph(text) => {
                let laid = setter.lay(&style(index), text, Point::new(left, 0.0), room);
                let bottom = laid.area.bottom;
                shaped.texts.push(laid);
                bottom
            }
            Kind::Code { lines, .. } => {
                let style = style(index);
                // The box around code that is cut is one, so it has room only where it starts and ends.
                let pad = |is_end| if is_end { code } else { 0.0 };
                let mut y = pad(block.piece.starts());
                for line in lines {
                    let room = (room - 2.0 * code).max(1.0);
                    let laid = setter.lay(&style, line, Point::new(left + code, y), room);
                    y = laid.area.bottom;
                    shaped.texts.push(laid);
                }
                y + pad(block.piece.ends())
            }
            Kind::Lines(lines) => {
                let style = style(index);
                let mut y = 0.0;
                for line in lines {
                    let laid = setter.lay(&style, line, Point::new(left, y), room);
                    y = laid.area.bottom;
                    shaped.texts.push(laid);
                }
                y
            }
            Kind::Image { words, .. } => {
                let room = (room - 2.0 * code).max(1.0);
                let at = Point::new(left + code, code);
                let laid = setter.lay(&style(index), words, at, room);
                let bottom = laid.area.bottom;
                shaped.texts.push(laid);
                bottom + code
            }
            Kind::Table {
                columns,
                rows,
                longest,
                ..
            } => {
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
                let widths = match longest {
                    Some(longest) => {
                        let look = (theme, speaker);
                        widths.of(setter.backend, look, longest, (room, cell.0))
                    }
                    None => {
                        let column = |column| whole.iter().skip(column).step_by(count);
                        let columns = (0..count).map(|it| column(it).cloned().collect());
                        column_widths(&columns.collect::<Vec<_>>(), room, cell.0)
                    }
                };
                // The widths of a table that is cut follow from some of its cells: another that is a little wider runs into
                // the space between two columns, and doesn't wrap.
                let over = longest.as_ref().map_or(0.0, |_| cell.0 / 2.0);
                let mut y = 0.0;
                for (row, cells) in rows.iter().enumerate() {
                    let mut tallest: f32 = 0.0;
                    let mut x = left;
                    for (column, (text, width)) in cells.iter().zip(&widths).enumerate() {
                        let number = row * count + column;
                        let laid = if whole[number].width <= *width + over {
                            whole[number].clone()
                        } else {
                            let job = style(index + number).job(text, *width);
                            setter.set(earlier.get(number), job)
                        };
                        tallest = tallest.max(laid.height);
                        let slack = width - laid.width;
                        let shift = match columns.get(column) {
                            Some(Align::Center) => slack / 2.0,
                            Some(Align::Right) => slack,
                            _ => 0.0,
                        };
                        let corner = Point::new(x, y + cell.1);
                        shaped.texts.push(Set {
                            origin: corner.moved(shift, 0.0),
                            area: Rect::sized(corner, *width, laid.height),
                            laid,
                        });
                        x += width + cell.0;
                    }
                    y += tallest + 2.0 * cell.1;
                    shaped.rules.push(y);
                }
                shaped.width = left + widths.iter().sum::<f32>() + cell.0 * (count as f32 - 1.0);
                y
            }
            Kind::Rule => theme.space.xs2,
            Kind::Title(title) => {
                let laid = setter.backend.lay(title::job(theme, title, is_open, width));
                shaped.reach = laid.width.min(width);
                let height = laid.height;
                shaped.title = Some(laid);
                height
            }
        };
        // A marker stands on the first line of what it marks, however tall that is.
        let texts = shaped.texts.iter().map(|text| text.area.bottom);
        shaped.height = texts.fold(bottom, f32::max).ceil();
        match &block.kind {
            Kind::Title(_) => {}
            Kind::Heading(..) | Kind::Paragraph(_) => {
                let ends = shaped.texts.iter().map(|it| it.origin.x + it.laid.width);
                shaped.reach = ends.fold(0.0, f32::max).ceil().min(width);
            }
            _ => shaped.reach = shaped.width.min(width),
        }
        shaped
    }

    /// The text nearest to a point, and the place in it.
    pub fn hit(&self, block: &Block, point: Point) -> Option<(usize, Hit)> {
        let distance = |set: &Set| {
            let off = |from: f32, to: f32, at: f32| (from - at).max(at - to).max(0.0);
            let area = set.area;
            (
                off(area.top, area.bottom, point.y),
                off(area.left, area.right, point.x),
            )
        };
        let (index, (set, _)) = self.texts.iter().zip(block.texts()).enumerate().min_by(
            |(_, (a, _)), (_, (b, _))| {
                let (a, b) = (distance(a), distance(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            },
        )?;
        Some((index, set.hit(point)?))
    }

    /// The boxes around a range of a text, one to a line.
    pub fn rects(&self, index: usize, range: &Range<usize>) -> Vec<Rect> {
        let set = self.texts.get(index);
        set.map_or_else(Vec::new, |set| set.rects(range, false))
    }

    /// What a title was laid out as.
    pub fn title(&self) -> Option<&Rc<Laid>> {
        self.title.as_ref()
    }

    /// How far from its corner the box around it starts and ends.
    pub fn sides(&self) -> (f32, f32) {
        (self.left, self.width)
    }

    /// The space a text has.
    pub fn area(&self, index: usize) -> Option<Rect> {
        self.texts.get(index).map(|laid| laid.area)
    }

    /// Paints it at `origin`, inside `clip`. `selected` says which range of a text is selected, and whether
    /// the break after the text is too.
    pub fn paint(
        &self,
        backend: &mut dyn Backend,
        clip: Rect,
        theme: &Theme,
        origin: Point,
        block: &Block,
        selected: impl Fn(usize) -> Option<(Range<usize>, bool)>,
    ) {
        let Point { x, y } = origin;
        let across = |down: f32| {
            let y = (y + down).round();
            Rect::new(x + self.left, y - 1.0, x + self.width, y)
        };
        let boxed = Rect::new(self.left, 0.0, self.width, self.height).moved(x, y);
        let behind = |is_on_raised| {
            if is_on_raised {
                theme.bg.base
            } else {
                theme.bg.raised
            }
        };
        let is_quoted = block.quotes > 0;
        match &block.kind {
            // The transcript paints the box of what is cut, since it is one for all the pieces.
            Kind::Code { .. } if block.piece != Piece::default() => {}
            Kind::Code { .. } => backend.fill(boxed, theme.radius.m, behind(is_quoted)),
            Kind::Image { .. } => {
                backend.edge(boxed, theme.radius.m, theme.width.thin, theme.rule);
            }
            Kind::Table { .. } => {
                let last = usize::from(block.piece.ends());
                for down in self.rules.iter().rev().skip(last) {
                    backend.fill(across(*down), 0.0, theme.rule);
                }
            }
            Kind::Rule => backend.fill(across(self.height / 2.0), 0.0, theme.outline),
            Kind::Title(_) | Kind::Heading(..) | Kind::Paragraph(_) | Kind::Lines(_) => {}
        }
        for (index, (set, text)) in self.texts.iter().zip(block.texts()).enumerate() {
            let shown = set.area.moved(x, y);
            if shown.bottom < clip.top || shown.top > clip.bottom {
                continue;
            }
            for (range, _) in text.spans().iter().filter(|(_, look)| look.code) {
                let color = behind(is_quoted || set.is_link(range.start));
                for rect in set.behind(range, theme.space.xs3 * 0.75) {
                    backend.fill(
                        rect.moved(x, y).inset(0.0, 1.0),
                        theme.radius.s / 2.0,
                        color,
                    );
                }
            }
            let marked = selected(index);
            let marked = marked.map_or_else(Vec::new, |(range, broken)| set.rects(&range, broken));
            let marked: Vec<Rect> = marked.iter().map(|rect| rect.moved(x, y)).collect();
            for rect in &marked {
                backend.fill(*rect, 0.0, theme.primary.tint);
            }
            let at = set.origin.moved(x, y);
            backend.text(at, &set.laid, None);
            if !marked.is_empty() && (self.is_tinted || set.has_link()) {
                for rect in &marked {
                    backend.clip(rect.cut(&clip));
                    backend.text(at, &set.laid, Some(theme.ink));
                }
                backend.clip(clip);
            }
        }
    }
}

impl Lines for Shaped {
    fn line_at(&self, y: f32) -> Option<(Spot, f32)> {
        let texts = self.texts.iter().enumerate();
        let lines = texts.flat_map(|(text, set)| {
            let lines = set.laid.lines().iter();
            lines.map(move |line| (text, line, set.origin.y))
        });
        // Beneath the last of them, the nearest.
        let off = |(_, line, down): &(usize, &Line, f32)| {
            let (top, bottom) = (line.top + down, line.bottom + down);
            if bottom > y {
                (false, (top - y).max(0.0))
            } else {
                (true, y - bottom)
            }
        };
        let order = |a: &_, b: &_| {
            let ((a, own), (b, other)) = (off(a), off(b));
            a.cmp(&b).then(own.total_cmp(&other))
        };
        let (text, line, down) = lines.min_by(order)?;
        let offset = line.stops.first()?.0;
        Some((Spot { text, offset }, line.top + down))
    }

    fn top_of(&self, spot: Spot) -> Option<f32> {
        let set = self.texts.get(spot.text)?;
        let mut lines = set.laid.lines().iter().rev();
        let line = lines.find(|line| line.stops.first().is_some_and(|it| it.0 <= spot.offset))?;
        Some(line.top + set.origin.y)
    }
}

impl Set {
    /// Whether the letter at an offset was laid out as a link's, by the line that only a link has under it. Which links
    /// can be followed is asked when a text is laid out, and not in each frame.
    fn is_link(&self, offset: usize) -> bool {
        let styles = &self.laid.job.styles;
        let at = styles.partition_point(|(range, _)| range.end <= offset);
        styles.get(at).is_some_and(|(_, style)| style.underline)
    }

    fn has_link(&self) -> bool {
        self.laid.job.styles.iter().any(|(_, it)| it.underline)
    }

    fn hit(&self, point: Point) -> Option<Hit> {
        let Point { x, y } = point.moved(-self.origin.x, -self.origin.y);
        let off = |line: &Line| (line.top - y).max(y - line.bottom).max(0.0);
        let lines = self.laid.lines().iter();
        let line = lines.min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let away = |stop: &(usize, f32)| (stop.1 - x).abs();
        let stops = line.stops.iter();
        let near = stops.min_by(|a, b| away(a).total_cmp(&away(b)))?;
        let last = line.stops.len().saturating_sub(2);
        let under = line.stops[..=last].iter().rfind(|stop| stop.1 <= x);
        Some(Hit {
            near: near.0,
            under: under.or(line.stops.first())?.0,
        })
    }

    /// The boxes behind code, one to a line, each this much wider at both sides than its letters. A box stays within the
    /// text's own room, and ends before the spaces that hang past the end of its line.
    fn behind(&self, range: &Range<usize>, pad: f32) -> Vec<Rect> {
        let letters = &self.laid.job.text;
        let mut rects = Vec::new();
        for line in self.laid.lines() {
            let (Some(first), Some(last)) = (line.stops.first(), line.stops.last()) else {
                continue;
            };
            let (from, end) = (range.start.max(first.0), range.end.min(last.0));
            let Some(part) = letters.get(from..end.max(from)) else {
                continue;
            };
            let is_broken = end == last.0 && end < letters.len();
            let part = if is_broken { part.trim_end() } else { part };
            rects.extend(self.rects(&(from..from + part.len()), false));
        }
        let fit = |rect: Rect| Rect {
            left: (rect.left - pad).max(self.area.left),
            right: (rect.right + pad).min(self.area.right),
            ..rect
        };
        rects.into_iter().map(fit).collect()
    }

    /// The boxes around a range, one to a line, with a narrow one for each line break in it. `broken`
    /// says that the range goes on past the text's end.
    fn rects(&self, range: &Range<usize>, broken: bool) -> Vec<Rect> {
        let mut rects = Vec::new();
        let lines = self.laid.lines();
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
            let mut add = |left: f32, right: f32| {
                let rect = Rect::new(left, line.top, right, line.bottom);
                rects.push(rect.moved(self.origin.x, self.origin.y));
            };
            if from < to {
                add(across(from), across(to));
            }
            if breaks {
                add(last.1, last.1 + BREAK);
            }
        }
        rects
    }
}

/// How far lists set their text in.
pub fn list_indent(theme: &Theme, depth: usize) -> f32 {
    theme.space.m * depth as f32
}

fn indent(theme: &Theme, block: &Block) -> f32 {
    list_indent(theme, block.depth) + theme.space.xs * block.quotes as f32
}

/// How many tables' widths are kept.
const TABLES: usize = 4;

/// The columns' widths of the tables that are cut and were laid out last, which every piece of one asks for.
#[derive(Default)]
pub struct Widths(Vec<(WidthsOf, Vec<f32>)>);

/// What the widths of a table's columns follow from.
#[derive(PartialEq)]
struct WidthsOf {
    longest: Longest,
    /// The room there is, by its bits.
    room: u32,
    /// How a cell's letters are set, in the head and beneath it, and the fonts.
    styles: [Style; 2],
    fonts: u64,
}

impl Widths {
    fn of(
        &mut self,
        backend: &mut dyn Backend,
        (theme, speaker): (&Theme, Speaker),
        longest: &Longest,
        (room, gap): (f32, f32),
    ) -> Vec<f32> {
        let of = WidthsOf {
            longest: longest.clone(),
            room: room.to_bits(),
            styles: [true, false].map(|is_head| Base::cell(theme, speaker, is_head).style),
            fonts: backend.fonts(),
        };
        if let Some((_, widths)) = self.0.iter().find(|(own, _)| *own == of) {
            return widths.clone();
        }
        let columns = longest.iter().map(|cells| {
            let cells = cells.iter().enumerate();
            let laid = cells.map(|(cell, text)| {
                let base = Base::cell(theme, speaker, cell == 0);
                backend.lay(base.job(text, f32::INFINITY))
            });
            laid.collect()
        });
        let columns: Vec<Vec<_>> = columns.collect();
        let widths = column_widths(&columns, room, gap);
        self.0.truncate(TABLES - 1);
        self.0.insert(0, (of, widths.clone()));
        widths
    }
}

/// The width of each column, by its cells: what its longest cell needs, or where there is no room for that, its longest
/// word and a share of what is left.
fn column_widths(columns: &[Vec<Rc<Laid>>], room: f32, gap: f32) -> Vec<f32> {
    let room = (room - gap * (columns.len() as f32 - 1.0)).max(1.0);
    let most = |of: fn(&Laid) -> f32| -> Vec<f32> {
        let columns = columns.iter();
        columns
            .map(|cells| cells.iter().map(|cell| of(cell)).fold(1.0, f32::max))
            .collect()
    };
    let widest = most(|cell| cell.width);
    let all: f32 = widest.iter().sum();
    if all <= room {
        return widest;
    }
    let narrowest = most(Laid::longest_word);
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

/// How a text of a block looks where nothing marks it.
struct Base<'a> {
    theme: &'a Theme,
    style: Style,
}

impl<'a> Base<'a> {
    fn of(theme: &'a Theme, speaker: Speaker, block: &Block, index: usize) -> Self {
        let is_marker = block.marker.is_some() && index == 0;
        let index = index - usize::from(block.marker.is_some() && index > 0);
        let style = Self::reading(theme, speaker);
        let style = match &block.kind {
            _ if is_marker => style,
            Kind::Heading(level, _) => {
                let size = match level {
                    1 => theme.size.xl,
                    2 => theme.size.l,
                    _ => theme.size.m,
                };
                let size = size.round();
                Style {
                    line: (size * theme.leading.heading).round(),
                    ..theme.heading(size, style.color)
                }
            }
            Kind::Code { .. } => theme.code(style.color),
            // As large as other text: here it isn't set among any.
            Kind::Lines(_) => style.in_family(theme.font.code.clone()),
            Kind::Table { rows, above, .. } => {
                let is_head = rows.first().is_some_and(|head| index < head.len());
                return Self::cell(theme, speaker, is_head && *above == 0);
            }
            Kind::Image { .. } => Style {
                color: theme.muted,
                ..style
            },
            Kind::Title(_) | Kind::Paragraph(_) | Kind::Rule => style,
        };
        Self { theme, style }
    }

    fn reading(theme: &Theme, speaker: Speaker) -> Style {
        theme.reading(match speaker {
            Speaker::Refusal => theme.danger.ink,
            Speaker::Step => theme.muted,
            _ => theme.ink,
        })
    }

    /// A table's cell, in its head or beneath it.
    fn cell(theme: &'a Theme, speaker: Speaker, is_head: bool) -> Self {
        let style = Self::reading(theme, speaker);
        let weight = if is_head { theme.strong } else { style.weight };
        Self {
            theme,
            style: style.weighing(weight),
        }
    }

    fn job(&self, text: &Text, width: f32) -> Job {
        let letters = text.as_str();
        let mut job = Job {
            text: String::with_capacity(letters.len()),
            styles: Vec::with_capacity(text.spans().len() + 1),
            width,
        };
        let mut at = 0;
        let links = leads(text);
        for (range, look) in text.spans() {
            let link = links.partition_point(|it| it.range.end <= range.start);
            let is_link = links
                .get(link)
                .is_some_and(|it| it.range.contains(&range.start));
            if at < range.start {
                job.push(&letters[at..range.start], self.style.clone());
            }
            job.push(&letters[range.clone()], self.styled(look, is_link));
            at = range.end;
        }
        if at < letters.len() || letters.is_empty() {
            job.push(&letters[at..], self.style.clone());
        }
        job
    }

    fn styled(&self, look: &Look, is_link: bool) -> Style {
        let own = self.style.clone();
        let is_code = own.family == self.theme.font.code;
        Style {
            size: if look.code && !is_code {
                (own.size * 0.88).round()
            } else {
                own.size
            },
            color: if is_link {
                self.theme.primary.ink
            } else {
                own.color
            },
            family: if look.code {
                self.theme.font.code.clone()
            } else {
                own.family.clone()
            },
            weight: if look.strong {
                own.weight.max(self.theme.strong)
            } else {
                own.weight
            },
            italic: look.emphasis,
            underline: is_link,
            strikethrough: look.strike,
            ..own
        }
    }
}
