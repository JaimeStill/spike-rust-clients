//! The window's root: its content, and a modal layer over it.

use crate::widget::{
    AccessCtx, Axis, ChildrenIds, LayoutCtx, LenReq, Length, MeasureCtx, NewWidget, NoAction, Node,
    PaintCtx, Painter, Point, PropertiesRef, RegisterCtx, Role, Size, Widget, WidgetId, WidgetMut,
    WidgetPod,
};

pub struct Layers {
    content: WidgetPod<dyn Widget>,
    modal: Option<WidgetPod<dyn Widget>>,
}

impl Layers {
    pub fn new(content: NewWidget<dyn Widget>) -> Self {
        Self {
            content: content.to_pod(),
            modal: None,
        }
    }

    pub fn content(&self) -> WidgetId {
        self.content.id()
    }

    /// Puts a modal over the content, in place of any other, or takes it off. The content is
    /// disabled under it, which keeps the pointer, the keyboard, and Tab away.
    pub fn set_modal(this: &mut WidgetMut<'_, Self>, modal: Option<NewWidget<dyn Widget>>) {
        let covered = modal.is_some();
        let old = std::mem::replace(&mut this.widget.modal, modal.map(NewWidget::to_pod));
        if let Some(old) = old {
            this.ctx.remove_child(old);
        }
        this.ctx
            .get_mut(&mut this.widget.content)
            .ctx
            .set_disabled(covered);
        this.ctx.children_changed();
    }
}

impl Widget for Layers {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.content);
        if let Some(modal) = &mut self.modal {
            ctx.register_child(modal);
        }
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
        for layer in std::iter::once(&mut self.content).chain(&mut self.modal) {
            ctx.run_layout(layer, size);
            ctx.place_child(layer, Point::ORIGIN);
        }
    }

    fn paint(&mut self, _: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, _: &mut Painter<'_>) {}

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, _: &mut Node) {}

    fn children_ids(&self) -> ChildrenIds {
        std::iter::once(&self.content)
            .chain(&self.modal)
            .map(WidgetPod::id)
            .collect()
    }
}
