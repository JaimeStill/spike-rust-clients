//! Rows of one height, as one stop in the Tab order. Only those in view are made and drawn.
//!
//! Iced has no such list, and no tree. Its [`scrollable`] does the scrolling.
use super::focus::{Flag, Region, draw_ring, pass_through};
use super::theme::{self, colors};
use crate::model::list::Move;
use crate::model::tree::Key;
use iced::advanced::renderer::{Quad, Renderer as _};
use iced::advanced::text::{self, Renderer as _, Text};
use iced::advanced::widget::operation::{
    Animation, Operation, Scrollable, scrollable::AbsoluteOffset,
};
use iced::advanced::widget::{Id, Meta, Widget, tree};
use iced::advanced::{Layout, Shell, layout, mouse, renderer};
use iced::keyboard::{self, key::Named};
use iced::widget::scrollable;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};
use iced::{alignment, touch, window};

/// The height of a row.
pub const HEIGHT: f32 = 30.0;
const PADDING: f32 = 10.0;
const MARK: f32 = 18.0;
const TEXT: f32 = 14.0;
/// The room a name keeps before a column gives way to it.
const NAME: f32 = 138.0;

/// What a row shows.
pub struct Row {
    /// How far its text starts from the left.
    pub indent: f32,
    /// Whether it is open, if it can be.
    pub open: Option<bool>,
    /// Its name, cut with an ellipsis where it must be.
    pub name: String,
    /// More columns after the name, each with its width. In a narrow list the first give way.
    pub columns: Vec<(String, f32)>,
    /// Whether the name stands for something that isn't there yet.
    pub quiet: bool,
}

/// Where a row was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Click {
    /// The row.
    pub row: usize,
    /// Whether it was on the mark that opens it.
    pub on_mark: bool,
}

type OnKey<'a, Message> = Box<dyn Fn(Key, usize) -> Message + 'a>;

/// A list or a tree.
pub struct Rows<'a, Message> {
    id: Id,
    selected: Option<usize>,
    on_key: OnKey<'a, Message>,
    drive: Option<(f32, Message)>,
    content: Element<'a, Message>,
}

impl<'a, Message: Clone + 'a> Rows<'a, Message> {
    /// Shows `count` rows, each made by `row` when it comes into view. A key comes with how many
    /// rows make a page.
    pub fn new(
        id: impl Into<Id>,
        count: usize,
        selected: Option<usize>,
        row: impl Fn(usize) -> Row + 'a,
        on_click: impl Fn(Click) -> Message + 'a,
        on_key: impl Fn(Key, usize) -> Message + 'a,
    ) -> Self {
        let body = Body {
            count,
            selected,
            row: Box::new(row),
            on_click: Box::new(on_click),
        };
        Self {
            id: id.into(),
            selected,
            on_key: Box::new(on_key),
            drive: None,
            content: scrollable(body)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::scroll)
                ._boxed(),
        }
    }

    /// Scrolls this far in each frame, and sends the message at the end. For measuring.
    pub fn drive(mut self, step: Option<f32>, done: Message) -> Self {
        self.drive = step.map(|step| (step, done));
        self
    }
}

#[derive(Default)]
struct State {
    focused: Flag,
    shown: Option<(Option<usize>, f32)>,
}

/// Scrolls the first scrollable so that a row shows, or by a step, and says whether it moved.
struct Scroll {
    to: To,
    moved: bool,
}

enum To {
    Row(usize),
    Step(f32),
}

impl Operation for Scroll {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Size,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        let y = match self.to {
            To::Step(step) => step.min(content.height - bounds.height - translation.y),
            To::Row(row) => {
                let top = row as f32 * HEIGHT - translation.y;
                let past = top + HEIGHT - bounds.height;
                if top < 0.0 { top } else { past.max(0.0) }
            }
        };
        self.moved = y != 0.0;
        if self.moved {
            let by = AbsoluteOffset { x: 0.0, y };
            state.scroll_by(by, Animation::Instant, bounds, content);
        }
    }
}

impl<Message> Meta for Rows<'_, Message> {}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Rows<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    pass_through!(content);

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout,
        _viewport: &Rectangle,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        operation.focusable(Some(&self.id), layout.bounds(), &mut state.focused);
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let mut content = Region {
            widget: &mut self.content,
            tree: &mut tree.children[0],
            layout,
            viewport: *viewport,
            renderer,
        };

        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let shown = Some((self.selected, layout.bounds().height));
            if state.shown != shown {
                state.shown = shown;
                if let Some(row) = self.selected {
                    let to = To::Row(row);
                    content.run(&mut Scroll { to, moved: false });
                }
            }
            if let Some((step, done)) = &self.drive {
                let to = To::Step(*step);
                let mut scroll = Scroll { to, moved: false };
                content.run(&mut scroll);
                if scroll.moved {
                    shell.request_redraw();
                } else {
                    shell.publish(done.clone());
                }
            }
        }
        if let Event::Mouse(mouse::Event::ButtonPressed(_))
        | Event::Touch(touch::Event::FingerPressed { .. }) = event
        {
            let focused = cursor.is_over(layout.bounds());
            if state.focused.0 != focused {
                state.focused.0 = focused;
                shell.request_redraw();
            }
        }
        if state.focused.0
            && !shell.is_event_captured()
            && let Some((key, repeat)) = key(event)
        {
            if key != Key::Enter || !repeat {
                let page = (layout.bounds().height / HEIGHT) as usize;
                shell.publish((self.on_key)(key, page.saturating_sub(1).max(1)));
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
        if tree.state.downcast_ref::<State>().focused.0 {
            renderer.with_layer(*viewport, |renderer| {
                draw_ring(renderer, theme, layout.bounds(), -1.0);
            });
        }
    }
}

