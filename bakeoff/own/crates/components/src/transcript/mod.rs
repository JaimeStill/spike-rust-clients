//! A conversation: messages, answers that grow, and one selection across all of them.

mod describe;
mod messages;
mod shaped;

use crate::Kit;
use crate::button::{is_press, paint_ring};
use crate::field::scrolled;
use messages::{Found, Messages, Spot};
use own_tree::widget::{
    AccessAction, AccessCtx, AccessEvent, Axis, ChildrenIds, ComposeCtx, CursorIcon, EventCtx, Key,
    KeyState, LayoutCtx, LenReq, Length, MeasureCtx, NamedKey, Node, NodeId, PaintCtx, Painter,
    Point, PointerButton, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, Rect, RegisterCtx,
    Role, RoundedRect, Size, TextEvent, Update, UpdateCtx, Vec2, Widget, WidgetId, WidgetMut,
    WidgetPod, is_command,
};

const WIDEST: f64 = 720.0;
const MARGIN: f64 = 16.0;
const LINE: f64 = 60.0;
const BAR: f64 = 12.0;

/// Who a message is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker {
    /// The person. Their text shows as they typed it.
    Person,
    /// The answer, in Markdown.
    Answer,
    /// The reason there is no answer.
    Refusal,
}

/// A link in an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Link {
    /// Its words.
    text: String,
    /// What it leads to.
    target: String,
    /// Where it stands in its message.
    source: usize,
}

/// What the person did in a [`Transcript`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Reached the end, which then stays in view as answers grow, or left it by scrolling up or
    /// selecting.
    AtEnd(bool),
    /// Followed a link to its target.
    Opened(String),
}

struct Entry {
    pod: WidgetPod<Anchor>,
    message: usize,
    block: usize,
    link: Link,
    rects: Vec<Rect>,
}

/// What a selection moves by.
#[derive(Clone, Copy)]
struct Selection {
    /// What was pressed first: a place, a word, or a text.
    anchor: (Spot, Spot),
    focus: (Spot, Spot),
    presses: u8,
}

impl Selection {
    fn range(&self) -> (Spot, Spot) {
        (
            self.anchor.0.min(self.focus.0),
            self.anchor.1.max(self.focus.1),
        )
    }
}

#[derive(Clone, Copy)]
enum Drag {
    /// Selecting, with the pointer last here in the window.
    Select(Point),
    /// Moving the scroll bar, held this far below its top.
    Bar(f64),
}

/// Messages one under another, as tall as their container and scrolled within it.
pub struct Transcript {
    kit: Kit,
    name: String,
    messages: Messages,
    links: Vec<Entry>,
    size: Size,
    left: f64,
    scroll: f64,
    follows: bool,
    reported: bool,
    selection: Option<Selection>,
    drag: Option<Drag>,
    pressed_link: Option<WidgetId>,
    focused_link: Option<WidgetId>,
    nodes: describe::Nodes,
}

impl Transcript {
    /// An empty conversation, named for accessibility tools.
    pub fn new(kit: &Kit, name: &str) -> Self {
        Self {
            kit: kit.clone(),
            name: name.to_owned(),
            messages: Messages::new(kit),
            links: Vec::new(),
            size: Size::ZERO,
            left: 0.0,
            scroll: 0.0,
            follows: true,
            reported: true,
            selection: None,
            drag: None,
            pressed_link: None,
            focused_link: None,
            nodes: describe::Nodes::default(),
        }
    }

    /// Adds a message, and returns its number.
    pub fn add(this: &mut WidgetMut<'_, Self>, speaker: Speaker, text: &str) -> usize {
        this.widget.messages.add(speaker);
        let message = this.widget.messages.all.len() - 1;
        Self::push(this, message, text);
        message
    }

