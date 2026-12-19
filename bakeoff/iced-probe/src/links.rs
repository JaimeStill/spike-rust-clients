//! Markdown whose links take keyboard focus.
//!
//! Iced's rich text keeps where its spans are to itself, so [`Links`] lays the paragraph out a
//! second time to learn where to draw focus. Paragraphs without links skip that.
use crate::control::pressed;
use crate::focus::draw_ring;
use iced::advanced::text::{self, Paragraph as _, Renderer as _, Span};
use iced::advanced::widget::operation::{Focusable, Operation};
use iced::advanced::widget::{Meta, Widget, tree};
use iced::advanced::{Layout, Renderer as _, Shell, layout, mouse, renderer};
use iced::keyboard::key::Named;
use iced::widget::markdown::{self, Catalog as _, Settings, Uri};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, alignment, touch};
use std::ops::Range;
use std::sync::Arc;

type Spans = Arc<[Span<'static, Uri>]>;
type Paragraph = <Renderer as text::Renderer>::Paragraph;

/// Draws Markdown as Iced does, except that Tab reaches the links in its paragraphs.
pub struct Viewer(pub Theme);

impl<'a> markdown::Viewer<'a, Uri> for Viewer {
    fn theme(&self) -> &Theme {
        &self.0
    }

    fn highlighter(&self) -> &dyn text::Highlighter<iced::Code, Theme> {
        self.0.highlighter()
    }

    fn on_link_click(url: Uri) -> Uri {
        url
    }

    fn paragraph(
        &self,
        settings: Settings,
        text: &markdown::Text,
    ) -> impl Widget<Uri, Theme, Renderer> + 'a {
        let content = markdown::paragraph(self, settings, text, Self::on_link_click);
        Links::new(
            content._boxed(),
            text.spans(settings, &self.0, self.highlighter()),
            settings,
        )
    }
}

struct Links<'a> {
    content: Element<'a, Uri>,
    spans: Spans,
    links: Vec<Range<usize>>,
    settings: Settings,
}

impl<'a> Links<'a> {
    fn new(content: Element<'a, Uri>, spans: Spans, settings: Settings) -> Self {
        let mut links: Vec<Range<usize>> = Vec::new();
        for (i, span) in spans.iter().enumerate() {
            match links.last_mut() {
                _ if span.link.is_none() => {}
                Some(last) if last.end == i && spans[last.start].link == span.link => {
                    last.end = i + 1;
                }
                _ => links.push(i..i + 1),
            }
        }
        Self {
            content,
            spans,
            links,
            settings,
        }
    }
}

#[derive(Default)]
struct State {
    focused: Option<usize>,
    measured: Option<(Spans, Size, Paragraph)>,
}

impl State {
    fn bounds(&self, link: &Range<usize>, layout: Layout) -> Vec<Rectangle> {
        let Some((_, _, paragraph)) = &self.measured else {
            return Vec::new();
        };
        let offset = layout.position() - iced::Point::ORIGIN;
        let mut lines: Vec<Rectangle> = Vec::new();
        for bounds in link.clone().flat_map(|span| paragraph.span_bounds(span)) {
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

impl Meta for Links<'_> {}

impl Widget<Uri, Theme, Renderer> for Links<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        let state = tree.state.downcast_mut::<State>();
        state.focused = state.focused.filter(|place| *place < self.links.len());
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.size()
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.content.layout(&mut tree.children[0], renderer, limits);
        tree.size = tree.children[0].size;

        let state = tree.state.downcast_mut::<State>();
        let bounds = limits.bounds();
        if self.links.is_empty() {
            state.measured = None;
        } else if !matches!(&state.measured, Some((spans, size, _))
            if Arc::ptr_eq(spans, &self.spans) && *size == bounds)
        {
            let paragraph = Paragraph::with_spans(text::Text {
                content: self.spans.as_ref(),
                bounds,
                size: self.settings.text_size,
                line_height: self.settings.line_height,
                font: renderer.font(),
                align_x: text::Alignment::Default,
                align_y: alignment::Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::default(),
                ellipsis: text::Ellipsis::default(),
                hint_factor: renderer.hint_factor(),
            });
            state.measured = Some((self.spans.clone(), bounds, paragraph));
        }
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        for (place, link) in self.links.iter().enumerate() {
            let bounds = state
                .bounds(link, layout)
                .into_iter()
                .reduce(|all, next| all.union(&next))
                .unwrap_or(layout.bounds());
            let focused = &mut state.focused;
            operation.focusable(None, bounds, &mut Link { focused, place });
        }
        self.content
            .operate(&mut tree.children[0], layout, viewport, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Uri>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if let Event::Mouse(mouse::Event::ButtonPressed(_))
        | Event::Touch(touch::Event::FingerPressed { .. }) = event
        {
            let hit = cursor.position().and_then(|point| {
                self.links.iter().position(|link| {
                    let bounds = state.bounds(link, layout);
                    bounds.iter().any(|bounds| bounds.contains(point))
                })
            });
            if state.focused != hit {
                state.focused = hit;
                shell.request_redraw();
            }
        }
        if let Some(place) = state.focused
            && let Some(uri) = &self.spans[self.links[place].start].link
            && let Some(repeat) = pressed(event, &[Named::Enter])
            && !shell.is_event_captured()
        {
            if !repeat {
                shell.publish(uri.clone());
            }
            shell.capture_event();
            return;
        }
        self.content.update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let state = tree.state.downcast_ref::<State>();
        if let Some(place) = state.focused {
            for bounds in state.bounds(&self.links[place], layout) {
                draw_ring(renderer, theme, bounds, 2.0);
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
}
