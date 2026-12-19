//! A dialog over the window.

use crate::Kit;
use own_tree::widget::{
    AccessCtx, Axis, ChildrenIds, EventCtx, Key, KeyState, LayoutCtx, LenReq, Length, MeasureCtx,
    NamedKey, NewWidget, Node, PaintCtx, Painter, Point, PropertiesMut, PropertiesRef, Rect,
    RegisterCtx, Role, RoundedRect, Size, Stroke, TextEvent, Widget, WidgetPod,
};

const WIDTH: f64 = 360.0;
const MARGIN: f64 = 16.0;

/// The person left a [`Dialog`] with Escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Closed;

/// A card in the middle of the window, over a veil. [`own_tree::Ui::open_modal`] shows it.
pub struct Dialog {
    kit: Kit,
    name: String,
    content: WidgetPod<dyn Widget>,
    card: Rect,
}

impl Dialog {
    /// A dialog with a name for accessibility tools.
    pub fn new(kit: &Kit, name: &str, content: NewWidget<impl Widget + ?Sized>) -> Self {
        Self {
            kit: kit.clone(),
            name: name.to_owned(),
            content: content.erased().to_pod(),
            card: Rect::ZERO,
        }
    }
}

impl Widget for Dialog {
    type Action = Closed;

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if let TextEvent::Keyboard(key) = event
            && key.state == KeyState::Down
            && key.key == Key::Named(NamedKey::Escape)
        {
            ctx.submit_action::<Closed>(Closed);
            ctx.set_handled();
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.content);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        axis: Axis,
        _: LenReq,
        cross: Option<Length>,
    ) -> Length {
        ctx.redirect_measurement(&mut self.content, axis, cross)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        let width = WIDTH.min(size.width - 2.0 * MARGIN).max(0.0);
        let needs = ctx.compute_length(
            &mut self.content,
            LenReq::MaxContent.into(),
            size.into(),
            Axis::Vertical,
            Some(Length::px(width)),
        );
        let height = needs.get().min(size.height - 2.0 * MARGIN).max(0.0);
        let card = Size::new(width, height);
        let at = (size - card) / 2.0;
        let origin = Point::new(at.width.round(), at.height.round());
        self.card = Rect::from_origin_size(origin, card);
        ctx.run_layout(&mut self.content, card);
        ctx.place_child(&mut self.content, origin);
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let theme = self.kit.theme();
        painter.fill_rect(ctx.border_box(), theme.veil);
        let card = RoundedRect::from_rect(self.card, 10.0);
        painter.fill(card, theme.page).draw();
        painter.stroke(card, &Stroke::new(1.0), theme.edge).draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::Dialog
    }

    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.name.clone());
        node.set_modal();
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.content.id()])
    }
}
