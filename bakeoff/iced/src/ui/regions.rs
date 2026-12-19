//! The three regions: side by side, or one at a time when the window is narrow.
//!
//! All three stay in the widget tree, so that one that is out of sight keeps its scroll position.
use super::focus::Region;
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{Meta, Widget, tree};
use iced::advanced::{Layout, Shell, layout, mouse, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

/// The width from which all three show: a window of 720, less [`super::app::EDGE`] on both sides.
const WIDE: f32 = 720.0 - super::app::EDGE * 2.0;
const GAP: f32 = 12.0;

/// The bar that switches regions, then the tree, the list, and the answer.
pub struct Regions<'a, Message> {
    parts: [Element<'a, Message>; 4],
    shown: usize,
}

impl<'a, Message: 'a> Regions<'a, Message> {
    /// Shows region `shown` alone when the window is narrow.
    pub fn new(parts: [Element<'a, Message>; 4], shown: usize) -> Self {
        Self { parts, shown }
    }

    fn shows(&self, part: usize, width: f32) -> bool {
        if width >= WIDE {
            part > 0
        } else {
            part == 0 || part == self.shown + 1
        }
    }
}

/// Which parts showed at the last layout.
type Showed = [bool; 4];

impl<Message> Meta for Regions<'_, Message> {}

impl<Message> Widget<Message, Theme, Renderer> for Regions<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Showed>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Showed::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        tree.diff_children(&mut self.parts);
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        let room = limits.bounds();
        tree.size = room;
        for i in 0..self.parts.len() {
            let shows = self.shows(i, room.width);
            let showed = &mut tree.state.downcast_mut::<Showed>()[i];
            if std::mem::replace(showed, shows) && !shows {
                // Out of sight it hears of no press or key, so it would keep focus as another takes it.
                let tree = &mut tree.children[i];
                let layout = Layout::new(tree.size);
                let mut region = Region {
                    widget: &mut self.parts[i],
                    tree,
                    layout,
                    viewport: Rectangle::with_size(room),
                    renderer,
                };
                region.focus_at(None);
            }
        }
        let mut place = |i: usize, at: Point, size: Size, fixed: bool| {
            let least = if fixed { size } else { Size::ZERO };
            let child = &mut tree.children[i];
            self.parts[i].layout(child, renderer, &layout::Limits::new(least, size));
            child.translation = at - Point::ORIGIN;
            child.size
        };
        if room.width >= WIDE {
            let tree = (room.width * 0.22).clamp(150.0, 280.0);
            let list = (room.width * 0.30).clamp(230.0, 400.0);
            let mut x = 0.0;
            for (i, width) in [
                (1, tree),
                (2, list),
                (3, room.width - tree - list - GAP * 2.0),
            ] {
                place(i, Point::new(x, 0.0), Size::new(width, room.height), true);
                x += width + GAP;
            }
        } else {
            let bar = place(0, Point::ORIGIN, room, false).height + GAP;
            let rest = Size::new(room.width, (room.height - bar).max(0.0));
            place(self.shown + 1, Point::new(0.0, bar), rest, true);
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
        let width = layout.bounds().width;
        operation.traverse(&mut |operation| {
            for (i, (at, child)) in layout.iter_mut(&mut tree.children).enumerate() {
                if self.shows(i, width) {
                    self.parts[i].operate(child, at, viewport, renderer, operation);
                }
            }
        });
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
        let width = layout.bounds().width;
        for (i, (at, child)) in layout.iter_mut(&mut tree.children).enumerate() {
            if self.shows(i, width) {
                self.parts[i].update(child, event, at, cursor, renderer, shell, viewport);
            }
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
        let width = layout.bounds().width;
        for (i, (at, child)) in layout.iter(&tree.children).enumerate() {
            if self.shows(i, width) {
                self.parts[i].draw(child, renderer, theme, style, at, cursor, viewport);
            }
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
        let width = layout.bounds().width;
        layout
            .iter(&tree.children)
            .enumerate()
            .filter(|(i, _)| self.shows(*i, width))
            .map(|(i, (at, child))| {
                self.parts[i].mouse_interaction(child, at, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    fn overlay<'b>(
        &'b mut self,
        _tree: &'b mut tree::Tree,
        _layout: Layout,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        _translation: Vector,
        _window: Size,
    ) -> Vec<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        Vec::new()
    }
}
