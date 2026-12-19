//! The conversation: one selection across all its text, a view that follows the end, and blocks
//! whose widgets are made only while they show.
//!
//! Iced selects text by the shape of the drag, and drops it while text streams in. It also makes and
//! lays out every widget of a page for every change to it. Both are replaced here.
use super::app::{Message, Turn};
use super::focus::{Block, Flag, Region, draw_ring, pass_through};
use super::markdown::{Viewer, sent, settings};
use super::prose::{Leaf, Place};
use super::theme;
use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, RelativeOffset};
use iced::advanced::widget::operation::{Animation, Focusable, Operation, Scrollable};
use iced::advanced::widget::{Id, Meta, Widget, tree};
use iced::advanced::{Layout, Shell, layout, mouse, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{markdown, scrollable};
use iced::{
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, touch, window,
};
use std::any::Any;
use std::cell::OnceCell;
use std::collections::HashMap;

/// A place in the conversation: the block, the text in it, and the place in that.
type Spot = ((usize, usize), usize, Place);

const LINE: f32 = 40.0;

/// The conversation.
pub struct Transcript<'a> {
    id: Id,
    sent: usize,
    content: Element<'a, Message>,
}

impl<'a> Transcript<'a> {
    /// Shows these turns, and goes to the end when a person sends another.
    pub fn new(id: impl Into<Id>, turns: &'a [Turn], theme: &'a Theme) -> Self {
        Self {
            id: id.into(),
            sent: turns.iter().filter(|t| matches!(t, Turn::Sent(_))).count(),
            content: scrollable(Blocks::new(turns, theme))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::scroll)
                ._boxed(),
        }
    }
}

#[derive(Default)]
struct State {
    focused: Flag,
    drag: Option<Drag>,
    click: Option<mouse::Click>,
    follow: Follow,
    sent: usize,
}

/// Whether the view stays at the end as the answer grows.
///
/// Iced does this by itself only until the first turn of the wheel, even one that moves nothing. It
/// also ends a turn of the wheel where the end was when it began.
#[derive(Default)]
struct Follow {
    on: bool,
    offset: f32,
    end: f32,
    /// The end that the reader last scrolled towards, and whether the view has moved since.
    towards: Option<(f32, bool)>,
}

impl Follow {
    /// The reader scrolls up or down. The view may take some frames to get there.
    fn turn(&mut self, up: bool) {
        if up {
            self.on = false;
            self.offset = f32::INFINITY;
        }
        self.towards = (!up).then_some((self.end, false));
    }

    /// Takes in where the view is now.
    fn at(&mut self, offset: f32, end: f32) -> bool {
        if offset > self.offset {
            let goal = self.towards.map_or(self.end, |(goal, _)| goal);
            self.on |= offset >= goal.min(end) - 1.0;
            self.towards = self.towards.map(|(goal, _)| (goal, true));
        } else {
            self.on &= offset >= self.offset || offset >= end - 1.0;
            self.towards = self.towards.filter(|(_, moved)| !moved);
        }
        self.on |= end <= 0.0;
        (self.offset, self.end) = (offset, end);
        self.on
    }
}

#[derive(Clone, Copy)]
struct Drag {
    from: (Spot, Spot),
    at: Point,
}

impl Meta for Transcript<'_> {}

