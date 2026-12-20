//! Where every block of a conversation is, without laying every block out in every frame.
//!
//! Only what is in view is laid out and kept. A block out of view has the height it was measured at,
//! and one that isn't measured for the present width, text size, scale, and fonts has an estimate,
//! which a little of each frame replaces. The view holds on to a block, so it doesn't move meanwhile.

use super::shaped::Shaped;
use crate::Theme;
use eframe::egui::epaint::text::FontsView;
use eframe::egui::{Context, FontId, Galley, Pos2, Rect, pos2};
use native_markdown::{Block, Conversation, Kind, Speaker};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a frame lays text out for what is out of view. What it took for the view counts too.
const MEASURING: Duration = Duration::from_micros(600);
/// Between what the person wrote and the edges of its box.
const PADDING: f32 = 12.0;
/// Between a quote and the top and bottom of its box.
const QUOTED: f32 = 8.0;
/// Between two messages.
const APART: f32 = 24.0;

/// What a block's height depends on, besides the block.
#[derive(Clone, PartialEq)]
struct Metrics {
    width: f32,
    text: f32,
    fonts: FontState,
}

/// Changes when text laid out earlier can't be shown any more: the fonts are others, the scale is,
/// or egui has emptied the texture that holds the letters.
#[derive(Clone)]
struct FontState {
    sample: Arc<Galley>,
    scale: f32,
}

impl PartialEq for FontState {
    fn eq(&self, other: &Self) -> bool {
        // egui lays a text out again only in those cases, as long as each pass asks for it.
        Arc::ptr_eq(&self.sample, &other.sample) && self.scale.to_bits() == other.scale.to_bits()
    }
}

/// A block's place.
pub struct Row {
    pub message: usize,
    pub block: usize,
    /// The top of the block, from the top of everything.
    pub top: f64,
    pub height: f32,
    /// The space that belongs to it above and below, for text of the usual size.
    above: f32,
    below: f32,
    /// The metrics its height was measured with, counted from 1.
    measured: u64,
    shaped: Shaped,
    /// The look it was laid out in, counted from 1. 0 where it's not laid out, or not as it is now.
    drawn: u64,
    /// What an accessibility tool was told of it.
    pub told: Option<Told>,
}

/// Where a block was when an accessibility tool was last told of it.
#[derive(Clone, Copy, PartialEq)]
pub struct Told {
    pub top: f64,
    pub height: f32,
    pub width: f32,
    /// Whether it was told where the block's parts are.
    pub parts: bool,
}

/// What the view holds on to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    /// The end, however much arrives.
    End,
    /// A block, and how far its top is above the view's.
    Block {
        message: usize,
        block: usize,
        shift: f32,
    },
}

pub struct Rows {
    rows: Vec<Row>,
    /// The first row of each message.
    first: Vec<usize>,
    pub anchor: Anchor,
    metrics: Option<Metrics>,
    theme: Theme,
    measure: u64,
    draw: u64,
    /// Whether a top is out of date.
    moved: bool,
    unmeasured: bool,
    /// From the top of everything to the bottom, and to the top of the view.
    pub height: f64,
    pub offset: f64,
    /// The height of the view.
    view: f32,
    /// How long this pass has laid out what is in view.
    laying: Duration,
    /// The rows in view.
    pub shown: Range<usize>,
}

impl Rows {
    pub fn new(theme: Theme) -> Self {
        Self {
            rows: Vec::new(),
            first: Vec::new(),
            anchor: Anchor::End,
            metrics: None,
            theme,
            measure: 0,
            draw: 0,
            moved: true,
            unmeasured: false,
            height: 0.0,
            offset: 0.0,
            view: 0.0,
            laying: Duration::ZERO,
            shown: 0..0,
        }
    }

    pub fn all(&self) -> &[Row] {
        &self.rows
    }

    /// Every row, to note what was told of it.
    pub fn all_mut(&mut self) -> &mut [Row] {
        &mut self.rows
    }

    /// The rows of a message.
    pub fn of(&self, message: usize) -> Range<usize> {
        let end = self.first.get(message + 1).copied();
        self.first[message]..end.unwrap_or(self.rows.len())
    }

    pub fn row(&self, message: usize, block: usize) -> Option<usize> {
        let rows = self.first.get(message).map(|_| self.of(message))?;
        Some(rows.start + block).filter(|row| rows.contains(row))
    }

