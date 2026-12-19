//! Text to read.

use crate::Kit;
use crate::theme::{QUIET, TEXT};
use own_text::{Paragraph, Style};
use own_tree::widget::{
    AccessCtx, Axis, ChildrenIds, LayoutCtx, LenReq, Length, MeasureCtx, NoAction, Node, PaintCtx,
    Painter, Point, PropertiesRef, RegisterCtx, Role, Size, Widget, WidgetMut,
};

/// A piece of text that wraps where there is no room.
pub struct Label {
    kit: Kit,
    text: String,
    style: Style,
    paragraph: Paragraph,
    heading: bool,
}

impl Label {
    /// Plain text.
    pub fn new(kit: &Kit, text: &str) -> Self {
        Self::styled(kit, text, Style::new(14.0, TEXT), false)
    }

    /// Text of less weight than the rest.
    pub fn quiet(kit: &Kit, text: &str) -> Self {
        Self::styled(kit, text, Style::new(13.0, QUIET), false)
    }

    /// The title of what follows.
    pub fn heading(kit: &Kit, text: &str) -> Self {
        let style = Style {
            weight: 650.0,
            ..Style::new(17.0, TEXT)
        };
        Self::styled(kit, text, style, true)
    }

    fn styled(kit: &Kit, text: &str, style: Style, heading: bool) -> Self {
        Self {
            paragraph: Paragraph::new(&mut kit.fonts(), text, &style, &[]),
            kit: kit.clone(),
            text: text.to_owned(),
            style,
            heading,
        }
    }

    /// Changes the text.
    pub fn set_text(this: &mut WidgetMut<'_, Self>, text: &str) {
        let label = &mut *this.widget;
        if label.text != text {
            text.clone_into(&mut label.text);
            let mut fonts = label.kit.fonts();
            label.paragraph = Paragraph::new(&mut fonts, text, &label.style, &[]);
            drop(fonts);
            this.ctx.request_layout();
        }
    }
}

/// The size of text along an axis, as a container asks for it.
pub(crate) fn measure_text(
    paragraph: &mut Paragraph,
    axis: Axis,
    request: LenReq,
    cross: Option<Length>,
) -> f64 {
    match (axis, request) {
        (Axis::Horizontal, LenReq::MinContent) => paragraph.narrowest(),
        (Axis::Horizontal, LenReq::MaxContent) => paragraph.widest(),
        (Axis::Horizontal, LenReq::FitContent(space)) => paragraph.widest().min(space.get()),
        (Axis::Vertical, _) => {
            paragraph.wrap(cross.map_or(f64::INFINITY, Length::get));
            paragraph.size().height
        }
    }
}

impl Widget for Label {
    type Action = NoAction;

    fn register_children(&mut self, _: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        axis: Axis,
        request: LenReq,
        cross: Option<Length>,
    ) -> Length {
        Length::px(measure_text(&mut self.paragraph, axis, request, cross))
    }

    fn layout(&mut self, _: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        self.paragraph.wrap(size.width);
    }

    fn paint(&mut self, _: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let theme = self.kit.theme();
        self.paragraph
            .paint(painter, Point::ORIGIN, &|ink| theme.ink(ink));
    }

    fn accessibility_role(&self) -> Role {
        if self.heading {
            Role::Heading
        } else {
            Role::Label
        }
    }

    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        if self.heading {
            node.set_label(self.text.clone());
            node.set_level(1);
        } else {
            node.set_value(self.text.clone());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
