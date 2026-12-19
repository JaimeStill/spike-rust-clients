//! Moving focus through Iced's widget operations, and drawing it.
use super::theme::colors;
use iced::advanced::Layout;
use iced::advanced::renderer::{Quad, Renderer as _};
use iced::advanced::widget::operation::focusable::focus;
use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, Scrollable};
use iced::advanced::widget::operation::{Animation, Focusable, Operation};
use iced::advanced::widget::{Id, Widget, tree::Tree};
use iced::{Border, Color, Element, Rectangle, Renderer, Size, Theme, Vector};
use std::any::Any;

/// One subtree of the interface, for operations to run over.
pub struct Region<'r, 'a, Message> {
    /// The subtree's widget.
    pub widget: &'r mut Element<'a, Message>,
    /// Its state.
    pub tree: &'r mut Tree,
    /// Where it is.
    pub layout: Layout,
    /// The part of the window that shows.
    pub viewport: Rectangle,
    /// The window's renderer.
    pub renderer: &'r Renderer,
}

impl<Message> Region<'_, '_, Message> {
    /// Runs an operation over the subtree.
    pub fn run(&mut self, operation: &mut dyn Operation) {
        self.widget.operate(
            self.tree,
            self.layout,
            &self.viewport,
            self.renderer,
            operation,
        );
    }

    /// Where focus is, and how many controls could have it.
    pub fn focused(&mut self) -> Focused {
        let mut focused = Focused::default();
        self.run(&mut focused);
        focused
    }

    /// Focuses the control with this id, and no other.
    pub fn focus(&mut self, id: Id) {
        self.run(&mut focus(id));
    }

    /// Focuses the control at this place in the Tab order, and no other.
    pub fn focus_at(&mut self, target: Option<usize>) {
        let mut place = Place::new(target);
        self.run(&mut place);
        if let Some((scrollable, by)) = place.reveal {
            self.run(&mut ScrollNth {
                left: scrollable,
                by,
            });
        }
    }

    /// Moves focus one control on or back, around the ends.
    pub fn step(&mut self, back: bool) {
        let Focused { place, total, .. } = self.focused();
        if total > 0 {
            self.focus_at(Some(match (place, back) {
                (None, false) => 0,
                (None, true) => total - 1,
                (Some(at), false) => (at + 1) % total,
                (Some(at), true) => (at + total - 1) % total,
            }));
        }
    }

    /// Gives focus back after the control that had it is gone: to the one with its id, or else to
    /// the one that now has its place.
    pub fn restore(&mut self, last: &Focused) {
        let Some(place) = last.place else { return };
        if let Some(id) = &last.id {
            self.focus(id.clone());
            if self.focused().place.is_some() {
                return;
            }
        }
        let total = self.focused().total;
        if total > 0 {
            self.focus_at(Some(place.min(total - 1)));
        }
    }
}

/// Where focus is.
#[derive(Debug, Clone, Default)]
pub struct Focused {
    /// The focused control's id, if it has one.
    pub id: Option<Id>,
    /// Its place in the Tab order.
    pub place: Option<usize>,
    total: usize,
}

impl Operation for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.id = id.cloned();
            self.place = Some(self.total);
        }
        self.total += 1;
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(block) = state.downcast_mut::<Block>()
            && !block.focused
        {
            self.total += block.links;
            block.skip = true;
        }
    }
}

/// What a block of the conversation says of itself before an operation enters it, so that the
/// operation can pass it by. Entering makes its widgets.
#[derive(Debug, Clone, Copy, Default)]
pub struct Block {
    /// Which it is: the turn, and the block in that. A number would shift as blocks before it grow.
    pub key: (usize, usize),
    /// How many links it holds.
    pub links: usize,
    /// Whether one of them has focus.
    pub focused: bool,
    /// Whether any of its text is selected.
    pub selected: bool,
    /// Set by the operation, to pass it by.
    pub skip: bool,
}

/// Whether one of our widgets has focus.
#[derive(Debug, Default)]
pub struct Flag(pub bool);