    /// What a row is laid out as, where it's in view.
    pub fn shaped(&self, row: usize) -> Option<&Shaped> {
        let row = &self.rows[row];
        (row.drawn == self.draw && row.drawn > 0).then_some(&row.shaped)
    }

    /// Takes over a message's blocks, of which those from `from` on have changed.
    pub fn changed(&mut self, conversation: &Conversation, message: usize, from: usize) {
        while self.first.len() <= message {
            self.first.push(self.rows.len());
        }
        let said = &conversation.messages()[message];
        let blocks = said.blocks();
        let old = self.of(message);
        let mut earlier = self.rows[old.start + from..old.end]
            .iter_mut()
            .map(|row| (std::mem::take(&mut row.shaped), row.height))
            .collect::<Vec<_>>()
            .into_iter();
        let rows: Vec<Row> = (from..blocks.len())
            .map(|index| {
                let block = &blocks[index];
                let (shaped, height) = earlier.next().unwrap_or_default();
                let (above, below) = around(conversation, message, index);
                Row {
                    message,
                    block: index,
                    top: 0.0,
                    height: if height > 0.0 {
                        height
                    } else {
                        self.estimate(block)
                    },
                    above,
                    below,
                    measured: 0,
                    shaped,
                    drawn: 0,
                    told: None,
                }
            })
            .collect();
        let added = rows.len() as isize - (old.end - old.start - from) as isize;
        self.rows.splice(old.start + from..old.end, rows);
        if let Some(last) = from.checked_sub(1) {
            // It isn't the last any more.
            self.rows[old.start + last].below = around(conversation, message, last).1;
        }
        for first in &mut self.first[message + 1..] {
            *first = first.saturating_add_signed(added);
        }
        self.moved = true;
        self.unmeasured = true;
    }

    fn estimate(&self, block: &Block) -> f32 {
        let width = self.metrics.as_ref().map_or(700.0, |metrics| metrics.width);
        let line = self.theme.text * 1.45;
        let letters = (width / (self.theme.text * 0.5)).max(1.0);
        let lines = |text: &str| (text.len() as f32 / letters).ceil().max(1.0);
        let height = match &block.kind {
            Kind::Heading(_, text) | Kind::Paragraph(text) => line * lines(text.as_str()),
            Kind::Code { lines: code, .. } => line * code.len() as f32 + 24.0,
            Kind::Table { rows, .. } => (line + 14.0) * rows.len() as f32,
            Kind::Image { .. } => line + 24.0,
            Kind::Rule => 9.0,
        };
        height.ceil()
    }

    /// Fits everything to a view, lays out what is in it, and says whether some heights are still
    /// estimates.
    pub fn settle(
        &mut self,
        ctx: &Context,
        conversation: &Conversation,
        theme: &Theme,
        width: f32,
        view: f32,
    ) {
        self.refresh(ctx, theme, width);
        self.view = view;
        let before = self.shown.clone();
        let start = Instant::now();
        ctx.fonts_mut(|fonts| {
            loop {
                self.place();
                self.offset = self.anchored();
                self.shown = self.within(self.offset, f64::from(view));
                // From what the view holds on to, so that no more is laid out than it has room for.
                let undrawn = |row: &usize| self.rows[*row].drawn != self.draw;
                let mut rows = self.shown.clone();
                let next = if self.anchor == Anchor::End {
                    rows.rfind(undrawn)
                } else {
                    rows.find(undrawn)
                };
                let Some(row) = next else {
                    return;
                };
                self.lay(fonts, conversation, row);
            }
        });
        self.laying += start.elapsed();
        for row in before {
            if !self.shown.contains(&row)
                && let Some(row) = self.rows.get_mut(row)
            {
                row.shaped = Shaped::default();
                row.drawn = 0;
            }
        }
    }

    /// Notices what changed in how everything looks.
    fn refresh(&mut self, ctx: &Context, theme: &Theme, width: f32) {
        let sample = ctx.fonts_mut(|fonts| {
            let font = FontId::proportional(14.0);
            fonts.layout_no_wrap("Aa".to_owned(), font, eframe::egui::Color32::BLACK)
        });
        let fonts = FontState {
            sample,
            scale: ctx.pixels_per_point(),
        };
        let stale = (self.metrics.as_ref()).is_some_and(|metrics| metrics.fonts != fonts);
        if stale {
            // Their letters may be gone from the texture.
            for row in &mut self.rows {
                row.shaped = Shaped::default();
            }
        }
        let metrics = Metrics {
            width,
            text: theme.text,
            fonts,
        };
        let remeasure = self.metrics.as_ref() != Some(&metrics);
        if remeasure || *theme != self.theme {
            self.draw += 1;
        }
        if remeasure {
            self.measure += 1;
            self.unmeasured = true;
            // The gaps follow the text's size.
            self.moved = true;
        }
        self.metrics = Some(metrics);
        self.theme = *theme;
    }