impl Widget<Message, Theme, Renderer> for Transcript<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            sent: self.sent,
            ..State::default()
        })
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    pass_through!(content);

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        operation.focusable(Some(&self.id), layout.bounds(), &mut state.focused);
        self.content
            .operate(&mut tree.children[0], layout, viewport, renderer, operation);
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
        let state = tree.state.downcast_mut::<State>();
        self.content.update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            shell,
            viewport,
        );
        let bounds = layout.bounds();
        let mut content = Region {
            widget: &mut self.content,
            tree: &mut tree.children[0],
            layout,
            viewport: *viewport,
            renderer,
        };

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                    delta;
                if *y != 0.0 {
                    state.follow.turn(*y > 0.0);
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                // A link under the pointer has taken focus by now.
                let over = cursor.position_over(bounds);
                let on_link = content.focused().place.is_some();
                let focused = over.is_some() && !on_link;
                if state.focused.0 != focused {
                    state.focused.0 = focused;
                    shell.request_redraw();
                }
                let Some(at) = over else { return };
                if *button != mouse::Button::Left || shell.is_event_captured() {
                    return;
                }
                let click = mouse::Click::new(at, *button, state.click);
                state.click = Some(click);
                let hit = hit(&mut content, at);
                state.drag = hit.map(|hit| Drag {
                    from: match click.kind() {
                        mouse::click::Kind::Single => (hit.spot, hit.spot),
                        mouse::click::Kind::Double => hit.word,
                        mouse::click::Kind::Triple => hit.all,
                    },
                    at,
                });
                if let Some(drag) = state.drag {
                    content.run(&mut Select::new(drag.from));
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(drag) = &mut state.drag {
                    drag.at = *position;
                    extend(&mut content, *drag);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => state.drag = None,
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if !shell.is_event_captured() =>
            {
                if modifiers.command() {
                    match key.as_ref() {
                        Key::Character("c") => {
                            let mut copy = Copy::default();
                            content.run(&mut copy);
                            if copy.text.is_empty() {
                                return;
                            }
                            shell.write_clipboard(copy.text);
                        }
                        Key::Character("a") if state.focused.0 => {
                            let last = (
                                (usize::MAX, usize::MAX),
                                usize::MAX,
                                (usize::MAX, usize::MAX),
                            );
                            content.run(&mut Select::new((((0, 0), 0, (0, 0)), last)));
                        }
                        _ => return,
                    }
                } else if state.focused.0
                    && modifiers.is_empty()
                    && let Key::Named(key) = key
                {
                    let page = (bounds.height - LINE).max(LINE);
                    let to = match key {
                        Named::ArrowUp => To::By(-LINE),
                        Named::ArrowDown => To::By(LINE),
                        Named::PageUp => To::By(-page),
                        Named::PageDown => To::By(page),
                        Named::Home => To::Start,
                        Named::End => To::End,
                        _ => return,
                    };
                    match to {
                        To::End => state.follow.on = true,
                        To::By(by) => state.follow.turn(by < 0.0),
                        _ => state.follow.turn(true),
                    }
                    content.run(&mut Scroll::new(to));
                } else {
                    return;
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(_)) => {
                if let Some(drag) = state.drag {
                    let past = (drag.at.y - bounds.y).min(0.0)
                        + (drag.at.y - bounds.y - bounds.height).max(0.0);
                    if past != 0.0 {
                        let step = (past * 0.3).clamp(-30.0, 30.0);
                        state.follow.turn(step < 0.0);
                        content.run(&mut Scroll::new(To::By(step)));
                        extend(&mut content, drag);
                        shell.request_redraw();
                    }
                }
                let mut scroll = Scroll::new(To::Stay);
                content.run(&mut scroll);
                state.follow.on |= std::mem::replace(&mut state.sent, self.sent) < self.sent;
                if state.follow.at(scroll.offset, scroll.end) {
                    content.run(&mut Scroll::new(To::End));
                    state.follow.offset = scroll.end.max(0.0);
                }
            }
            _ => {}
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
        self.content.draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        if tree.state.downcast_ref::<State>().focused.0 {
            iced::advanced::Renderer::with_layer(renderer, *viewport, |renderer| {
                draw_ring(renderer, theme, layout.bounds(), -1.0);
            });
        }
    }
}

/// Selects from where the drag began to where the pointer is.
fn extend(content: &mut Region<'_, '_, Message>, drag: Drag) {
    let Some(head) = hit(content, drag.at) else {
        return;
    };
    let range = (drag.from.0.min(head.spot), drag.from.1.max(head.spot));
    content.run(&mut Select::new(range));
}

fn hit(content: &mut Region<'_, '_, Message>, at: Point) -> Option<Found> {
    let mut hit = Hit {
        at,
        nearest: (f32::INFINITY, f32::INFINITY),
        found: None,
        count: Count::default(),
        offset: Vector::ZERO,
        entering: Vector::ZERO,
    };
    content.run(&mut hit);
    hit.found
}

enum To {
    Stay,
    By(f32),
    Start,
    End,
}

/// Scrolls the conversation, or only says where it is.
struct Scroll {
    to: To,
    offset: f32,
    end: f32,
}

impl Scroll {
    fn new(to: To) -> Self {
        Self {
            to,
            offset: 0.0,
            end: 0.0,
        }
    }
}

impl Operation for Scroll {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Size,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        self.offset = translation.y;
        self.end = content.height - bounds.height;
        let snap = |y| RelativeOffset {
            x: None,
            y: Some(y),
        };
        match self.to {
            To::Stay => {}
            To::By(y) => {
                let by = AbsoluteOffset { x: 0.0, y };
                state.scroll_by(by, Animation::Instant, bounds, content);
            }
            To::Start => state.snap_to(snap(0.0), Animation::Instant, bounds, content),
            To::End => state.snap_to(snap(1.0), Animation::Instant, bounds, content),
        }
    }
}

/// Which text an operation is at.
#[derive(Default)]
struct Count {
    block: (usize, usize),
    leaves: usize,
}

impl Count {
    fn block(&mut self, block: &Block) {
        self.block = block.key;
        self.leaves = 0;
    }

    fn leaf(&mut self) -> ((usize, usize), usize) {
        self.leaves += 1;
        (self.block, self.leaves - 1)
    }
}

struct Found {
    spot: Spot,
    word: (Spot, Spot),
    all: (Spot, Spot),
}

/// Finds the text nearest to a point. Above a text is its start, and below it its end.
struct Hit {
    at: Point,
    nearest: (f32, f32),
    found: Option<Found>,
    count: Count,
    offset: Vector,
    entering: Vector,
}

fn away(at: f32, start: f32, length: f32) -> f32 {
    (start - at).max(at - start - length).max(0.0)
}

impl Operation for Hit {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let outside = self.offset;
        self.offset = outside + std::mem::replace(&mut self.entering, Vector::ZERO);
        operate(self);
        self.offset = outside;
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content: Size,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.entering = translation;
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        let bounds = bounds - self.offset;
        let down = away(self.at.y, bounds.y, bounds.height);
        if let Some(block) = state.downcast_mut::<Block>() {
            self.count.block(block);
            block.skip = down > self.nearest.0;
        } else if let Some(leaf) = state.downcast_mut::<Leaf>() {
            let (block, index) = self.count.leaf();
            let distance = (down, away(self.at.x, bounds.x, bounds.width));
            if distance < self.nearest {
                self.nearest = distance;
                let place = if self.at.y < bounds.y {
                    (0, 0)
                } else if self.at.y > bounds.y + bounds.height {
                    leaf.end()
                } else {
                    leaf.place_at(Point::ORIGIN + (self.at - bounds.position()))
                };
                let word = leaf.word_at(place);
                self.found = Some(Found {
                    spot: (block, index, place),
                    word: ((block, index, word.0), (block, index, word.1)),
                    all: ((block, index, (0, 0)), (block, index, leaf.end())),
                });
            }
        }
    }
}