impl Focusable for Flag {
    fn is_focused(&self) -> bool {
        self.0
    }

    fn focus(&mut self) {
        self.0 = true;
    }

    fn unfocus(&mut self) {
        self.0 = false;
    }
}

/// The parts of a wrapping widget that only pass calls on to the widget inside it.
macro_rules! pass_through {
    ($content:ident) => {
        fn size(&self) -> iced::Size<iced::Length> {
            self.$content.size()
        }

        fn mouse_interaction(
            &self,
            tree: &iced::advanced::widget::Tree,
            layout: iced::advanced::Layout,
            cursor: iced::advanced::mouse::Cursor,
            viewport: &iced::Rectangle,
            renderer: &iced::Renderer,
        ) -> iced::advanced::mouse::Interaction {
            self.$content
                .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
        }

        fn overlay<'b>(
            &'b mut self,
            tree: &'b mut iced::advanced::widget::Tree,
            layout: iced::advanced::Layout,
            renderer: &iced::Renderer,
            viewport: &iced::Rectangle,
            translation: iced::Vector,
            window: iced::Size,
        ) -> Vec<iced::advanced::overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
            self.$content.overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
                window,
            )
        }

        fn layout(
            &mut self,
            tree: &mut iced::advanced::widget::Tree,
            renderer: &iced::Renderer,
            limits: &iced::advanced::layout::Limits,
        ) {
            self.$content
                .layout(&mut tree.children[0], renderer, limits);
            tree.size = tree.children[0].size;
        }
    };
}
pub(crate) use pass_through;

/// Focuses the control at one place, and works out what its innermost scrollable must scroll by.
struct Place {
    target: Option<usize>,
    next: usize,
    scrollables: usize,
    inside: Option<(usize, Rectangle, Vector)>,
    entering: Option<(usize, Rectangle, Vector)>,
    reveal: Option<(usize, AbsoluteOffset)>,
}

impl Place {
    fn new(target: Option<usize>) -> Self {
        Self {
            target,
            next: 0,
            scrollables: 0,
            inside: None,
            entering: None,
            reveal: None,
        }
    }
}

impl Operation for Place {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let outside = self.inside;
        self.inside = self.entering.take().or(outside);
        operate(self);
        self.inside = outside;
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _content: Size,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.entering = Some((self.scrollables, bounds, translation));
        self.scrollables += 1;
    }

    fn focusable(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if self.target == Some(self.next) {
            state.focus();
            if let Some((scrollable, view, translation)) = self.inside {
                let seen = bounds.expand(MARGIN) - translation;
                let by = AbsoluteOffset {
                    x: overshoot(seen.x, seen.width, view.x, view.width),
                    y: overshoot(seen.y, seen.height, view.y, view.height),
                };
                if by.x != 0.0 || by.y != 0.0 {
                    self.reveal = Some((scrollable, by));
                }
            }
        } else {
            state.unfocus();
        }
        self.next += 1;
    }
}

/// How far a span lies outside a view: negative before its start, positive past its end.
fn overshoot(start: f32, length: f32, view: f32, view_length: f32) -> f32 {
    if start < view || length > view_length {
        start - view
    } else {
        (start + length - view - view_length).max(0.0)
    }
}

struct ScrollNth {
    left: usize,
    by: AbsoluteOffset,
}

impl Operation for ScrollNth {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Size,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if self.left == 0 {
            state.scroll_by(self.by, Animation::Instant, bounds, content);
        }
        self.left = self.left.wrapping_sub(1);
    }
}

/// The room kept around a control that scrolls into view, for its outline.
const MARGIN: f32 = 4.0;

/// Draws the focus outline this far outside a control.
pub fn draw_ring(renderer: &mut Renderer, theme: &Theme, bounds: Rectangle, gap: f32) {
    renderer.fill_quad(
        Quad {
            bounds: bounds.expand(gap),
            border: Border {
                color: colors(theme).text,
                width: 2.0,
                radius: 6.0.into(),
            },
            ..Quad::default()
        },
        Color::TRANSPARENT,
    );
}
