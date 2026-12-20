//! One frame: lays out, and records what is painted.

use crate::field::Kept;
use crate::text::{Fonts, Text};
use native_toolkit::accesskit::{Node, NodeId};
use native_toolkit::{Backend, Color, Drag, Event, Field, Job, Laid, Point, Rect, Shape};
use parley::{Layout, PositionedLayoutItem};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// Something painted, as a painter would be told it.
#[derive(Clone, Debug)]
pub enum Paint {
    /// What follows shows only in here.
    Clip(Rect),
    /// A box, how round its corners are, and its color.
    Fill(Rect, f32, Color),
    /// A box's edge, with its width.
    Edge(Rect, f32, f32, Color),
    /// Letters of one size and color, each by its number in the font, and where its baseline starts.
    Glyphs(f32, Color, Vec<(u32, Point)>),
}

/// What outlives the frames.
pub struct Kit {
    pub fonts: Fonts,
    pub fields: HashMap<NodeId, Kept>,
    /// What the last frame painted.
    pub painted: Vec<Paint>,
    /// What an accessibility tool is told next, and where the focus is.
    pub nodes: Vec<(NodeId, Node)>,
    pub focus: NodeId,
    pub copied: Option<String>,
    /// Whether another frame was asked for.
    pub is_awake: bool,
}

pub struct Frame<'a> {
    pub kit: &'a mut Kit,
    pub clip: Rect,
}

impl Frame<'_> {
    fn letters(&mut self, layout: &Layout<Color>, at: Point, color: Option<Color>) {
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let color = color.unwrap_or(run.style().brush);
                let metrics = *run.run().font_metrics();
                let (left, across) = (at.x + run.offset(), run.advance());
                let mut rule = |offset: f32, size: f32| {
                    let top = at.y + (run.baseline() - offset).round();
                    let rect = Rect::sized(Point::new(left, top), across, size.round().max(1.0));
                    self.kit.painted.push(Paint::Fill(rect, 0.0, color));
                };
                if run.style().underline.is_some() {
                    rule(metrics.underline_offset, metrics.underline_size);
                }
                if run.style().strikethrough.is_some() {
                    rule(metrics.strikethrough_offset, metrics.strikethrough_size);
                }
                let glyphs = run.positioned_glyphs();
                let glyphs = glyphs.map(|glyph| (glyph.id, at.moved(glyph.x, glyph.y)));
                let size = run.run().font_size();
                let glyphs = Paint::Glyphs(size, color, glyphs.collect());
                self.kit.painted.push(glyphs);
            }
        }
    }
}

impl Backend for Frame<'_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.kit.fonts.lay(job)
    }

    fn fonts(&self) -> u64 {
        // They are there from the start, and never change.
        1
    }

    fn clip(&mut self, rect: Rect) {
        self.clip = rect;
        self.kit.painted.push(Paint::Clip(rect));
    }

    fn fill(&mut self, rect: Rect, round: f32, color: Color) {
        self.kit.painted.push(Paint::Fill(rect, round, color));
    }

    fn edge(&mut self, rect: Rect, round: f32, width: f32, color: Color) {
        self.kit
            .painted
            .push(Paint::Edge(rect, round, width, color));
    }

    fn text(&mut self, at: Point, laid: &Laid, color: Option<Color>) {
        if let Some(text) = laid.shaped().downcast_ref::<Text>() {
            self.letters(&text.layout, at, color);
        }
    }

    fn edit(
        &mut self,
        node: NodeId,
        mut field: Field<'_>,
        typed: Option<&[Event]>,
        drags: &[Drag],
    ) -> bool {
        let kit = &mut *self.kit;
        let kept = kit.fields.remove(&node);
        let mut kept = kept.unwrap_or_else(|| Kept::new(&mut kit.fonts, &field));
        let copy = &mut |text| kit.copied = Some(text);
        let is_changed = kept.follow(&mut kit.fonts, &mut field, (typed, drags), copy);
        kept.tell(node, field.name, field.lines, &mut kit.nodes);

        let (inner, origin, editor) = (kept.inner(), kept.origin(), kept.editor());
        kit.painted.push(Paint::Clip(inner.cut(&self.clip)));
        let mut fill = |rect: Rect, color| {
            let rect = rect.moved(origin.x, origin.y);
            kit.painted.push(Paint::Fill(rect, 0.0, color));
        };
        if typed.is_some() {
            for rect in editor.highlight() {
                fill(rect, field.marks.0);
            }
            if let Some(caret) = editor.caret() {
                fill(caret, field.marks.1);
            }
        }
        if let Some(layout) = editor.layout() {
            self.letters(layout, origin, None);
        }
        self.kit.painted.push(Paint::Clip(self.clip));
        self.kit.fields.insert(node, kept);
        is_changed
    }

    fn point(&mut self, _shape: Shape) {}

    fn copy(&mut self, text: String) {
        self.kit.copied = Some(text);
    }

    fn wake_after(&mut self, _time: Duration) {
        self.kit.is_awake = true;
    }

    // Its window is never closed.
    fn close(&mut self) {}

    fn tell(&mut self, nodes: Vec<(NodeId, Node)>, focus: NodeId) {
        self.kit.nodes.extend(nodes);
        self.kit.focus = focus;
    }
}
