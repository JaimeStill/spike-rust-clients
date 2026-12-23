//! One frame: lays out, and records what is painted.

use crate::field::Kept;
use crate::text::{Fonts, Text, is_italic};
use accesskit::{Node, NodeId};
use native_toolkit::adapter::{Update, accesskit_id};
use native_toolkit::contract::{Ink, Letters, Out};
use native_toolkit::controls::aria;
use native_toolkit::{
    Backend, Color, Doing, Edited, Field, Job, Laid, Paint, Path, Picture, Point, Rect, Shape,
    WebAddress,
};
use parley::{Layout, PositionedLayoutItem};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// What outlives the frames.
pub struct Kit {
    pub fonts: Fonts,
    pub fields: HashMap<NodeId, Kept>,
    /// What the last frame painted, as a painter would be told it.
    pub painted: Vec<Out>,
    /// What an accessibility tool is told next, and where the focus is.
    pub nodes: Vec<(NodeId, Node)>,
    pub focus: NodeId,
    pub copied: Option<String>,
    /// The titles of the dialogs that were opened to pick files, with `None` for each that was closed, and whether one is
    /// open.
    pub picks: Vec<Option<String>>,
    pub is_picking: bool,
    /// Whether an ask was taken back, which the next frame hears.
    pub is_taken_back: bool,
    /// The page last opened in the browser, which a window without a screen has none of.
    pub visited: Option<String>,
    /// When the next frame is wanted, the pointer's shape, and whether the window is to close.
    pub wake: Option<Duration>,
    pub shape: Option<Shape>,
    pub is_closed: bool,
    /// Whether its fields take the keys of a Mac.
    pub is_mac: bool,
}

impl Kit {
    /// Forgets what holds for one frame.
    pub fn start_frame(&mut self) {
        self.fonts.start_frame();
        self.painted.clear();
        (self.wake, self.shape) = (None, None);
    }
}

pub struct Frame<'a> {
    pub kit: &'a mut Kit,
    pub clip: Rect,
}