    /// Adds more text to a message.
    pub fn push(this: &mut WidgetMut<'_, Self>, message: usize, text: &str) {
        let transcript = &mut *this.widget;
        let held = transcript.held().filter(|held| *held > message);
        let top = |messages: &Messages| held.map_or(0.0, |held| messages.all[held].top);
        let before = top(&transcript.messages);
        let from = transcript.messages.push(message, text);
        transcript.scroll += top(&transcript.messages) - before;
        transcript.nodes.changed(message, from);
        let found = transcript.messages.all[message].links(from);
        let first = transcript
            .links
            .partition_point(|link| (link.message, link.block) < (message, from));
        let last = transcript
            .links
            .partition_point(|link| link.message <= message);
        // A link that was there before keeps its widget, and with it the focus.
        let mut old: Vec<Entry> = transcript.links.drain(first..last).collect();
        let mut new = Vec::new();
        for messages::Reference { link, block, rects } in found {
            let same = old
                .iter()
                .position(|entry| entry.link.source == link.source && entry.link == link);
            new.push(match same {
                Some(index) => Entry {
                    block,
                    rects,
                    ..old.swap_remove(index)
                },
                None => {
                    this.ctx.children_changed();
                    Entry {
                        pod: Anchor {
                            link: link.clone(),
                            transcript: None,
                        }
                        .prepare()
                        .to_pod(),
                        message,
                        block,
                        link,
                        rects,
                    }
                }
            });
        }
        transcript.links.splice(first..first, new);
        for entry in old {
            this.ctx.remove_child(entry.pod);
        }
        this.ctx.request_layout();
    }

    /// Scrolls to the end, and keeps it in view.
    pub fn follow(this: &mut WidgetMut<'_, Self>) {
        this.widget.follows = true;
        this.ctx.request_layout();
    }

    /// Scrolls to the start.
    pub fn show_start(this: &mut WidgetMut<'_, Self>) {
        this.widget.scroll = 0.0;
        this.widget.follows = false;
        this.ctx.request_layout();
    }

    /// Describes everything anew, for an accessibility tool that has just attached. The tree asks
    /// every widget then, but doesn't say that it is the first time.
    pub fn describe_anew(this: &mut WidgetMut<'_, Self>) {
        this.widget.nodes = describe::Nodes::default();
        this.ctx.request_accessibility_update();
    }

    /// The selected text.
    pub fn selected(&self) -> Option<String> {
        let text = self.messages.copy(self.selected_range()?);
        (!text.is_empty()).then_some(text)
    }

    /// How far it is scrolled, in logical units.
    pub fn scroll(&self) -> f64 {
        self.scroll
    }

    /// The end's distance from the bottom of the view.
    fn furthest(&self) -> f64 {
        (self.messages.height() + 2.0 * MARGIN - self.size.height).max(0.0)
    }

    fn selected_range(&self) -> Option<(Found, Found)> {
        let (start, end) = self.selection.as_ref()?.range();
        Some((self.messages.find(start)?, self.messages.find(end)?))
    }

    /// Where the messages' column starts in the view.
    fn origin(&self) -> Point {
        Point::new(self.left, MARGIN - self.scroll.round())
    }

    fn scroll_to(&mut self, scroll: f64) {
        self.scroll = scroll.clamp(0.0, self.furthest());
        self.follows = self.scroll >= self.furthest() - 1.0 && self.drag.is_none();
    }

    /// Scrolls as the person asked, and shows it.
    fn scroll_by(&mut self, ctx: &mut EventCtx<'_>, distance: f64) {
        let before = self.scroll;
        self.scroll_to(before + distance);
        if before != self.scroll {
            ctx.request_compose();
            ctx.request_render();
            ctx.set_handled();
        }
        self.report(|reading| ctx.submit_action::<Reading>(reading));
    }

    fn report(&mut self, send: impl FnOnce(Reading)) {
        if self.follows != self.reported {
            self.reported = self.follows;
            send(Reading::AtEnd(self.follows));
        }
    }

    /// The scroll bar's thumb, where there is more than fits.
    fn thumb(&self) -> Option<Rect> {
        let (furthest, height) = (self.furthest(), self.size.height);
        if furthest <= 0.0 {
            return None;
        }
        let length = (height * height / (height + furthest)).clamp(28.0_f64.min(height), height);
        let top = (height - length) * self.scroll / furthest;
        let right = self.size.width - 2.0;
        Some(Rect::new(right - 7.0, top, right, top + length))
    }

    fn link_at(&self, point: Point) -> Option<&Entry> {
        let local = point - self.origin().to_vec2();
        self.links.iter().find(|entry| {
            let local = local - Vec2::new(0.0, self.messages.all[entry.message].top);
            entry.rects.iter().any(|rect| rect.contains(local))
        })
    }

    /// Takes the selection's end to the pointer.
    fn extend(&mut self, point: Point) {
        let local = point - self.origin().to_vec2();
        if let Some(selection) = &mut self.selection
            && let Some(focus) = self.messages.around(local, selection.presses)
        {
            selection.focus = focus;
        }
    }