/// Selects everything between two spots, and nothing else.
struct Select {
    range: (Spot, Spot),
    count: Count,
}

impl Select {
    fn new(range: (Spot, Spot)) -> Self {
        Self {
            range,
            count: Count::default(),
        }
    }
}

impl Operation for Select {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        let (start, end) = self.range;
        if let Some(block) = state.downcast_mut::<Block>() {
            self.count.block(block);
            block.skip = !block.selected && !(start.0..=end.0).contains(&block.key);
        } else if let Some(leaf) = state.downcast_mut::<Leaf>() {
            let at = self.count.leaf();
            let (first, last) = ((start.0, start.1), (end.0, end.1));
            leaf.selected = (first <= at && at <= last)
                .then(|| {
                    let from = if at == first { start.2 } else { (0, 0) };
                    let to = if at == last { end.2 } else { leaf.end() };
                    (from, to.min(leaf.end()))
                })
                .filter(|(from, to)| from < to);
        }
    }
}

/// Joins the selected text: with a line break, or with a tab or a space beside each other.
#[derive(Default)]
pub struct Copy {
    /// What is selected.
    pub text: String,
    last: Option<(f32, &'static str)>,
}

impl Operation for Copy {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(block) = state.downcast_mut::<Block>() {
            block.skip = !block.selected;
        } else if let Some(leaf) = state.downcast_mut::<Leaf>()
            && let Some(text) = leaf.copy()
        {
            if let Some((bottom, after)) = self.last {
                let beside = bounds.y < bottom;
                self.text.push_str(if beside { after } else { "\n" });
            }
            self.text.push_str(&text);
            self.last = Some((bounds.y + bounds.height, leaf.after));
        }
    }
}