impl Frame<'_> {
    /// Paints what stands in `place`, where some of that shows.
    fn paint(&mut self, place: Rect, what: Ink) {
        if self.shows(&place) {
            let clip = self.clip;
            self.kit.painted.push(Out { clip, what });
        }
    }

    /// Whether anything in a place shows.
    fn shows(&self, place: &Rect) -> bool {
        let clip = &self.clip;
        place.left < clip.right
            && place.right > clip.left
            && place.top < clip.bottom
            && place.bottom > clip.top
    }

    fn letters(&mut self, layout: &Layout<Color>, at: Point, color: Option<Color>) {
        for line in layout.lines() {
            let (own, size) = (line.metrics(), line.runs().map(|run| run.font_size()));
            // Ink may reach out of its line, and no farther than its letters are large.
            let reach = size.fold(0.0, f32::max);
            let (top, bottom) = (at.y + own.block_min_coord, at.y + own.block_max_coord);
            let (left, right) = (self.clip.left, self.clip.right);
            let place = Rect::new(left, top - reach, right, bottom + reach);
            if !self.shows(&place) {
                continue;
            }
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let color = color.unwrap_or(run.style().brush);
                let metrics = *run.run().font_metrics();
                let (left, across) = (at.x + run.offset(), run.advance());
                let rule = |offset: f32, size: f32| {
                    let top = at.y + (run.baseline() - offset).round();
                    Rect::sized(Point::new(left, top), across, size.round().max(1.0))
                };
                if run.style().underline.is_some() {
                    let rect = rule(metrics.underline_offset, metrics.underline_size);
                    self.paint(rect, Ink::Fill(rect, color));
                }
                if run.style().strikethrough.is_some() {
                    let rect = rule(metrics.strikethrough_offset, metrics.strikethrough_size);
                    self.paint(rect, Ink::Fill(rect, color));
                }
                let letters = self.kit.fonts.letters(run.run().font());
                let glyphs = run.positioned_glyphs().map(|glyph| {
                    let letter = letters.get(&glyph.id).copied();
                    (letter, at.moved(glyph.x, glyph.y))
                });
                let all = glyphs.collect();
                let coords = run.run().normalized_coords();
                let is_moved = coords.iter().any(|it| it.to_bits() > 0);
                let (family, weight) = self.kit.fonts.name(run.run().font(), is_moved);
                let weight = if run.run().synthesis().embolden() {
                    weight.max(700)
                } else {
                    weight
                };
                let letters = Letters {
                    all,
                    size: run.run().font_size(),
                    color,
                    family,
                    weight,
                    italic: run.run().synthesis().skew().is_some() || is_italic(run.run().font()),
                };
                let place = Rect::new(left - reach, place.top, left + across + reach, place.bottom);
                self.paint(place, Ink::Letters(letters));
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
    }

    fn fill(&mut self, rect: Rect, _round: f32, color: Color) {
        self.paint(rect, Ink::Fill(rect, color));
    }

    fn edge(&mut self, rect: Rect, _round: f32, width: f32, color: Color) {
        self.paint(rect.inset(-width, -width), Ink::Edge(rect, width, color));
    }

    fn path(&mut self, path: &Path, paint: Paint) {
        let reach = paint.stroke.map_or(0.0, |it| it.width / 2.0);
        let Some(place) = path.bounds().map(|it| it.inset(-reach, -reach)) else {
            return;
        };
        if self.shows(&place) {
            for ink in crate::path::paint(path, paint, &self.clip) {
                self.paint(place, ink);
            }
        }
    }

    fn picture(&mut self, rect: Rect, _picture: &Picture) {
        self.paint(rect, Ink::Picture(rect));
    }

    fn text(&mut self, at: Point, laid: &Laid, color: Option<Color>) {
        if let Some(text) = laid.shaped().downcast_ref::<Text>() {
            self.letters(&text.layout, at, color);
        }
    }

    fn edit(&mut self, node: aria::NodeId, mut field: Field<'_>, doing: Doing<'_>) -> Edited {
        let Doing {
            typed,
            drags,
            is_whole,
            ..
        } = doing;
        let node = accesskit_id(node);
        let kit = &mut *self.kit;
        let kept = kit.fields.remove(&node).filter(|_| !doing.is_new);
        let mut kept = kept.unwrap_or_else(|| Kept::new(&mut kit.fonts, &field));
        let copy = &mut |text| kit.copied = Some(text);
        let edited = kept.follow(
            &mut kit.fonts,
            &mut field,
            (typed, drags, is_whole),
            (copy, kit.is_mac),
        );
        kept.tell(node, doing.node, &mut kit.nodes);

        let (inner, origin, editor) = (kept.inner(), kept.origin(), kept.editor());
        let around = self.clip;
        self.clip = inner.cut(&around);
        let mut fill = |rect: Rect, color| {
            let rect = rect.moved(origin.x, origin.y);
            self.paint(rect, Ink::Fill(rect, color));
        };
        if typed.is_some() {
            for rect in editor.highlight() {
                fill(rect, field.marks.0);
            }
            if let Some(caret) = editor.caret() {
                // After spaces that hang beyond a line's end it stands at that end.
                let out = (caret.right - inner.width()).max(0.0);
                fill(caret.moved(-out.min(caret.left), 0.0), field.marks.1);
            }
        }
        if let Some(layout) = editor.layout() {
            self.letters(layout, origin, None);
        }
        self.clip = around;
        self.kit.fields.insert(node, kept);
        edited
    }

    fn point(&mut self, shape: Shape) {
        self.kit.shape = Some(shape);
    }

    fn copy(&mut self, text: String) {
        self.kit.copied = Some(text);
    }

    fn pick(&mut self, title: Option<&str>) {
        if title.is_some() != self.kit.is_picking {
            self.kit.is_picking = title.is_some();
            self.kit.picks.push(title.map(str::to_owned));
            self.kit.is_taken_back = title.is_none();
            self.wake();
        }
    }

    fn visit(&mut self, page: &WebAddress) {
        self.kit.visited = Some(page.as_str().to_owned());
    }

    // Its window shows a frame whenever a test asks for one, and says when it would have itself.
    fn wake_after(&mut self, time: Duration) {
        self.kit.wake = Some(self.kit.wake.map_or(time, |wake| wake.min(time)));
    }

    fn close(&mut self) {
        self.kit.is_closed = true;
    }

    fn update(&mut self, update: Update) {
        let (nodes, focus) = update.into_accesskit();
        self.kit.nodes.extend(nodes);
        self.kit.focus = focus;
    }
}