    /// Works out every top.
    fn place(&mut self) {
        if !std::mem::take(&mut self.moved) {
            return;
        }
        let scale = self.theme.scaled(1.0);
        let mut y = f64::from(EDGE * scale);
        for row in &mut self.rows {
            y += f64::from((row.above * scale).round());
            row.top = y;
            y += f64::from(row.height + (row.below * scale).round());
        }
        self.height = y + f64::from(EDGE * scale);
    }

    fn anchored(&self) -> f64 {
        let last = (self.height - f64::from(self.view)).max(0.0);
        let offset = match self.anchor {
            Anchor::End => last,
            Anchor::Block {
                message,
                block,
                shift,
            } => {
                let row = self.row(message, block);
                row.map_or(last, |row| self.rows[row].top + f64::from(shift))
            }
        };
        offset.clamp(0.0, last).round()
    }

    fn within(&self, offset: f64, height: f64) -> Range<usize> {
        let bottom = |row: &Row| row.top + f64::from(row.height);
        let start = self.rows.partition_point(|row| bottom(row) < offset);
        let end = self.rows.partition_point(|row| row.top <= offset + height);
        start..end.max(start)
    }

    /// Lays a row out as it must look now.
    fn lay(&mut self, fonts: &mut FontsView<'_>, conversation: &Conversation, row: usize) {
        if self.rows[row].drawn == self.draw {
            return;
        }
        let shaped = std::mem::take(&mut self.rows[row].shaped);
        let shaped = self.shape(fonts, conversation, row, shaped);
        let height = shaped.height;
        self.rows[row].shaped = shaped;
        self.rows[row].drawn = self.draw;
        self.measured(row, height);
    }

    fn shape(
        &self,
        fonts: &mut FontsView<'_>,
        conversation: &Conversation,
        row: usize,
        earlier: Shaped,
    ) -> Shaped {
        let Row { message, block, .. } = self.rows[row];
        let said = &conversation.messages()[message];
        let width = self.metrics.as_ref().map_or(1.0, |metrics| metrics.width);
        let width = width - 2.0 * self.inset(said.speaker);
        let block = &said.blocks()[block];
        Shaped::new(fonts, &self.theme, said.speaker, block, width, earlier)
    }

    /// How far a quote's box reaches above and below its text.
    pub fn quoted(&self) -> f32 {
        self.theme.scaled(QUOTED)
    }

    /// How far a message sets its blocks in.
    pub fn inset(&self, speaker: Speaker) -> f32 {
        if speaker == Speaker::Person {
            self.theme.scaled(PADDING)
        } else {
            0.0
        }
    }

    /// Notes a row's height.
    fn measured(&mut self, row: usize, height: f32) {
        let Row {
            message,
            block,
            height: old,
            ..
        } = self.rows[row];
        self.rows[row].measured = self.measure;
        if old.to_bits() == height.to_bits() {
            return;
        }
        // The line at the top of the view stays there, about as far down its block as it was.
        if let Anchor::Block {
            message: held,
            block: at,
            shift,
        } = &mut self.anchor
            && (*held, *at) == (message, block)
            && *shift > 0.0
            && *shift < old
        {
            *shift *= height / old;
        }
        let row = &mut self.rows[row];
        row.height = height;
        if let Some(told) = &mut row.told {
            told.parts = false;
        }
        self.moved = true;
    }

    /// Spends a little time on measuring what is out of view. Returns whether some is left.
    pub fn measure(&mut self, ctx: &Context, conversation: &Conversation) -> bool {
        let laying = std::mem::take(&mut self.laying);
        if !self.unmeasured {
            return false;
        }
        let start = Instant::now();
        self.unmeasured = ctx.fonts_mut(|fonts| {
            // From the view outwards, since the next to be seen is near.
            let above = (0..self.shown.start).rev();
            let below = self.shown.start..self.rows.len();
            let (mut above, mut below) = (above.fuse(), below.fuse());
            loop {
                let behind = |row: &usize| self.rows[*row].measured != self.measure;
                let pair = [below.find(behind), above.find(behind)];
                if pair == [None, None] {
                    return false;
                }
                for row in pair.into_iter().flatten() {
                    if laying + start.elapsed() > MEASURING {
                        return true;
                    }
                    let height = self
                        .shape(fonts, conversation, row, Shaped::default())
                        .height;
                    self.measured(row, height);
                }
            }
        });
        self.unmeasured
    }

