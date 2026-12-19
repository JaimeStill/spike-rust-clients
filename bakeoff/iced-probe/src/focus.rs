//! Moving focus through Iced's widget operations, and drawing it.
use iced::advanced::renderer::{Quad, Renderer as _};
use iced::advanced::widget::operation::focusable::{Count, count, find_focused, focus};
use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, Scrollable};
use iced::advanced::widget::operation::{Animation, Focusable, Operation, Outcome, black_box};
use iced::advanced::widget::{Id, Widget, tree::Tree};
use iced::advanced::{Layout, Shell};
use iced::{Border, Color, Element, Rectangle, Renderer, Size, Theme, Vector};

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
    fn run(&mut self, operation: &mut dyn Operation) {
        self.widget.operate(
            self.tree,
            self.layout,
            &self.viewport,
            self.renderer,
            operation,
        );
    }

    fn ask<T>(&mut self, mut operation: impl Operation<T>) -> Option<T> {
        self.run(&mut black_box(&mut operation));
        match operation.finish() {
            Outcome::Some(value) => Some(value),
            _ => None,
        }
    }

    /// The focused control's id, if it has one.
    pub fn focused(&mut self) -> Option<Id> {
        self.ask(find_focused())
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
    pub fn step(&mut self, back: bool, shell: &mut Shell<'_, Message>) {
        let Some(Count { focused, total }) = self.ask(count()) else {
            return;
        };
        if total > 0 {
            self.focus_at(Some(match (focused, back) {
                (None, false) => 0,
                (None, true) => total - 1,
                (Some(at), false) => (at + 1) % total,
                (Some(at), true) => (at + total - 1) % total,
            }));
        }
        shell.request_redraw();
    }
}

/// Focuses the control at one place, and works out what its innermost scrollable must scroll by.
struct Place {
    target: Option<usize>,
    next: usize,
    scrollables: usize,
    inside: Option<(usize, Rectangle, Vector)>,
    reveal: Option<(usize, AbsoluteOffset)>,
}

impl Place {
    fn new(target: Option<usize>) -> Self {
        Self {
            target,
            next: 0,
            scrollables: 0,
            inside: None,
            reveal: None,
        }
    }
}

impl Operation for Place {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let outside = self.inside;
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
        self.inside = Some((self.scrollables, bounds, translation));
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
                color: theme.palette().background.base.text,
                width: 2.0,
                radius: 6.0.into(),
            },
            ..Quad::default()
        },
        Color::TRANSPARENT,
    );
}
