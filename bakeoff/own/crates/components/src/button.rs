//! A button.

use crate::Kit;
use crate::label::measure_text;
use crate::theme::{ON_ACCENT, TEXT, Theme};
use own_text::{Paragraph, Style};
use own_tree::widget::{
    AccessAction, AccessCtx, AccessEvent, Axis, ChildrenIds, EventCtx, Key, KeyState, LayoutCtx,
    LenReq, Length, MeasureCtx, NamedKey, Node, PaintCtx, Painter, Point, PointerButton,
    PointerEvent, PropertiesMut, PropertiesRef, Rect, RegisterCtx, Role, RoundedRect, Size, Stroke,
    TextEvent, Update, UpdateCtx, Widget, WidgetMut,
};
use peniko::Color;

const PADDING: Size = Size::new(12.0, 6.0);
const ROUNDING: f64 = 6.0;
/// How far the focus ring reaches past its control.
const REACH: f64 = 3.0;

/// The person pressed a [`Button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed;

/// A button with text on it.
pub struct Button {
    kit: Kit,
    text: String,
    paragraph: Paragraph,
    main: bool,
}

impl Button {
    /// A plain button.
    pub fn new(kit: &Kit, text: &str) -> Self {
        Self::build(kit, text, false)
    }

    /// The button for what people mostly came to do.
    pub fn main(kit: &Kit, text: &str) -> Self {
        Self::build(kit, text, true)
    }

    fn build(kit: &Kit, text: &str, main: bool) -> Self {
        Self {
            kit: kit.clone(),
            text: text.to_owned(),
            paragraph: paragraph(kit, text, main),
            main,
        }
    }

    /// Changes the text.
    pub fn set_text(this: &mut WidgetMut<'_, Self>, text: &str) {
        text.clone_into(&mut this.widget.text);
        this.widget.paragraph = paragraph(&this.widget.kit, text, this.widget.main);
        this.ctx.request_layout();
    }
}

fn paragraph(kit: &Kit, text: &str, main: bool) -> Paragraph {
    let style = Style {
        weight: 500.0,
        ..Style::new(14.0, if main { ON_ACCENT } else { TEXT })
    };
    Paragraph::new(&mut kit.fonts(), text, &style, &[])
}

/// Paints the ring around a control that has the focus.
pub(crate) fn paint_ring(painter: &mut Painter<'_>, theme: &Theme, rect: Rect, rounding: f64) {
    let ring = RoundedRect::from_rect(rect.inflate(2.0, 2.0), rounding + 2.0);
    painter.stroke(ring, &Stroke::new(2.0), theme.accent).draw();
}

/// Makes room for [`paint_ring`].
pub(crate) fn leave_room_for_ring(ctx: &mut LayoutCtx<'_>) {
    ctx.set_paint_insets(REACH);
}

/// Whether a key presses the control that has the focus. A held key's repeats don't.
pub(crate) fn is_press(event: &TextEvent) -> bool {
    let TextEvent::Keyboard(key) = event else {
        return false;
    };
    key.state == KeyState::Down
        && !key.repeat
        && !(key.modifiers.ctrl() || key.modifiers.alt() || key.modifiers.meta())
        && match &key.key {
            Key::Named(NamedKey::Enter) => true,
            Key::Character(text) => text == " ",
            Key::Named(_) => false,
        }
}

impl Widget for Button {
    type Action = Pressed;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(press) if press.button == Some(PointerButton::Primary) => {
                ctx.request_focus();
                ctx.capture_pointer();
                ctx.request_render();
                ctx.set_handled();
            }
            PointerEvent::Up(_) if ctx.is_active() => {
                if ctx.is_hovered() {
                    ctx.submit_action::<Pressed>(Pressed);
                }
                ctx.request_render();
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if is_press(event) {
            ctx.submit_action::<Pressed>(Pressed);
            ctx.set_handled();
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if event.action == AccessAction::Click {
            ctx.submit_action::<Pressed>(Pressed);
            ctx.set_handled();
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::HoveredChanged(_) | Update::FocusChanged(_) | Update::ActiveChanged(_) =
            event
        {
            ctx.request_render();
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        axis: Axis,
        request: LenReq,
        cross: Option<Length>,
    ) -> Length {
        let room = |length: Length, padding: f64| length.saturating_sub(Length::px(2.0 * padding));
        let (request, padding) = match (axis, request) {
            (Axis::Horizontal, LenReq::FitContent(space)) => (
                LenReq::FitContent(room(space, PADDING.width)),
                PADDING.width,
            ),
            (Axis::Horizontal, request) => (request, PADDING.width),
            (Axis::Vertical, request) => (request, PADDING.height),
        };
        let cross = cross.map(|cross| room(cross, PADDING.width));
        let text = measure_text(&mut self.paragraph, axis, request, cross);
        Length::px((text + 2.0 * padding).ceil())
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        self.paragraph.wrap(size.width - 2.0 * PADDING.width);
        leave_room_for_ring(ctx);
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let theme = self.kit.theme();
        let rect = ctx.border_box();
        let shape = RoundedRect::from_rect(rect, ROUNDING);
        let held = ctx.is_active() && ctx.is_hovered();
        let fill = match (self.main, held || ctx.is_hovered()) {
            (true, _) => theme.accent,
            (false, true) => theme.pressed,
            (false, false) => theme.raised,
        };
        painter.fill(shape, fill).draw();
        if !self.main {
            let edge = RoundedRect::from_rect(rect.inset(-0.5), ROUNDING);
            painter.stroke(edge, &Stroke::new(1.0), theme.line).draw();
        } else if held {
            painter.fill(shape, Color::from_rgba8(0, 0, 0, 40)).draw();
        }
        let origin = (rect.size() - self.paragraph.size()) / 2.0;
        let origin = Point::new(origin.width.round(), origin.height.round());
        self.paragraph.paint(painter, origin, &|ink| theme.ink(ink));
        if ctx.is_focus_target() {
            paint_ring(painter, &theme, rect, ROUNDING);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Button
    }

    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.text.clone());
        node.add_action(AccessAction::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
