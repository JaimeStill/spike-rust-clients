//! A field to type in.

use crate::Kit;
use crate::button::{leave_room_for_ring, paint_ring};
use crate::theme::{QUIET, TEXT, Theme};
use own_text::{Editor, Line, Paragraph, Step, Style};
use own_tree::widget::{
    AccessAction, AccessCtx, AccessData, AccessEvent, Axis, ChildrenIds, CursorIcon, EventCtx, Ime,
    Key, KeyState, KeyboardEvent, LayoutCtx, LenReq, Length, MeasureCtx, NamedKey, Node, NodeId,
    PaintCtx, Painter, Point, PointerButton, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx,
    Rect, RegisterCtx, Role, RoundedRect, Size, Stroke, TextEvent, TextPosition, TextSelection,
    TimerKey, Update, UpdateCtx, Vec2, Widget, WidgetMut, is_command,
};
use std::time::Duration;

const PADDING: Vec2 = Vec2::new(12.0, 9.0);
const ROUNDING: f64 = 6.0;
const BLINK: Duration = Duration::from_millis(530);
/// A line of a text run in the accessibility tree may hold no more letters than a byte counts.
const LONGEST_LETTER: usize = u8::MAX as usize;

/// The person pressed Enter in a [`Field`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Submitted;

/// Text that a person types, on as many lines as it needs. Enter submits it.
pub struct Field {
    kit: Kit,
    name: String,
    hint: Paragraph,
    editor: Editor,
    /// Whether Shift+Enter starts a new line.
    breaks: bool,
    /// The most lines it shows at once.
    tallest: f64,
    scroll: f64,
    size: Size,
    blinked_off: bool,
    blink: TimerKey,
    lines: Vec<NodeId>,
}

impl Field {
    /// A field of one paragraph, named for accessibility tools, that starts with `text`.
    pub fn new(kit: &Kit, name: &str, text: &str) -> Self {
        Self::build(kit, name, text, "", false)
    }

    /// A field for several paragraphs, which shows `hint` while it is empty.
    pub fn message(kit: &Kit, name: &str, hint: &str) -> Self {
        Self::build(kit, name, "", hint, true)
    }

    fn build(kit: &Kit, name: &str, text: &str, hint: &str, breaks: bool) -> Self {
        let mut fonts = kit.fonts();
        let hint = Paragraph::new(&mut fonts, hint, &Style::new(15.0, QUIET), &[]);
        let style = Style::new(15.0, TEXT);
        let editor = Editor::new(&mut fonts, text, &style);
        drop(fonts);
        Self {
            kit: kit.clone(),
            name: name.to_owned(),
            hint,
            editor,
            breaks,
            tallest: (f64::from(style.size * style.leading).round() * 8.0).ceil(),
            scroll: 0.0,
            size: Size::ZERO,
            blinked_off: false,
            blink: TimerKey::new(0),
            lines: Vec::new(),
        }
    }

    /// The text as it looks, with what is still being composed.
    pub fn text(&self) -> String {
        self.editor.shown().to_owned()
    }

    /// Replaces the text.
    pub fn set_text(this: &mut WidgetMut<'_, Self>, text: &str) {
        let field = &mut *this.widget;
        field.editor.set_text(&mut field.kit.fonts(), text);
        this.ctx.request_layout();
    }

    fn inner(&self) -> Size {
        Size::new(
            (self.size.width - 2.0 * PADDING.x).max(0.0),
            (self.size.height - 2.0 * PADDING.y).max(0.0),
        )
    }

    fn set_scroll(&mut self, scroll: f64) {
        let furthest = (self.editor.height() - self.inner().height).max(0.0);
        self.scroll = scroll.clamp(0.0, furthest);
    }

    fn show_caret(&mut self) {
        if let Some(caret) = self.editor.caret() {
            let bottom = caret.y1 - self.inner().height;
            self.set_scroll(self.scroll.clamp(bottom.min(caret.y0), caret.y0));
        }
    }

    fn local(&self, ctx: &EventCtx<'_>, event: &own_tree::widget::PointerState) -> Point {
        ctx.local_position(event.position) - PADDING + Vec2::new(0.0, self.scroll)
    }