    /// Moves the view to an offset from the top of everything.
    pub fn scroll_to(&mut self, offset: f64) {
        let last = self.height - f64::from(self.view);
        if offset >= last - 1.0 {
            self.anchor = Anchor::End;
            return;
        }
        self.hold_at(offset.max(0.0));
    }

    /// Holds on to the first block in a view that starts at an offset.
    fn hold_at(&mut self, offset: f64) {
        let above = |row: &Row| row.top + f64::from(row.height) <= offset;
        if let Some(row) = self.rows.get(self.rows.partition_point(above)) {
            self.anchor = Anchor::Block {
                message: row.message,
                block: row.block,
                shift: (offset - row.top) as f32,
            };
        }
    }

    /// Stays where the view is, also when more arrives.
    pub fn hold(&mut self) {
        if self.anchor == Anchor::End && self.height > f64::from(self.view) {
            self.hold_at(self.offset);
        }
    }

    /// Moves the view, from where it's going to be after what has moved it already.
    pub fn scroll_by(&mut self, distance: f64) {
        self.scroll_to(self.anchored() + distance);
    }

    /// Whether laying out the view has taken all that this frame has for what is out of view.
    pub fn busy(&self) -> bool {
        self.laying >= MEASURING
    }

    /// Changes whenever everything has to be laid out again.
    pub fn look(&self) -> u64 {
        self.draw
    }

    /// The height of the view.
    pub fn view(&self) -> f64 {
        f64::from(self.view)
    }

    /// How far there is to scroll.
    pub fn length(&self) -> f64 {
        (self.height - f64::from(self.view)).max(0.0)
    }

    /// Takes the offset from where the view has been moved to.
    pub fn place_view(&mut self) {
        self.offset = self.anchored();
    }

    pub fn at_end(&self) -> bool {
        self.offset >= self.height - f64::from(self.view) - 1.0
    }

    /// Brings a part of a row into view, with some space around it.
    pub fn reveal(
        &mut self,
        ctx: &Context,
        conversation: &Conversation,
        row: usize,
        part: impl FnOnce(&Shaped) -> Option<Rect>,
    ) {
        ctx.fonts_mut(|fonts| self.lay(fonts, conversation, row));
        self.place();
        let space = 24.0_f32.min(self.view / 4.0);
        let held = &self.rows[row];
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(0.0, held.height));
        let part = part(&held.shaped).unwrap_or(whole);
        let top = held.top + f64::from(part.top() - space);
        let bottom = held.top + f64::from(part.bottom() + space - self.view);
        let shift = if top < self.offset {
            part.top() - space
        } else if bottom > self.offset {
            part.bottom() + space - self.view
        } else {
            return;
        };
        self.anchor = Anchor::Block {
            message: held.message,
            block: held.block,
            shift,
        };
        // It is dropped again if it isn't in view after all.
        self.shown = self.shown.start.min(row)..self.shown.end.max(row + 1);
    }
}

/// Above the first block and below the last.
const EDGE: f32 = 12.0;

/// The space above and below a block that belongs to it, for text of the usual size.
fn around(conversation: &Conversation, message: usize, block: usize) -> (f32, f32) {
    let said = &conversation.messages()[message];
    let blocks = said.blocks();
    let quoted = |index: Option<usize>| {
        let block = index.and_then(|index| blocks.get(index));
        block.is_some_and(|block| block.quotes > 0)
    };
    let (before, after) = (block.checked_sub(1), block + 1);
    let own = quoted(Some(block));
    let padding = |edge| if edge { QUOTED } else { 0.0 };
    let (mut above, mut below) = (
        padding(own && !quoted(before)),
        padding(own && !quoted(Some(after))),
    );
    let person = said.speaker == Speaker::Person;
    if before.is_some() {
        above += space_above(&blocks[block]);
    } else {
        above += if message == 0 { 0.0 } else { APART };
        above += if person { PADDING } else { 0.0 };
    }
    if person && after == blocks.len() {
        below += PADDING;
    }
    (above, below)
}

/// The space between a block and the one above it.
fn space_above(block: &Block) -> f32 {
    match &block.kind {
        Kind::Heading(1..=2, _) => 22.0,
        Kind::Heading(..) => 16.0,
        _ if block.close => 4.0,
        _ => 12.0,
    }
}
