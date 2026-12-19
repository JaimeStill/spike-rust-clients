//! The root of a window: it moves focus on Tab, keeps it inside a dialog while one is open, and gives
//! it back when the control that had it is gone.
use super::control::pressed;
use super::focus::{Focused, Region};
use iced::advanced::renderer::{Quad, Renderer as _};
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{Meta, Widget, tree};
use iced::advanced::{Layout, Shell, layout, mouse, overlay, renderer};
use iced::keyboard::{self, key::Named};
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, window};
use std::cell::Cell;
use std::rc::Rc;

const MARGIN: f32 = 16.0;

/// A page, and the dialog over it, if one is open.
pub struct Scope<'a, Message> {
    layers: Vec<Element<'a, Message>>,
    on_close: Option<Message>,
    frames: Rc<Cell<u64>>,
}

impl<'a, Message: Clone + 'a> Scope<'a, Message> {
    /// Wraps the window's content, and counts the frames it draws.
    pub fn new(page: impl Widget<Message, Theme, Renderer> + 'a, frames: Rc<Cell<u64>>) -> Self {
        Self {
            layers: vec![page._boxed()],
            on_close: None,
            frames,
        }
    }

    /// Opens a dialog. Its first control takes focus, and Escape sends `on_close`.
    pub fn dialog(
        mut self,
        dialog: impl Widget<Message, Theme, Renderer> + 'a,
        on_close: Message,
    ) -> Self {
        self.layers.truncate(1);
        self.layers.push(dialog._boxed());
        self.on_close = Some(on_close);
        self
    }
}

#[derive(Default)]
struct State {
    open: bool,
    opener: Focused,
    last: Focused,
    rebuilt: bool,
    key_held: bool,
}

impl<'a, Message: Clone> Scope<'a, Message> {
    fn is_open(&self) -> bool {
        self.layers.len() > 1
    }

    /// The page, then the dialog.
    fn regions<'r>(
        &'r mut self,
        trees: &'r mut [tree::Tree],
        layout: Layout,
        renderer: &'r Renderer,
        viewport: &Rectangle,
    ) -> impl DoubleEndedIterator<Item = Region<'r, 'a, Message>> {
        let viewport = *viewport;
        self.layers
            .iter_mut()
            .zip(layout.iter_mut(trees))
            .map(move |(widget, (layout, tree))| Region {
                widget,
                tree,
                layout,
                viewport,
                renderer,
            })
    }
}

impl<Message> Meta for Scope<'_, Message> {}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Scope<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        tree.state.downcast_mut::<State>().rebuilt = true;
        tree.diff_children(&mut self.layers);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        let window = limits.bounds();
        tree.size = window;
        self.layers[0].layout(&mut tree.children[0], renderer, limits);
        if let Some(dialog) = self.layers.get_mut(1) {
            let tree = &mut tree.children[1];
            let room =
                layout::Limits::new(Size::ZERO, window).shrink(Size::new(MARGIN, MARGIN) * 2.0);
            dialog.layout(tree, renderer, &room);
            tree.translation = Vector::new(
                (window.width - tree.size.width) / 2.0,
                (window.height - tree.size.height) / 2.0,
            );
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
        if let Some((widget, (layout, tree))) = self
            .layers
            .iter_mut()
            .zip(layout.iter_mut(&mut tree.children))
            .next_back()
        {
            widget.operate(tree, layout, viewport, renderer, operation);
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
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            self.frames.set(self.frames.get() + 1);
        }
        let is_open = self.is_open();
        let state = tree.state.downcast_mut::<State>();

        if state.open != is_open {
            state.open = is_open;
            state.key_held = true;
            state.rebuilt = false;
            let mut regions = self.regions(&mut tree.children, layout, renderer, viewport);
            if let Some(mut page) = regions.next() {
                if is_open {
                    state.opener = page.focused();
                    page.focus_at(None);
                } else {
                    page.restore(&std::mem::take(&mut state.opener));
                    state.last = page.focused();
                }
            }
            if let Some(mut dialog) = regions.next() {
                dialog.focus_at(Some(0));
                state.last = dialog.focused();
            }
            shell.request_redraw();
        }
        if state.rebuilt {
            state.rebuilt = false;
            let mut regions = self.regions(&mut tree.children, layout, renderer, viewport);
            if state.last.place.is_some()
                && let Some(mut top) = regions.next_back()
                && top.focused().place.is_none()
            {
                top.restore(&state.last);
                state.last = top.focused();
                shell.request_redraw();
            }
        }

        // The key that opened a dialog must not type into it, or press its button, while held.
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { repeat: true, .. }) if state.key_held => {
                shell.capture_event();
                return;
            }
            Event::Keyboard(
                keyboard::Event::KeyPressed { .. } | keyboard::Event::KeyReleased { .. },
            ) => state.key_held = false,
            _ => {}
        }
        if let Some(on_close) = &self.on_close
            && let Some(repeat) = pressed(event, &[Named::Escape])
        {
            if !repeat {
                shell.publish(on_close.clone());
            }
            shell.capture_event();
            return;
        }

        let is_press = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(iced::touch::Event::FingerPressed { .. })
        );
        let mut regions = self.regions(&mut tree.children, layout, renderer, viewport);
        if is_open
            && let Some(page) = regions.next()
            && let Event::Window(_) = event
        {
            let away = mouse::Cursor::Unavailable;
            page.widget
                .update(page.tree, event, layout, away, renderer, shell, viewport);
        }
        let Some(mut top) = regions.next() else {
            return;
        };
        top.widget.update(
            top.tree, event, top.layout, cursor, renderer, shell, viewport,
        );
        if let Event::Keyboard(keyboard::Event::KeyPressed { modifiers, .. }) = event {
            if pressed(event, &[Named::Tab]).is_some() && !shell.is_event_captured() {
                top.step(modifiers.shift());
                shell.request_redraw();
                shell.capture_event();
            } else if state.last.place.is_some() && top.focused().place.is_none() {
                // Iced's text fields give focus up on Escape, which would leave it nowhere.
                top.restore(&state.last);
                shell.request_redraw();
            }
            state.last = top.focused();
        } else if is_press {
            state.last = top.focused();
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
        for (i, (widget, (layout, tree))) in self
            .layers
            .iter()
            .zip(layout.iter(&tree.children))
            .enumerate()
        {
            if i == 0 {
                let cursor = if self.is_open() {
                    mouse::Cursor::Unavailable
                } else {
                    cursor
                };
                widget.draw(tree, renderer, theme, style, layout, cursor, viewport);
                continue;
            }
            renderer.with_layer(*viewport, |renderer| {
                let shade = Quad {
                    bounds: *viewport,
                    ..Quad::default()
                };
                renderer.fill_quad(shade, Color::BLACK.scale_alpha(0.5));
                widget.draw(tree, renderer, theme, style, layout, cursor, viewport);
            });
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
        self.layers
            .iter()
            .zip(layout.iter(&tree.children))
            .next_back()
            .map(|(widget, (layout, tree))| {
                widget.mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .unwrap_or_default()
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut tree::Tree,
        layout: Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, Theme, Renderer>> {
        self.layers
            .iter_mut()
            .zip(layout.iter_mut(&mut tree.children))
            .next_back()
            .map(|(widget, (layout, tree))| {
                widget.overlay(tree, layout, renderer, viewport, translation, window)
            })
            .unwrap_or_default()
    }
}