    /// Shows the outcome of an edit or a move.
    fn edited(&mut self, ctx: &mut EventCtx<'_>) {
        let width = self.inner().width;
        self.editor.wrap(&mut self.kit.fonts(), width);
        self.show_caret();
        self.blinked_off = false;
        if self.kit.blinks() {
            ctx.set_timer(self.blink, BLINK);
        }
        ctx.request_layout();
        ctx.request_render();
        ctx.set_handled();
    }

    /// Does what a key asks. Returns whether it asked anything.
    fn key(&mut self, ctx: &mut EventCtx<'_>, key: &KeyboardEvent) -> bool {
        let held = key.modifiers;
        let mac = cfg!(target_os = "macos");
        let by_word = if mac { held.alt() } else { held.ctrl() };
        let extend = held.shift();
        let fonts = &mut self.kit.fonts();
        if is_command(key, "a") {
            self.editor.select_all(fonts);
            return true;
        }
        if is_command(key, "c") || is_command(key, "x") {
            let Some(text) = self.editor.selected() else {
                return false;
            };
            ctx.set_clipboard(text.to_owned());
            if is_command(key, "x") {
                self.editor.erase(fonts, true, false);
            }
            return true;
        }
        let step = match &key.key {
            Key::Named(NamedKey::Enter) => {
                let plain = !(held.ctrl() || held.alt() || held.meta());
                if extend && plain && self.breaks {
                    self.editor.insert(fonts, "\n");
                } else if plain && !extend && !key.repeat {
                    ctx.submit_action::<Submitted>(Submitted);
                }
                return true;
            }
            Key::Named(NamedKey::Backspace) => {
                self.editor.erase(fonts, true, by_word);
                return true;
            }
            Key::Named(NamedKey::Delete) => {
                self.editor.erase(fonts, false, by_word);
                return true;
            }
            // Control and Alt together are how some keyboards type a letter.
            Key::Character(text) if held.ctrl() == held.alt() && !held.meta() => {
                self.editor.insert(fonts, text);
                return true;
            }
            Key::Named(NamedKey::ArrowLeft) if mac && held.meta() => Step::LineStart,
            Key::Named(NamedKey::ArrowRight) if mac && held.meta() => Step::LineEnd,
            Key::Named(NamedKey::ArrowUp) if mac && held.meta() => Step::Start,
            Key::Named(NamedKey::ArrowDown) if mac && held.meta() => Step::End,
            Key::Named(NamedKey::ArrowLeft) if by_word => Step::WordLeft,
            Key::Named(NamedKey::ArrowRight) if by_word => Step::WordRight,
            Key::Named(NamedKey::Home) if by_word => Step::Start,
            Key::Named(NamedKey::End) if by_word => Step::End,
            Key::Named(NamedKey::ArrowLeft) => Step::Left,
            Key::Named(NamedKey::ArrowRight) => Step::Right,
            Key::Named(NamedKey::ArrowUp) => Step::Up,
            Key::Named(NamedKey::ArrowDown) => Step::Down,
            Key::Named(NamedKey::Home) => Step::LineStart,
            Key::Named(NamedKey::End) => Step::LineEnd,
            _ => return false,
        };
        self.editor.step(fonts, step, extend);
        true
    }

    /// Pasted text, as this field takes it.
    fn fit(&self, text: &str) -> String {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.breaks {
            text
        } else {
            text.trim_end_matches('\n').replace('\n', " ")
        }
    }

    fn type_text(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        self.editor.insert(&mut self.kit.fonts(), text);
        self.edited(ctx);
    }
}

