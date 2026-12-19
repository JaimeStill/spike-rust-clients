//! Keyboard focus and activation around any clickable widget.
use super::focus::{Flag, draw_ring, pass_through};
use super::theme::{self, Kind};
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{Id, Meta, Widget, tree};
use iced::advanced::{Layout, Shell, mouse, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::{Element, Event, Rectangle, Renderer, Theme, touch};

/// A widget that takes focus, and sends a message on Enter and Space.
pub struct Control<'a, Message> {
    id: Id,
    content: Element<'a, Message>,
    on_activate: Option<Message>,
}

impl<'a, Message: Clone + 'a> Control<'a, Message> {
    /// Wraps a widget. Without a message it is disabled, and Tab passes it by.
    pub fn new(
        id: impl Into<Id>,
        content: impl Widget<Message, Theme, Renderer> + 'a,
        on_activate: Option<Message>,
    ) -> Self {
        Self {
            id: id.into(),
            content: content._boxed(),
            on_activate,
        }
    }
}

/// Iced's own button, with focus.
pub fn button<'a, Message: Clone + 'a>(
    id: impl Into<Id>,
    label: &'a str,
    kind: Kind,
    on_press: Message,
) -> Control<'a, Message> {
    let content = iced::widget::button(iced::widget::text(label).size(14))
        .padding([6, 12])
        .style(theme::button(kind))
        .on_press(on_press.clone());
    Control::new(id, content, Some(on_press))
}

struct State {
    id: Id,
    focused: Flag,
}

impl<Message> Meta for Control<'_, Message> {}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Control<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            id: self.id.clone(),
            focused: Flag(false),
        })
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        // Iced matches state to widgets by position, so another control may have taken this place.
        let state = tree.state.downcast_mut::<State>();
        if state.id != self.id || self.on_activate.is_none() {
            state.id = self.id.clone();
            state.focused.0 = false;
        }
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
        if self.on_activate.is_some() {
            let state = tree.state.downcast_mut::<State>();
            operation.focusable(Some(&self.id), layout.bounds(), &mut state.focused);
        }
        for (layout, tree) in layout.iter_mut(&mut tree.children) {
            self.content
                .operate(tree, layout, viewport, renderer, operation);
        }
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
        if let Event::Mouse(mouse::Event::ButtonPressed(_))
        | Event::Touch(touch::Event::FingerPressed { .. }) = event
        {
            let focused = self.on_activate.is_some() && cursor.is_over(layout.bounds());
            if state.focused.0 != focused {
                state.focused.0 = focused;
                shell.request_redraw();
            }
        }
        if state.focused.0
            && let Some(message) = &self.on_activate
            && let Some(repeat) = pressed(event, &[Named::Enter, Named::Space])
            && !shell.is_event_captured()
        {
            if !repeat {
                shell.publish(message.clone());
            }
            shell.capture_event();
            return;
        }
        for (layout, tree) in layout.iter_mut(&mut tree.children) {
            self.content
                .update(tree, event, layout, cursor, renderer, shell, viewport);
        }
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
        for (layout, tree) in layout.iter(&tree.children) {
            self.content
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
        if tree.state.downcast_ref::<State>().focused.0 {
            draw_ring(renderer, theme, layout.bounds(), 3.0);
        }
    }
}

/// Whether the event presses one of these keys, without Ctrl, Alt, or Super, and if so whether it
/// repeats a key held down.
pub fn pressed(event: &Event, keys: &[Named]) -> Option<bool> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modifiers,
            repeat,
            ..
        }) if keys.contains(key)
            && !modifiers.control()
            && !modifiers.alt()
            && !modifiers.logo() =>
        {
            Some(*repeat)
        }
        _ => None,
    }
}