    fn press(&mut self, ctx: &mut EventCtx<'_>, point: Point, presses: u8, extend: bool) {
        if let Some(thumb) = self.thumb().filter(|_| point.x >= self.size.width - BAR) {
            let grip = if (thumb.y0..thumb.y1).contains(&point.y) {
                point.y - thumb.y0
            } else {
                thumb.height() / 2.0
            };
            self.drag = Some(Drag::Bar(grip));
            self.drag_to(ctx, point);
            return;
        }
        self.drag = Some(Drag::Select(point));
        self.follows = false;
        self.pressed_link = self.link_at(point).map(|entry| entry.pod.id());
        if extend && self.selection.is_some() {
            self.extend(point);
            return;
        }
        let presses = (presses.max(1) - 1) % 3 + 1;
        let local = point - self.origin().to_vec2();
        self.selection = self.messages.around(local, presses).map(|found| Selection {
            anchor: found,
            focus: found,
            presses,
        });
    }

    fn drag_to(&mut self, ctx: &mut EventCtx<'_>, point: Point) {
        match self.drag {
            Some(Drag::Select(_)) => {
                self.drag = Some(Drag::Select(point));
                self.extend(point);
                if self.overshoot(point) != 0.0 {
                    ctx.request_anim_frame();
                }
            }
            Some(Drag::Bar(grip)) => {
                let track = self.size.height - self.thumb().map_or(0.0, |thumb| thumb.height());
                let part = (point.y - grip) / track.max(1.0);
                self.scroll_to(part * self.furthest());
            }
            None => {}
        }
    }

    /// The message that stays where it is while one above it grows: the one under a drag, or else the
    /// first in view.
    fn held(&self) -> Option<usize> {
        if let (Some(Drag::Select(_)), Some((start, _))) = (&self.drag, self.selected_range()) {
            return Some(start.message);
        }
        let first = self.messages.visible(self.scroll - MARGIN, f64::INFINITY);
        first.map(|(message, _)| message).next()
    }

    /// Where a link is from the top of the conversation.
    fn link_rect(&self, link: WidgetId) -> Option<Rect> {
        let entry = self.links.iter().find(|entry| entry.pod.id() == link)?;
        let top = self.messages.all[entry.message].top + MARGIN;
        Some(union(&entry.rects) + Vec2::new(0.0, top))
    }

    /// Scrolls no further than it takes to show a link.
    fn show_link(&mut self, link: WidgetId) {
        if let Some(rect) = self.link_rect(link) {
            let least = rect.y1 + MARGIN - self.size.height;
            self.scroll_to(self.scroll.clamp(least.min(rect.y0), rect.y0 - MARGIN));
        }
    }

    /// How far a point is above the view, as a negative number, or below it.
    fn overshoot(&self, point: Point) -> f64 {
        point.y.min(0.0) + (point.y - self.size.height).max(0.0)
    }

    /// Brings a link into view once it has the focus.
    fn reveal(this: &mut WidgetMut<'_, Self>, link: WidgetId, focused: bool) {
        let transcript = &mut *this.widget;
        if focused {
            transcript.focused_link = Some(link);
            transcript.show_link(link);
        } else if transcript.focused_link == Some(link) {
            transcript.focused_link = None;
        }
        this.ctx.request_layout();
        this.ctx.request_render();
    }
}

fn union(rects: &[Rect]) -> Rect {
    let mut rects = rects.iter().copied();
    let first = rects.next().unwrap_or_default();
    rects.fold(first, |all, rect| all.union(rect))
}