fn key(event: &Event) -> Option<(Key, bool)> {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(key),
        modifiers,
        repeat,
        ..
    }) = event
    else {
        return None;
    };
    if !modifiers.is_empty() {
        return None;
    }
    let key = match key {
        Named::ArrowUp => Key::Move(Move::Up),
        Named::ArrowDown => Key::Move(Move::Down),
        Named::Home => Key::Move(Move::Home),
        Named::End => Key::Move(Move::End),
        Named::PageUp => Key::Move(Move::PageUp),
        Named::PageDown => Key::Move(Move::PageDown),
        Named::ArrowLeft => Key::Left,
        Named::ArrowRight => Key::Right,
        Named::Enter => Key::Enter,
        _ => return None,
    };
    Some((key, *repeat))
}

struct Body<'a, Message> {
    count: usize,
    selected: Option<usize>,
    row: Box<dyn Fn(usize) -> Row + 'a>,
    on_click: Box<dyn Fn(Click) -> Message + 'a>,
}

impl<Message> Meta for Body<'_, Message> {}

impl<Message> Widget<Message, Theme, Renderer> for Body<'_, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.count as f32 * HEIGHT))
    }

    fn layout(&mut self, tree: &mut tree::Tree, _renderer: &Renderer, limits: &layout::Limits) {
        tree.size = layout::atomic(limits, Length::Fill, self.count as f32 * HEIGHT);
    }

    fn update(
        &mut self,
        _tree: &mut tree::Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        | Event::Touch(touch::Event::FingerPressed { .. }) = event
            && let Some(at) = cursor.position_in(layout.bounds())
            && !shell.is_event_captured()
        {
            let row = (at.y / HEIGHT) as usize;
            if row < self.count {
                let start = PADDING + (self.row)(row).indent;
                let on_mark = (start..start + MARK).contains(&at.x);
                shell.publish((self.on_click)(Click { row, on_mark }));
            }
            shell.capture_event();
        }
    }

    fn draw(
        &self,
        _tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(view) = bounds.intersection(viewport) else {
            return;
        };
        let c = colors(theme);
        let first = ((view.y - bounds.y) / HEIGHT) as usize;
        let last = ((view.y + view.height - bounds.y) / HEIGHT).ceil() as usize;

        for i in first..last.min(self.count) {
            let row = (self.row)(i);
            let top = bounds.y + i as f32 * HEIGHT;
            if self.selected == Some(i) {
                for (width, color) in [(bounds.width, c.row), (4.0, c.accent)] {
                    let quad = Quad {
                        bounds: Rectangle::new(Point::new(bounds.x, top), Size::new(width, HEIGHT)),
                        ..Quad::default()
                    };
                    renderer.fill_quad(quad, color);
                }
            }

            let mut write = |content: String, x: f32, width: f32, right: bool, color: Color| {
                let cell = Rectangle::new(Point::new(x, top), Size::new(width, HEIGHT));
                let at = Point::new(if right { x + width } else { x }, cell.center_y());
                let text = Text {
                    content,
                    bounds: cell.size(),
                    size: TEXT.into(),
                    line_height: text::LineHeight::default(),
                    font: renderer.font(),
                    align_x: if right {
                        text::Alignment::Right
                    } else {
                        text::Alignment::Left
                    },
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                    ellipsis: text::Ellipsis::End,
                    hint_factor: renderer.hint_factor(),
                };
                renderer.fill_text(text, at, color, view);
            };

            let mut left = bounds.x + PADDING + row.indent;
            if let Some(open) = row.open {
                let mark = if open { "\u{2212}" } else { "+" };
                write(mark.into(), left, MARK, false, c.muted);
            }
            left += MARK;
            let mut right = bounds.x + bounds.width - PADDING - 6.0;
            for (content, width) in row.columns.into_iter().rev() {
                if right - width - left < NAME {
                    break;
                }
                right -= width;
                write(content, right, width, true, c.muted);
            }
            let color = if row.quiet { c.muted } else { c.text };
            write(row.name, left, (right - left).max(0.0), false, color);
        }
    }
}
