//! Where the keyboard goes when the widget that had it is gone, and which widget a key press is for.

use crate::widget::{KeyState, Widget, WidgetId};
use masonry_core::app::RenderRoot;
use masonry_core::core::WidgetRef;
use masonry_core::core::keyboard::{Code, Key, KeyboardEvent, NamedKey};

/// Where the focus was, and the Tab order around it at that time.
#[derive(Clone, Default)]
pub struct Trail {
    last: Option<WidgetId>,
    order: Vec<WidgetId>,
}

impl Trail {
    /// Notes the focused widget.
    pub fn note(&mut self, root: &RenderRoot) {
        let focused = root.focused_widget();
        if focused != self.last {
            self.last = focused;
            self.order = tab_order(root);
        }
    }

    /// Whether the focus was on a widget that can't have it any more.
    pub fn is_cut(&self, root: &RenderRoot) -> bool {
        self.last.is_some_and(|last| !can_focus(root, last))
    }

    /// The widget the focus was on, or the nearest after it, or else before it, that can have it now.
    pub fn nearest(&self, root: &RenderRoot) -> Option<WidgetId> {
        let last = self.last?;
        let at = self.order.iter().position(|id| *id == last).unwrap_or(0);
        let (before, after) = self.order.split_at(at.min(self.order.len()));
        std::iter::once(&last)
            .chain(after)
            .chain(before.iter().rev())
            .copied()
            .find(|id| can_focus(root, *id))
    }
}

fn can_focus(root: &RenderRoot, id: WidgetId) -> bool {
    root.get_widget(id).is_some_and(|widget| is_open(&widget))
}

fn is_open(widget: &WidgetRef<'_, dyn Widget>) -> bool {
    let ctx = widget.ctx();
    ctx.accepts_focus() && !ctx.is_disabled() && !ctx.is_stashed()
}

/// Every widget Tab reaches, in order.
pub fn tab_order(root: &RenderRoot) -> Vec<WidgetId> {
    fn visit(widget: &WidgetRef<'_, dyn Widget>, order: &mut Vec<WidgetId>) {
        if is_open(widget) {
            order.push(widget.id());
        }
        for child in widget.children() {
            visit(&child, order);
        }
    }
    let mut order = Vec::new();
    visit(&root.get_subwindow_root(0), &mut order);
    order
}

/// The keys held down, each with the widget that had the focus when it went down.
#[derive(Default)]
pub struct Presses(Vec<(Code, Option<WidgetId>)>);

impl Presses {
    /// Whether this key event is for the widget that has the focus. A press that moves the focus is
    /// spent: its repeats and its release don't reach the next widget. Tab alone goes on, since moving
    /// the focus is all it does.
    pub fn admits(&mut self, key: &KeyboardEvent, focused: Option<WidgetId>) -> bool {
        let held = self.0.iter().position(|(code, _)| *code == key.code);
        if key.state == KeyState::Down && !key.repeat {
            if let Some(held) = held {
                self.0.remove(held);
            }
            self.0.push((key.code, focused));
            return true;
        }
        let same = held.is_some_and(|held| self.0[held].1 == focused);
        if key.state == KeyState::Up
            && let Some(held) = held
        {
            self.0.remove(held);
        }
        same || key.key == Key::Named(NamedKey::Tab)
    }
}
