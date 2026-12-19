//! The tree of widgets: layout, events, focus, and modal layers.
//!
//! [`Ui`] is the whole interface of one window, and needs no window to run. It adds to the tree
//! beneath, `masonry_core`, what that leaves to its user: a modal layer that keeps the keyboard, focus
//! that returns or moves on when a widget goes, and key presses that act on one widget alone.
//!
//! A component is a [`widget::Widget`], which is `masonry_core`'s own trait, let through: a trait of
//! ours would repeat it method by method. The [`widget`] module is the only door to it.

mod focus;
mod layers;
mod ui;

pub use ui::{Request, Ui};

/// What a component is written with.
pub mod widget {
    pub use crate::ui::is_command;
    pub use accesskit::{
        Action as AccessAction, ActionData as AccessData, Affine as AccessAffine, Node, NodeId,
        Rect as AccessRect, Role, TextPosition, TextSelection,
    };
    pub use cursor_icon::CursorIcon;
    pub use imaging::Painter;
    pub use kurbo::{Axis, Point, Rect, RoundedRect, Size, Stroke, Vec2};
    pub use masonry_core::core::keyboard::{
        Code, Key, KeyState, KeyboardEvent, Modifiers, NamedKey,
    };
    pub use masonry_core::core::{
        AccessCtx, AccessEvent, ChildrenIds, ComposeCtx, ErasedAction, EventCtx, Ime, LayoutCtx,
        MeasureCtx, NewWidget, NoAction, PaintCtx, PointerButton, PointerEvent, PropertiesMut,
        PropertiesRef, QueryCtx, RegisterCtx, ScrollDelta, TextEvent, TimerKey, Update, UpdateCtx,
        Widget, WidgetId, WidgetMut, WidgetPod,
    };
    pub use masonry_core::layout::{LenReq, Length, SizeDef};
    pub use ui_events::pointer::PointerState;
}
