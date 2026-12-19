//! A run of text in the answer: it keeps its own selection, and its links take focus.
//!
//! Iced's rich text can be selected, but drops the selection when its text changes, as it does while
//! an answer streams, and gives Tab no way to its links. This draws the same paragraphs.
use super::control::pressed;
use super::focus::draw_ring;
use super::theme::colors;
use iced::advanced::graphics::text::{Paragraph, cosmic_text::Cursor};
use iced::advanced::renderer::{Quad, Renderer as _};
use iced::advanced::text::{self, Paragraph as _, Renderer as _, Span};
use iced::advanced::widget::operation::{Focusable, Operation};
use iced::advanced::widget::{Meta, Widget, tree};
use iced::advanced::{Layout, Shell, layout, mouse, renderer};
use iced::keyboard::key::Named;
use iced::widget::markdown::Uri;
use iced::{
    Color, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, alignment,
    touch,
};
use std::ops::Range;
use std::sync::Arc;

type Spans = Arc<[Span<'static, Uri>]>;

/// A place between two characters: the line of the source, and the byte in it.
pub type Place = (usize, usize);

/// What a [`Prose`] shows.
pub enum Source<'a> {
    /// Styled spans, some of them links.
    Spans(Spans),
    /// Plain text.
    Plain(&'a str),
}

/// A run of text.
pub struct Prose<'a, Message> {
    source: Source<'a>,
    size: Pixels,
    line_height: text::LineHeight,
    font: Font,
    wrapping: text::Wrapping,
    after: &'static str,
    on_link: fn(Uri) -> Message,
}

impl<'a, Message> Prose<'a, Message> {
    /// Shows text that wraps between words.
    pub fn new(
        source: Source<'a>,
        size: Pixels,
        line_height: text::LineHeight,
        on_link: fn(Uri) -> Message,
    ) -> Self {
        Self {
            source,
            size,
            line_height,
            font: Font::DEFAULT,
            wrapping: text::Wrapping::WordOrGlyph,
            after: "\t",
            on_link,
        }
    }

    /// Shows code, which doesn't wrap.
    pub fn code(mut self, font: Font) -> Self {
        self.font = font;
        self.wrapping = text::Wrapping::None;
        self
    }

    /// Says what stands between this and the text beside it when both are copied.
    pub fn after(mut self, after: &'static str) -> Self {
        self.after = after;
        self
    }
}

/// The state of a [`Prose`], which the transcript reaches through [`Operation::custom`].
#[derive(Default)]
pub struct Leaf {
    /// What is selected, from its start to its end.
    pub selected: Option<(Place, Place)>,
    /// What stands between this and the text beside it when both are copied.
    pub after: &'static str,
    paragraph: Paragraph,
    spans: Option<Spans>,
    plain: String,
    bounds: Size,
    links: Vec<Range<usize>>,
    focused: Option<usize>,
    held: Option<usize>,
}

impl Leaf {
    /// The place nearest to a point, measured from the text's corner.
    pub fn place_at(&self, point: Point) -> Place {
        let scale = self.scale();
        let height = self.paragraph.min_bounds().height;
        let y = point.y.clamp(0.0, (height - 1.0).max(0.0));
        self.paragraph
            .buffer()
            .hit(point.x * scale, y * scale)
            .map_or(self.end(), |cursor| (cursor.line, cursor.index))
    }

    /// The place after the last character.
    pub fn end(&self) -> Place {
        let lines = &self.paragraph.buffer().lines;
        let last = lines.len().saturating_sub(1);
        (last, lines.get(last).map_or(0, |line| line.text().len()))
    }

    /// The word around a place.
    pub fn word_at(&self, (line, index): Place) -> (Place, Place) {
        let text = self.line(line);
        let index = text.floor_char_boundary(index);
        let in_word = |c: &char| c.is_alphanumeric() || *c == '_';
        let length = |chars: &mut dyn Iterator<Item = char>| -> usize {
            chars.take_while(in_word).map(char::len_utf8).sum()
        };
        let start = index - length(&mut text[..index].chars().rev());
        let end = index + length(&mut text[index..].chars());
        ((line, start), (line, end))
    }

    /// The selected text, which is what is highlighted. `None` if nothing is.
    pub fn copy(&self) -> Option<String> {
        let (start, end) = self.selected.filter(|(start, end)| start < end)?;
        let last = self.paragraph.buffer().lines.len().saturating_sub(1);
        let lines: Vec<&str> = (start.0..=end.0.min(last))
            .map(|line| {
                let text = self.line(line);
                let from = if line == start.0 { start.1 } else { 0 };
                let to = if line == end.0 { end.1 } else { text.len() };
                &text[text.floor_char_boundary(from)..text.floor_char_boundary(to.max(from))]
            })
            .collect();
        let copied = lines.join("\n");
        (!copied.is_empty()).then_some(copied)
    }