/// Counts what a [`Block`] says of itself.
#[derive(Default)]
struct Look(Block);

impl Operation for Look {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.0.links += 1;
        self.0.focused |= state.is_focused();
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(leaf) = state.downcast_mut::<Leaf>() {
            self.0.selected |= leaf.selected.is_some();
        }
    }
}

/// Which block it is, and what its widgets were made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Made {
    turn: usize,
    item: usize,
    length: usize,
    dark: bool,
}

enum Source<'a> {
    Sent(&'a str),
    Item(&'a markdown::Item),
}

struct Part<'a> {
    made: Made,
    gap: f32,
    source: Source<'a>,
    widget: OnceCell<Element<'a, Message>>,
}

/// Every block of the conversation, one below the other.
struct Blocks<'a> {
    parts: Vec<Part<'a>>,
    theme: &'a Theme,
}

impl<'a> Blocks<'a> {
    fn new(turns: &'a [Turn], theme: &'a Theme) -> Self {
        let dark = theme.palette().is_dark;
        let mut parts = Vec::new();
        for (turn, content) in turns.iter().enumerate() {
            let mut push = |item, length, gap, source| {
                let made = Made {
                    turn,
                    item,
                    length,
                    dark,
                };
                parts.push(Part {
                    made,
                    gap,
                    source,
                    widget: OnceCell::new(),
                });
            };
            match content {
                Turn::Sent(text) => push(0, 0, 24.0, Source::Sent(text)),
                Turn::Answer { content, done } => {
                    let items = content.items();
                    let mut last_heading = false;
                    for (i, item) in items.iter().enumerate() {
                        // Only the last item changes while text arrives.
                        let growing = !done && i + 1 == items.len();
                        let heading = matches!(item, markdown::Item::Heading(..));
                        let gap = match (i, last_heading, heading) {
                            (0, _, _) => 24.0,
                            (_, true, _) => 8.0,
                            (_, _, true) => 24.0,
                            _ => 14.0,
                        };
                        let length = if growing { content.raw().len() } else { 0 };
                        push(i, length, gap, Source::Item(item));
                        last_heading = heading;
                    }
                }
            }
        }
        if let Some(first) = parts.first_mut() {
            first.gap = 4.0;
        }
        Self { parts, theme }
    }
}

impl<'a> Part<'a> {
    fn make(&self, theme: &Theme) -> Element<'a, Message> {
        match self.source {
            Source::Sent(text) => sent(text),
            Source::Item(item) => {
                markdown::item(&Viewer::new(theme.clone()), settings(), item)._boxed()
            }
        }
    }

    fn widget(&mut self, theme: &Theme) -> &mut Element<'a, Message> {
        if self.widget.get().is_none() {
            let _ = self.widget.set(self.make(theme));
        }
        self.widget.get_mut().unwrap_or_else(|| unreachable!())
    }
}

#[derive(Default)]
struct Known {
    blocks: Vec<(Option<(Made, f32)>, Block)>,
}

const SIDE: f32 = 8.0;
const BAR: f32 = 18.0;

impl Meta for Blocks<'_> {}

