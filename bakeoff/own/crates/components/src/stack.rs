//! Widgets one after another.

use crate::Kit;
use own_tree::widget::{
    AccessCtx, Axis, ChildrenIds, LayoutCtx, LenReq, Length, MeasureCtx, NewWidget, NoAction, Node,
    PaintCtx, Painter, Point, PropertiesRef, RegisterCtx, Role, Size, Widget, WidgetId, WidgetMut,
    WidgetPod,
};

/// Where the widgets of a row stand across it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Each as tall as the row.
    #[default]
    Fill,
    /// In the middle.
    Center,
    /// At the bottom.
    End,
}

struct Entry {
    pod: WidgetPod<dyn Widget>,
    grows: bool,
}

/// A row or a column. Widgets take the space they need, and those that grow share what is left. One
/// without a length along the stack leaves no gap beside it.
pub struct Stack {
    axis: Axis,
    entries: Vec<Entry>,
    gap: f64,
    padding: Size,
    align: Align,
    widest: f64,
    page: Option<Kit>,
}

impl Stack {
    /// An empty row, from left to right.
    pub fn row(gap: f64) -> Self {
        Self::new(Axis::Horizontal, gap)
    }

    /// An empty column, from top to bottom. Each widget in it is as wide as the column.
    pub fn column(gap: f64) -> Self {
        Self::new(Axis::Vertical, gap)
    }

    fn new(axis: Axis, gap: f64) -> Self {
        Self {
            axis,
            entries: Vec::new(),
            gap,
            padding: Size::ZERO,
            align: Align::Fill,
            widest: f64::INFINITY,
            page: None,
        }
    }

    /// Adds a widget that takes the space it needs.
    #[must_use]
    pub fn with(self, child: NewWidget<impl Widget + ?Sized>) -> Self {
        self.push(child, false)
    }

    /// Adds a widget that takes the space that is left.
    #[must_use]
    pub fn with_growing(self, child: NewWidget<impl Widget + ?Sized>) -> Self {
        self.push(child, true)
    }

    fn push(mut self, child: NewWidget<impl Widget + ?Sized>, grows: bool) -> Self {
        let pod = child.erased().to_pod();
        self.entries.push(Entry { pod, grows });
        self
    }

    /// Keeps this much space inside its edges: at the sides, and at the top and bottom.
    #[must_use]
    pub fn padded(mut self, sides: f64, ends: f64) -> Self {
        self.padding = Size::new(sides, ends);
        self
    }

