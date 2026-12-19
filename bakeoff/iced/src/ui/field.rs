//! What Iced's text fields lack: a caret that can hold still, and care for text that is composing.
use super::focus::pass_through;
use iced::advanced::shell::Bus;
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{Meta, Widget, tree};
use iced::advanced::{Layout, Shell, input_method, mouse, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::{Element, Event, Rectangle, Renderer, Theme, touch, window};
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

/// Hangul's input method accepts its text on any key, and passes that same press on just after.
const SAME_PRESS: Duration = Duration::from_millis(40);

struct State {
    /// The text being composed, or empty.
    composing: String,
    /// What was composed last, which is gone by the time it is accepted.
    composed: String,
    /// When text was accepted just as it was composed, until the next key.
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
            composing: String::new(),
            composed: String::new(),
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
                state.composing.clone_from(text);
                if !text.is_empty() {
                    state.composed.clone_from(text);
                }
            }
            Event::InputMethod(input_method::Event::Commit(text)) => {
                state.composing.clear();
                let same = std::mem::take(&mut state.composed) == *text;
                state.accepted = same.then(Instant::now);
            }
            Event::InputMethod(_) => state.composing.clear(),
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                let accepted = state.accepted.take();
                let same_press = accepted.is_some_and(|at| at.elapsed() < SAME_PRESS);
                if *key == Key::Named(Named::Enter) && (same_press || !state.composing.is_empty()) {
                    shell.capture_event();
                    return;
                }
            }
            Event::Keyboard(keyboard::Event::KeyReleased { .. }) => state.accepted = None,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. })
                if !state.composing.is_empty() && !cursor.is_over(layout.bounds()) =>
            {
                // This press takes focus away, and Iced drops what an input method sends after that.
                // So the field accepts the text first, as it stands.
                let text = std::mem::take(&mut state.composing);
                let mut messages = Bus::new();
                // With a shell of its own, so that the press doesn't count as taken.
                let mut own = shell.local(&mut messages);
                for event in [
                    input_method::Event::Preedit(String::new(), None),
                    input_method::Event::Commit(text),
                ] {
                    self.content.update(
                        &mut tree.children[0],
                        &Event::InputMethod(event),
                        layout,
                        cursor,
                        renderer,
                        &mut own,
                        viewport,
                    );
                }
                for (message, receipt) in messages.drain() {
                    shell.forward(message, receipt);
                }
                shell.request_redraw();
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