impl Widget for Field {
    type Action = Submitted;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            // The text under composition is the input method's to change.
            PointerEvent::Down(_) if self.editor.is_composing() => return,
            PointerEvent::Down(press) if press.button == Some(PointerButton::Primary) => {
                ctx.request_focus();
                ctx.capture_pointer();
                let point = self.local(ctx, &press.state);
                let (count, extend) = (press.state.count, press.state.modifiers.shift());
                let fonts = &mut self.kit.fonts();
                self.editor.press(fonts, point, count, extend);
            }
            PointerEvent::Move(moved) if ctx.is_active() => {
                let point = self.local(ctx, &moved.current);
                self.editor.drag(&mut self.kit.fonts(), point);
            }
            PointerEvent::Scroll(scroll) => {
                let before = self.scroll;
                self.set_scroll(before - scrolled(&scroll.delta, &scroll.state, self.size.height));
                if before != self.scroll {
                    ctx.request_render();
                    ctx.set_handled();
                }
                return;
            }
            _ => return,
        }
        self.edited(ctx);
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        match event {
            TextEvent::Keyboard(key) if key.state == KeyState::Down => {
                // The input method answers the keys while it composes.
                if !self.editor.is_composing() && self.key(ctx, key) {
                    self.edited(ctx);
                }
            }
            TextEvent::Ime(Ime::Preedit(text, cursor)) => {
                if !text.is_empty() || self.editor.is_composing() {
                    self.editor.compose(&mut self.kit.fonts(), text, *cursor);
                    self.edited(ctx);
                }
            }
            TextEvent::Ime(Ime::Commit(text)) => {
                self.editor.compose(&mut self.kit.fonts(), "", None);
                let text = self.fit(text);
                self.type_text(ctx, &text);
            }
            // The keyboard is leaving. What the person typed stays, as it looks.
            TextEvent::Ime(Ime::Disabled) => {
                self.editor.accept(&mut self.kit.fonts());
                self.edited(ctx);
            }
            TextEvent::ClipboardPaste(text) if !self.editor.is_composing() => {
                let text = self.fit(text);
                self.type_text(ctx, &text);
            }
            _ => {}
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if let (AccessAction::SetValue, Some(AccessData::Value(text))) = (event.action, &event.data)
        {
            self.editor.select_all(&mut self.kit.fonts());
            let text = self.fit(text);
            self.type_text(ctx, &text);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::FocusChanged(focused) => {
                self.blinked_off = false;
                if *focused && self.kit.blinks() {
                    ctx.set_timer(self.blink, BLINK);
                }
                ctx.request_render();
            }
            Update::TimerFired(key) if *key == self.blink && ctx.is_focus_target() => {
                self.blinked_off = !self.blinked_off;
                ctx.set_timer(self.blink, BLINK);
                ctx.request_paint_only();
            }
            _ => {}
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accepts_text_input(&self) -> bool {
        true
    }

    fn get_cursor(&self, _: &QueryCtx<'_>, _: Point) -> CursorIcon {
        CursorIcon::Text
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
        match (axis, request) {
            (Axis::Horizontal, LenReq::FitContent(space)) => space,
            (Axis::Horizontal, _) => Length::px(240.0),
            (Axis::Vertical, _) => {
                let width = cross.map_or(240.0, Length::get) - 2.0 * PADDING.x;
                self.editor.wrap(&mut self.kit.fonts(), width);
                let height = self.editor.height().min(self.tallest);
                Length::px((height + 2.0 * PADDING.y).ceil())
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        self.size = size;
        let width = self.inner().width;
        self.editor.wrap(&mut self.kit.fonts(), width);
        self.hint.wrap(width);
        self.show_caret();
        if let Some(caret) = self.editor.caret() {
            ctx.set_ime_area(caret + PADDING - Vec2::new(0.0, self.scroll));
        }
        leave_room_for_ring(ctx);
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let theme = self.kit.theme();
        let rect = ctx.border_box();
        let focused = ctx.is_focus_target();
        painter
            .fill(RoundedRect::from_rect(rect, ROUNDING), theme.page)
            .draw();
        let edge = RoundedRect::from_rect(rect.inset(-0.5), ROUNDING);
        painter.stroke(edge, &Stroke::new(1.0), theme.edge).draw();
        if focused {
            paint_ring(painter, &theme, rect, ROUNDING);
        }
        painter.push_fill_clip(rect.inset(-1.0));
        let origin = PADDING.to_point() - Vec2::new(0.0, self.scroll);
        if self.editor.shown().is_empty() {
            self.hint.paint(painter, origin, &|ink| theme.ink(ink));
        }
        self.editor.paint(painter, origin, &|ink| theme.ink(ink));
        if focused {
            let rects = self.editor.highlight();
            paint_selected(painter, &theme, &rects, origin, |painter, color| {
                self.editor.paint(painter, origin, &|_| color);
            });
        }
        if focused
            && !self.blinked_off
            && let Some(caret) = self.editor.caret()
        {
            painter.fill_rect(caret + origin.to_vec2(), theme.accent);
        }
        painter.pop_clip();
    }

    fn accessibility_role(&self) -> Role {
        if self.breaks {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        }
    }

    fn accessibility(&mut self, ctx: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.name.clone());
        node.add_action(AccessAction::SetValue);
        let lines = self.editor.lines();
        while self.lines.len() < lines.len() {
            self.lines.push(AccessCtx::next_node_id());
        }
        let text = self.editor.shown();
        let offset = PADDING - Vec2::new(0.0, self.scroll);
        for (line, id) in lines.iter().zip(&self.lines) {
            let run = text_run(text, line, offset);
            ctx.tree_update().nodes.push((*id, run));
            node.push_child(*id);
        }
        let position = |offset: usize| {
            let index = lines
                .iter()
                .rposition(|line| line.range.start <= offset)
                .unwrap_or(0);
            let line = lines.get(index)?;
            let letters = line.clusters.iter();
            Some(TextPosition {
                node: self.lines[index],
                character_index: letters.filter(|(range, _)| range.start < offset).count(),
            })
        };
        let (anchor, focus) = self.editor.selection();
        if let (Some(anchor), Some(focus)) = (position(anchor), position(focus)) {
            node.set_text_selection(TextSelection { anchor, focus });
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// A line of text as accessibility tools read it.
fn text_run(text: &str, line: &Line, offset: Vec2) -> Node {
    let mut run = Node::new(Role::TextRun);
    run.set_value(&text[line.range.clone()]);
    let rect = line.rect + offset;
    run.set_bounds(own_tree::widget::AccessRect::new(
        rect.x0, rect.y0, rect.x1, rect.y1,
    ));
    let letters = || line.clusters.iter();
    let length = |range: &std::ops::Range<usize>| range.len().min(LONGEST_LETTER) as u8;
    run.set_character_lengths(
        letters()
            .map(|(range, _)| length(range))
            .collect::<Vec<_>>(),
    );
    let start = line.rect.x0;
    let positions = letters().map(|(_, rect)| (rect.x0 - start) as f32);
    run.set_character_positions(positions.collect::<Vec<_>>());
    let widths = letters().map(|(_, rect)| rect.width() as f32);
    run.set_character_widths(widths.collect::<Vec<_>>());
    run
}

/// How far a turn of the wheel scrolls, in logical units.
pub(crate) fn scrolled(
    delta: &own_tree::widget::ScrollDelta,
    state: &own_tree::widget::PointerState,
    page: f64,
) -> f64 {
    use own_tree::widget::ScrollDelta::{LineDelta, PageDelta, PixelDelta};
    match delta {
        LineDelta(_, lines) => f64::from(*lines) * 60.0,
        PageDelta(_, pages) => f64::from(*pages) * page,
        PixelDelta(pixels) => pixels.y / state.scale_factor,
    }
}

/// Paints selected text over what was painted before: the color behind it, and the letters again in
/// one color, whatever color they had.
pub(crate) fn paint_selected(
    painter: &mut Painter<'_>,
    theme: &Theme,
    rects: &[Rect],
    origin: Point,
    letters: impl FnOnce(&mut Painter<'_>, peniko::Color),
) {
    let mut shape = kurbo::BezPath::new();
    for rect in rects.iter().filter(|rect| rect.width() > 0.0) {
        let rect = *rect + origin.to_vec2();
        painter.fill_rect(rect, theme.selection);
        shape.extend(kurbo::Shape::path_elements(&rect, 0.1));
    }
    if !shape.is_empty() {
        painter.push_fill_clip(&shape);
        letters(painter, theme.selected());
        painter.pop_clip();
    }
}