impl Widget<Message, Theme, Renderer> for Blocks<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Known>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Known::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fit)
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        let known = tree.state.downcast_mut::<Known>();
        let moved = self
            .parts
            .iter()
            .zip(&known.blocks)
            .any(|(part, (made, _))| {
                made.is_some_and(|(made, _)| {
                    (made.turn, made.item) != (part.made.turn, part.made.item)
                })
            });
        if moved {
            // An earlier answer grew, so later blocks moved on, and take their state along.
            let blocks = std::mem::take(&mut known.blocks).into_iter();
            let mut old: HashMap<_, _> = blocks
                .zip(std::mem::take(&mut tree.children))
                .filter_map(|(block, tree)| {
                    let made = block.0?.0;
                    Some(((made.turn, made.item), (block, tree)))
                })
                .collect();
            for part in &self.parts {
                let (block, child) = old
                    .remove(&(part.made.turn, part.made.item))
                    .unwrap_or_else(|| ((None, Block::default()), tree::Tree::empty()));
                known.blocks.push(block);
                tree.children.push(child);
            }
        }
        known
            .blocks
            .resize_with(self.parts.len(), || (None, Block::default()));
        tree.children
            .resize_with(self.parts.len(), tree::Tree::empty);
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        let full = limits.bounds().width;
        let width = (full - SIDE - BAR).max(0.0);
        let room = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
        let known = tree.state.downcast_mut::<Known>();
        let mut y = 0.0;
        for ((part, child), (made, block)) in self
            .parts
            .iter_mut()
            .zip(&mut tree.children)
            .zip(&mut known.blocks)
        {
            if *made != Some((part.made, width)) {
                *made = Some((part.made, width));
                let widget = part.widget(self.theme);
                child.diff(widget);
                widget.layout(child, renderer, &room);
                let mut look = Look::default();
                let at = Layout::new(child.size);
                let all = Rectangle::with_size(child.size);
                widget.operate(child, at, &all, renderer, &mut look);
                *block = look.0;
            }
            y += part.gap;
            child.translation = Vector::new(SIDE, y);
            y += child.size.height;
        }
        tree.size = Size::new(full, y + 8.0);
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let known = tree.state.downcast_mut::<Known>();
        for ((part, (at, child)), (_, block)) in self
            .parts
            .iter_mut()
            .zip(layout.iter_mut(&mut tree.children))
            .zip(&mut known.blocks)
        {
            block.key = (part.made.turn, part.made.item);
            block.skip = false;
            operation.custom(None, at.bounds(), block);
            if !block.skip {
                let widget = part.widget(self.theme);
                widget.operate(child, at, viewport, renderer, operation);
                let mut look = Look::default();
                widget.operate(child, at, viewport, renderer, &mut look);
                *block = look.0;
            }
        }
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
        let pressed = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(touch::Event::FingerPressed { .. })
        );
        let known = tree.state.downcast_mut::<Known>();
        for ((part, (at, child)), (_, block)) in self
            .parts
            .iter_mut()
            .zip(layout.iter_mut(&mut tree.children))
            .zip(&mut known.blocks)
        {
            if !block.focused && !at.bounds().intersects(viewport) {
                continue;
            }
            let widget = part.widget(self.theme);
            widget.update(child, event, at, cursor, renderer, shell, viewport);
            if pressed {
                let mut look = Look::default();
                widget.operate(child, at, viewport, renderer, &mut look);
                *block = look.0;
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
        for (part, (at, child)) in self.parts.iter().zip(layout.iter(&tree.children)) {
            if at.bounds().expand(4.0).intersects(viewport) {
                let widget = part.widget.get_or_init(|| part.make(self.theme));
                widget.draw(child, renderer, theme, style, at, cursor, viewport);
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
        self.parts
            .iter()
            .zip(layout.iter(&tree.children))
            .filter(|(_, (at, _))| cursor.is_over(at.bounds()))
            .filter_map(|(part, (at, child))| {
                let widget = part.widget.get()?;
                Some(widget.mouse_interaction(child, at, cursor, viewport, renderer))
            })
            .max()
            .unwrap_or_default()
    }
}