impl Widget for Transcript {
    type Action = Reading;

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
                let point = ctx.local_position(press.state.position);
                let extend = press.state.modifiers.shift();
                self.press(ctx, point, press.state.count, extend);
            }
            PointerEvent::Move(moved) if self.drag.is_some() => {
                self.drag_to(ctx, ctx.local_position(moved.current.position));
            }
            PointerEvent::Up(release) if self.drag.is_some() => {
                let point = ctx.local_position(release.state.position);
                self.drag_to(ctx, point);
                self.drag = None;
                let link = self.pressed_link.take();
                let still = self.selection.is_some_and(|selection| {
                    let (start, end) = selection.range();
                    start == end
                });
                if let Some(entry) = self.link_at(point).filter(|_| still)
                    && link == Some(entry.pod.id())
                {
                    ctx.submit_action::<Reading>(Reading::Opened(entry.link.target.clone()));
                }
                self.scroll_to(self.scroll);
            }
            PointerEvent::Cancel(_) if self.drag.is_some() => {
                self.drag = None;
                self.scroll_to(self.scroll);
            }
            PointerEvent::Scroll(scroll) => {
                let distance = scrolled(&scroll.delta, &scroll.state, self.size.height);
                self.scroll_by(ctx, -distance);
                if let Some(Drag::Select(point)) = self.drag {
                    self.extend(point);
                }
                return;
            }
            _ => return,
        }
        self.report(|reading| ctx.submit_action::<Reading>(reading));
        ctx.request_compose();
        ctx.request_render();
        ctx.set_handled();
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, passed: u64) {
        let Some(Drag::Select(point)) = self.drag else {
            return;
        };
        let overshoot = self.overshoot(point);
        // The further out the pointer, the faster, but never so fast that nobody could stop.
        let speed = (overshoot * 12.0).clamp(-1800.0, 1800.0);
        let before = self.scroll;
        self.scroll_to(before + speed * (passed as f64 / 1e9).min(0.1));
        self.extend(point);
        if overshoot != 0.0 && (before != self.scroll || passed == 0) {
            ctx.request_anim_frame();
        }
        ctx.request_compose();
        ctx.request_render();
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let TextEvent::Keyboard(key) = event else {
            return;
        };
        if key.state != KeyState::Down {
            return;
        }
        if is_command(key, "c") {
            if let Some(text) = self.selected() {
                ctx.set_clipboard(text);
            }
            ctx.set_handled();
            return;
        }
        if is_command(key, "a") {
            self.selection = self.messages.ends().map(|(start, end)| Selection {
                anchor: (start, start),
                focus: (end, end),
                presses: 1,
            });
            ctx.request_render();
            ctx.set_handled();
            return;
        }
        let page = (self.size.height - LINE).max(LINE);
        let distance = match &key.key {
            Key::Named(NamedKey::ArrowUp) => -LINE,
            Key::Named(NamedKey::ArrowDown) => LINE,
            Key::Named(NamedKey::PageUp) => -page,
            Key::Named(NamedKey::PageDown) => page,
            Key::Named(NamedKey::Home) => f64::NEG_INFINITY,
            Key::Named(NamedKey::End) => f64::INFINITY,
            _ => return,
        };
        self.scroll_by(ctx, distance);
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::FocusChanged(_) = event {
            ctx.request_render();
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, point: Point) -> CursorIcon {
        let point = ctx.to_local(point);
        if point.x >= self.size.width - BAR && self.thumb().is_some() {
            CursorIcon::Default
        } else if self.link_at(point).is_some() {
            CursorIcon::Pointer
        } else {
            CursorIcon::Text
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for entry in &mut self.links {
            ctx.register_child(&mut entry.pod);
        }
    }

    fn measure(
        &mut self,
        _: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        _: Axis,
        request: LenReq,
        _: Option<Length>,
    ) -> Length {
        match request {
            LenReq::FitContent(space) => space,
            LenReq::MinContent | LenReq::MaxContent => Length::px(240.0),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        let width = (size.width - 2.0 * MARGIN).clamp(1.0, WIDEST);
        let shown_link = self.focused_link.filter(|link| {
            let rect = self.link_rect(*link).filter(|_| size != self.size);
            let view = self.scroll..self.scroll + self.size.height;
            rect.is_some_and(|rect| view.contains(&rect.center().y))
        });
        self.left = ((size.width - width) / 2.0).round();
        if width != self.messages.width {
            // What was at the top of the view stays there.
            let top = self.scroll - MARGIN;
            let at = self.messages.visible(top, f64::INFINITY).next();
            let y = |messages: &Messages, (message, block): (usize, usize)| {
                let message = &messages.all[message];
                message.top + message.tops[block]
            };
            let before = at.map(|at| y(&self.messages, at));
            self.messages.wrap(width);
            if let (Some(at), Some(before)) = (at, before) {
                self.scroll += y(&self.messages, at) - before;
            }
            self.nodes.changed(0, 0);
            let mut links = self.links.iter_mut();
            for message in &self.messages.all {
                for found in message.links(0) {
                    if let Some(entry) = links.next() {
                        entry.rects = found.rects;
                    }
                }
            }
        }
        self.size = size;
        let scroll = if self.follows {
            self.furthest()
        } else {
            self.scroll
        };
        self.scroll = scroll.clamp(0.0, self.furthest());
        if self.drag.is_none() {
            self.follows |= self.furthest() == 0.0;
        }
        if let Some(link) = shown_link {
            self.show_link(link);
        }
        self.report(|reading| ctx.submit_action::<Reading>(reading));
        for entry in &mut self.links {
            let rect = union(&entry.rects);
            let top = self.messages.all[entry.message].top + MARGIN;
            ctx.run_layout(&mut entry.pod, rect.size());
            let origin = rect.origin() + Vec2::new(self.left, top);
            ctx.place_child(&mut entry.pod, origin);
        }
        ctx.set_clip_path(size.to_rect());
    }

    fn compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        let scroll = Vec2::new(0.0, -self.scroll.round());
        for entry in &mut self.links {
            ctx.set_child_scroll_translation(&mut entry.pod, scroll);
        }
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let theme = self.kit.theme();
        let origin = self.origin();
        let (top, bottom) = (-origin.y, self.size.height - origin.y);
        let range = self.selected_range().filter(|(start, end)| start != end);
        for (index, block) in self.messages.visible(top, bottom) {
            let message = &self.messages.all[index];
            let origin = origin + Vec2::new(0.0, message.top);
            if block == 0 && message.speaker == Speaker::Person {
                let card = Size::new(self.messages.width, message.height);
                let card = RoundedRect::from_origin_size(origin, card, 8.0);
                painter.fill(card, theme.raised).draw();
            }
            let at = origin + message.origin(block).to_vec2();
            let source = &message.document.blocks()[block];
            message.blocks[block].paint(painter, &theme, at, source, |text| {
                let part = self.messages.part(range?, (index, block, text))?;
                (!part.is_empty()).then_some(part)
            });
        }
        let focus = ctx.focus_target_id();
        if let Some(entry) = self
            .links
            .iter()
            .find(|entry| Some(entry.pod.id()) == focus)
        {
            let top = self.messages.all[entry.message].top;
            for rect in &entry.rects {
                let rect = *rect + origin.to_vec2() + Vec2::new(0.0, top);
                paint_ring(painter, &theme, rect.inflate(0.0, -2.0), 2.0);
            }
        }
        if let Some(thumb) = self.thumb() {
            painter
                .fill(RoundedRect::from_rect(thumb, 3.5), theme.edge)
                .draw();
        }
        if ctx.is_focus_target() {
            let inside = self.size.to_rect().inset(-3.0);
            paint_ring(painter, &theme, inside, 4.0);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Log
    }

    fn accessibility(&mut self, ctx: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.name.clone());
        let column = self.nodes.describe(ctx, &self.messages, self.origin());
        let mut children: Vec<NodeId> = vec![column];
        children.extend(node.children());
        node.set_children(children);
    }

    fn children_ids(&self) -> ChildrenIds {
        self.links.iter().map(|entry| entry.pod.id()).collect()
    }
}

/// The part of a link that takes the keyboard. The transcript paints it, and answers the pointer.
struct Anchor {
    link: Link,
    transcript: Option<WidgetId>,
}

impl Widget for Anchor {
    type Action = Reading;

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if is_press(event) {
            ctx.submit_action::<Reading>(Reading::Opened(self.link.target.clone()));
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
            ctx.submit_action::<Reading>(Reading::Opened(self.link.target.clone()));
            ctx.set_handled();
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                let parent = ctx.nearest_ancestor::<Transcript>();
                self.transcript = parent.map(|(_, id)| id);
            }
            Update::FocusChanged(focused) => {
                let (link, focused) = (ctx.widget_id(), *focused);
                if let Some(transcript) = self.transcript {
                    ctx.mutate_later(transcript, move |mut transcript| {
                        Transcript::reveal(&mut transcript.downcast(), link, focused);
                    });
                }
            }
            _ => {}
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, _: &mut RegisterCtx<'_>) {}

    fn measure(
        &mut self,
        _: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        _: Axis,
        _: LenReq,
        _: Option<Length>,
    ) -> Length {
        Length::ZERO
    }

    fn layout(&mut self, _: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, _: Size) {}

    fn paint(&mut self, _: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, _: &mut Painter<'_>) {}

    fn accessibility_role(&self) -> Role {
        Role::Link
    }

    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.link.text.clone());
        node.add_action(AccessAction::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
