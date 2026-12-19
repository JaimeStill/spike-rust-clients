//! What Iced's text fields lack: a caret that can hold still, and knowing that text is composing.
use super::focus::pass_through;
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{Meta, Widget, tree};
use iced::advanced::{Layout, Shell, input_method, mouse, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::{Element, Event, Rectangle, Renderer, Theme, window};
use std::time::{Duration, Instant};

/// Wraps a text field.
pub struct Field<'a, Message> {
    content: Element<'a, Message>,
    still: bool,
}

impl<'a, Message: 'a> Field<'a, Message> {
    /// Wraps a text field. `still` keeps its caret from blinking, so that captures can settle.
    pub fn new(content: impl Widget<Message, Theme, Renderer> + 'a, still: bool) -> Self {
        Self {
            content: content._boxed(),
            still,
        }
    }
}

/// An input method that accepts its text on Enter may pass that same press on, just after.
const SAME_PRESS: Duration = Duration::from_millis(40);

struct State {
    composing: bool,
    accepted: Option<Instant>,
    start: Instant,
}

impl<Message> Meta for Field<'_, Message> {}

impl<Message> Widget<Message, Theme, Renderer> for Field<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            composing: false,
            accepted: None,
            start: Instant::now(),
        })
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    pass_through!(content);

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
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
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::InputMethod(input_method::Event::Preedit(text, _)) => {
                if state.composing && text.is_empty() {
                    state.accepted = Some(Instant::now());
                }
                state.composing = !text.is_empty();
            }
            Event::InputMethod(input_method::Event::Commit(_)) => {
                state.composing = false;
                state.accepted = Some(Instant::now());
            }
            Event::InputMethod(_) => state.composing = false,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter),
                ..
            }) if state.composing || state.accepted.is_some_and(|at| at.elapsed() < SAME_PRESS) => {
                shell.capture_event();
                return;
            }
            _ => {}
        }
        let child = &mut tree.children[0];
        if let Event::Window(window::Event::RedrawRequested(_)) = event
            && self.still
        {
            // The caret blinks by the time it is told. Time that stands still keeps it shown, and the
            // redraw it asks for is dropped.
            let wanted = shell.redraw_request();
            let event = Event::Window(window::Event::RedrawRequested(state.start));
            self.content
                .update(child, &event, layout, cursor, renderer, shell, viewport);
            Shell::replace_redraw_request(shell, wanted);
            return;
        }
        self.content
            .update(child, event, layout, cursor, renderer, shell, viewport);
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
    }
}