    /// Places the widgets across a row.
    #[must_use]
    pub fn aligned(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Keeps its widgets within this width, in the middle of what there is.
    #[must_use]
    pub fn at_most(mut self, width: f64) -> Self {
        self.widest = width;
        self
    }

    /// Fills its space with the page's color, for the one around everything else.
    #[must_use]
    pub fn as_page(mut self, kit: &Kit) -> Self {
        self.page = Some(kit.clone());
        self
    }

    /// Adds a widget before the one at `index`.
    pub fn insert(
        this: &mut WidgetMut<'_, Self>,
        index: usize,
        child: NewWidget<impl Widget + ?Sized>,
    ) {
        let entry = Entry {
            pod: child.erased().to_pod(),
            grows: false,
        };
        this.widget.entries.insert(index, entry);
        this.ctx.children_changed();
    }

    /// Takes a widget out. One that isn't in it is left alone.
    pub fn remove(this: &mut WidgetMut<'_, Self>, child: WidgetId) {
        let entries = &mut this.widget.entries;
        if let Some(index) = entries.iter().position(|entry| entry.pod.id() == child) {
            let entry = entries.remove(index);
            this.ctx.remove_child(entry.pod);
        }
    }

    fn inner_width(&self, width: f64) -> f64 {
        (width - 2.0 * self.padding.width).clamp(0.0, self.widest)
    }
}

/// The lengths of widgets along a stack `space` long.
fn share(needs: &[f64], grows: impl Fn(usize) -> bool, gap: f64, space: f64) -> Vec<f64> {
    let shown = (0..needs.len()).filter(|index| needs[*index] > 0.0 || grows(*index));
    let gaps = gap * (shown.count() as f64 - 1.0).max(0.0);
    let growing = (0..needs.len()).filter(|index| grows(*index)).count();
    let fixed: f64 = (0..needs.len())
        .filter(|index| !grows(*index))
        .map(|index| needs[index])
        .sum();
    let left = (space - gaps - fixed).max(0.0);
    (0..needs.len())
        .map(|index| {
            if grows(index) {
                (left / growing as f64).floor()
            } else {
                needs[index]
            }
        })
        .collect()
}

impl Widget for Stack {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for entry in &mut self.entries {
            ctx.register_child(&mut entry.pod);
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        axis: Axis,
        request: LenReq,
        cross: Option<Length>,
    ) -> Length {
        let padding = match axis {
            Axis::Horizontal => self.padding.width,
            Axis::Vertical => self.padding.height,
        } * 2.0;
        let inside = request.reduce(Length::px(padding));
        let space = ctx.context_size();
        let across = cross.map(|width| self.inner_width(width.get()));
        // In a row, how tall a widget is depends on the width it gets.
        let widths = match (self.axis, axis, across) {
            (Axis::Horizontal, Axis::Vertical, Some(width)) => {
                let needs: Vec<f64> = self
                    .entries
                    .iter_mut()
                    .map(|entry| {
                        let fit = LenReq::FitContent(Length::px(width)).into();
                        ctx.compute_length(&mut entry.pod, fit, space, Axis::Horizontal, None)
                            .get()
                    })
                    .collect();
                let grows = |index: usize| self.entries[index].grows;
                Some(share(&needs, grows, self.gap, width))
            }
            _ => None,
        };
        let lengths: Vec<f64> = self
            .entries
            .iter_mut()
            .enumerate()
            .map(|(index, entry)| {
                let width = widths.as_ref().map(|widths| widths[index]).or(across);
                let width = width.map(Length::px);
                let request = inside.into();
                ctx.compute_length(&mut entry.pod, request, space, axis, width)
                    .get()
            })
            .collect();
        let inner = if axis == self.axis {
            let shown = lengths.iter().filter(|length| **length > 0.0).count();
            lengths.iter().sum::<f64>() + self.gap * (shown as f64 - 1.0).max(0.0)
        } else {
            lengths.into_iter().fold(0.0, f64::max)
        };
        Length::px(inner + padding)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        let width = self.inner_width(size.width);
        let height = (size.height - 2.0 * self.padding.height).max(0.0);
        let left = ((size.width - width) / 2.0).round();
        let context = size.into();
        let row = self.axis == Axis::Horizontal;
        let needs: Vec<f64> = self
            .entries
            .iter_mut()
            .map(|entry| {
                let (fit, cross) = if row {
                    (LenReq::FitContent(Length::px(width)), None)
                } else {
                    (LenReq::MaxContent, Some(Length::px(width)))
                };
                ctx.compute_length(&mut entry.pod, fit.into(), context, self.axis, cross)
                    .get()
            })
            .collect();
        let grows = |index: usize| self.entries[index].grows;
        let lengths = share(&needs, grows, self.gap, if row { width } else { height });
        let mut at = if row { left } else { self.padding.height };
        for (entry, length) in self.entries.iter_mut().zip(lengths) {
            let (size, origin) = if row {
                let tall = if self.align == Align::Fill {
                    height
                } else {
                    let cross = Some(Length::px(length));
                    let fit = LenReq::MaxContent.into();
                    ctx.compute_length(&mut entry.pod, fit, context, Axis::Vertical, cross)
                        .get()
                        .min(height)
                };
                let top = match self.align {
                    Align::Fill => 0.0,
                    Align::Center => ((height - tall) / 2.0).round(),
                    Align::End => height - tall,
                };
                let origin = Point::new(at, self.padding.height + top);
                (Size::new(length, tall), origin)
            } else {
                (Size::new(width, length), Point::new(left, at))
            };
            ctx.run_layout(&mut entry.pod, size);
            ctx.place_child(&mut entry.pod, origin);
            if length > 0.0 {
                at += length + self.gap;
            }
        }
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        if let Some(kit) = &self.page {
            painter.fill_rect(ctx.border_box(), kit.theme().page);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, _: &mut Node) {}

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn children_ids(&self) -> ChildrenIds {
        self.entries.iter().map(|entry| entry.pod.id()).collect()
    }
}