    /// Where the selection is highlighted, measured from the text's corner.
    pub fn highlights(&self) -> Vec<Rectangle> {
        let Some((start, end)) = self.selected.filter(|(start, end)| start < end) else {
            return Vec::new();
        };
        let scale = 1.0 / self.scale();
        let (from, to) = (Cursor::new(start.0, start.1), Cursor::new(end.0, end.1));
        self.paragraph
            .buffer()
            .layout_runs()
            .filter(|run| (start.0..=end.0).contains(&run.line_i))
            .flat_map(|run| {
                run.highlight(from, to)
                    .map(|(x, width)| {
                        let corner = Point::new(x, run.line_top);
                        Rectangle::new(corner, Size::new(width, run.line_height)) * scale
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The lines up to a place.
    fn head(&self, (line, index): Place) -> Vec<String> {
        let cut = |i| {
            let text = self.line(i);
            let to = if i == line { index } else { text.len() };
            text[..text.floor_char_boundary(to)].to_owned()
        };
        (0..=line).map(cut).collect()
    }

    /// Ends the selection where new text stops matching what stood there before, as it can when
    /// Markdown closes: nothing is highlighted that the reader didn't select.
    fn keep_selection(&mut self, before: &[String]) {
        let mut same = (0, 0);
        for (i, old) in before.iter().enumerate() {
            let new = self.line(i);
            let shared = old.chars().zip(new.chars()).take_while(|(a, b)| a == b);
            same = (i, shared.map(|(c, _)| c.len_utf8()).sum());
            if same.1 < old.len() {
                break;
            }
        }
        self.selected = self
            .selected
            .map(|(start, end)| (start, end.min(same)))
            .filter(|(start, end)| start < end);
    }

    fn line(&self, line: usize) -> &str {
        let line = self.paragraph.buffer().lines.get(line);
        line.map_or("", |line| line.text())
    }

    fn scale(&self) -> f32 {
        self.paragraph.hint_factor().unwrap_or(1.0)
    }

    /// Where a link is drawn, one rectangle for each line it is on.
    fn link_bounds(&self, link: &Range<usize>, offset: Vector) -> Vec<Rectangle> {
        let mut lines: Vec<Rectangle> = Vec::new();
        for bounds in link.clone().flat_map(|i| self.paragraph.span_bounds(i)) {
            let bounds = bounds + offset;
            match lines.last_mut() {
                Some(line) if (line.y - bounds.y).abs() < bounds.height / 2.0 => {
                    *line = line.union(&bounds);
                }
                _ => lines.push(bounds),
            }
        }
        lines
    }

    fn link_at(&self, point: Option<Point>, offset: Vector) -> Option<usize> {
        let point = point?;
        self.links.iter().position(|link| {
            let bounds = self.link_bounds(link, offset);
            bounds.iter().any(|b| b.expand(2.0).contains(point))
        })
    }

    fn uri(&self, link: usize) -> Option<Uri> {
        let spans = self.spans.as_ref()?;
        spans.get(self.links.get(link)?.start)?.link.clone()
    }
}

/// The runs of neighboring spans that make up one link.
fn links(spans: &[Span<'static, Uri>]) -> Vec<Range<usize>> {
    let mut links: Vec<Range<usize>> = Vec::new();
    for (i, span) in spans.iter().enumerate() {
        match links.last_mut() {
            _ if span.link.is_none() => {}
            Some(last) if last.end == i && spans[last.start].link == span.link => last.end = i + 1,
            _ => links.push(i..i + 1),
        }
    }
    links
}

struct Link<'s> {
    focused: &'s mut Option<usize>,
    place: usize,
}

impl Focusable for Link<'_> {
    fn is_focused(&self) -> bool {
        *self.focused == Some(self.place)
    }

    fn focus(&mut self) {
        *self.focused = Some(self.place);
    }

    fn unfocus(&mut self) {
        if self.is_focused() {
            *self.focused = None;
        }
    }
}

impl<Message> Meta for Prose<'_, Message> {}

impl<Message> Widget<Message, Theme, Renderer> for Prose<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Leaf>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Leaf::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fit, Length::Fit)
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        let leaf = tree.state.downcast_mut::<Leaf>();
        let bounds = limits.bounds();
        leaf.after = self.after;

        let same = leaf.paragraph.size() == self.size
            && leaf.paragraph.hint_factor()
                == renderer
                    .hint_factor()
                    .filter(|_| leaf.paragraph.hint_factor().is_some())
            && match &self.source {
                Source::Spans(spans) => leaf
                    .spans
                    .as_ref()
                    .is_some_and(|last| Arc::ptr_eq(last, spans)),
                Source::Plain(plain) => leaf.spans.is_none() && leaf.plain == *plain,
            };
        if !same {
            let before = leaf.selected.map(|(_, end)| leaf.head(end));
            let text = text::Text {
                content: (),
                bounds,
                size: self.size,
                line_height: self.line_height,
                font: self.font,
                align_x: text::Alignment::Default,
                align_y: alignment::Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: self.wrapping,
                ellipsis: text::Ellipsis::None,
                hint_factor: renderer.hint_factor(),
            };
            match &self.source {
                Source::Spans(spans) => {
                    leaf.paragraph = Paragraph::with_spans(text.with_content(spans.as_ref()));
                    leaf.links = links(spans);
                    leaf.spans = Some(spans.clone());
                }
                Source::Plain(plain) => {
                    leaf.paragraph = Paragraph::with_text(text.with_content(*plain));
                    leaf.links.clear();
                    leaf.spans = None;
                    (*plain).clone_into(&mut leaf.plain);
                }
            }
            leaf.focused = leaf.focused.filter(|link| *link < leaf.links.len());
            if let Some(before) = before {
                leaf.keep_selection(&before);
            }
        } else if leaf.bounds != bounds {
            leaf.paragraph.resize(bounds);
        }
        leaf.bounds = bounds;
        tree.size = limits.resolve(Length::Fit, Length::Fit, leaf.paragraph.min_bounds());
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout,
        _viewport: &Rectangle,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let leaf = tree.state.downcast_mut::<Leaf>();
        operation.custom(None, layout.bounds(), leaf);
        for place in 0..leaf.links.len() {
            let offset = layout.position() - Point::ORIGIN;
            let bounds = leaf
                .link_bounds(&leaf.links[place], offset)
                .into_iter()
                .reduce(|all, next| all.union(&next))
                .unwrap_or(layout.bounds());
            let focused = &mut leaf.focused;
            operation.focusable(None, bounds, &mut Link { focused, place });
        }
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let leaf = tree.state.downcast_mut::<Leaf>();
        if leaf.links.is_empty() {
            return;
        }
        let offset = layout.position() - Point::ORIGIN;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                leaf.held = leaf.link_at(cursor.position(), offset);
                if leaf.focused != leaf.held {
                    leaf.focused = leaf.held;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                let link = leaf.held.take();
                if link.is_some()
                    && link == leaf.link_at(cursor.position(), offset)
                    && leaf.copy().is_none()
                    && let Some(uri) = link.and_then(|link| leaf.uri(link))
                {
                    shell.publish((self.on_link)(uri));
                }
            }
            _ => {}
        }
        if let Some(uri) = leaf.focused.and_then(|link| leaf.uri(link))
            && let Some(repeat) = pressed(event, &[Named::Enter])
            && !shell.is_event_captured()
        {
            if !repeat {
                shell.publish((self.on_link)(uri));
            }
            shell.capture_event();
        }
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if !layout.bounds().intersects(viewport) {
            return;
        }
        let leaf = tree.state.downcast_ref::<Leaf>();
        let offset = layout.position() - Point::ORIGIN;
        let c = colors(theme);
        let mut fill = |bounds: Rectangle, color: Color| {
            let quad = Quad {
                bounds,
                ..Quad::default()
            };
            renderer.fill_quad(quad, color);
        };

        for (i, span) in leaf.spans.iter().flat_map(|spans| spans.iter().enumerate()) {
            if span.highlight.is_some() {
                for bounds in leaf.paragraph.span_bounds(i) {
                    fill(bounds.expand(2.0) + offset, c.code);
                }
            }
        }
        for bounds in leaf.highlights() {
            fill(bounds + offset, c.selection);
        }
        for link in &leaf.links {
            for bounds in leaf.link_bounds(link, offset) {
                let line = Point::new(bounds.x, bounds.y + bounds.height);
                fill(Rectangle::new(line, Size::new(bounds.width, 1.0)), c.link);
            }
        }
        renderer.fill_paragraph(&leaf.paragraph, layout.position(), c.text, *viewport);
        if let Some(link) = leaf.focused.and_then(|link| leaf.links.get(link)) {
            for bounds in leaf.link_bounds(link, offset) {
                draw_ring(renderer, theme, bounds, 3.0);
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let leaf = tree.state.downcast_ref::<Leaf>();
        let offset = layout.position() - Point::ORIGIN;
        if !cursor.is_over(layout.bounds()) {
            mouse::Interaction::None
        } else if leaf.link_at(cursor.position(), offset).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Text
        }
    }
}
