//! A conversation: messages, answers that grow, and one selection across all of them.
//!
//! The selection, its highlight, and what is copied are our own, in [`native_markdown::Selection`].
//! egui's own selection of labels is off.

mod keys;
mod rows;
mod shaped;
mod tree;

use crate::{Theme, button};
use eframe::egui::accesskit::{Action, NodeId};
use eframe::egui::{
    Context, CursorIcon, Event, EventFilter, FocusDirection, Id, Key, Modifiers, PointerButton,
    Pos2, Rect, Sense, Ui, pos2, vec2,
};
use native_markdown::{At, Command, Conversation, Grain, Reference, Scroll, Selection, Speaker};
use rows::Rows;
use std::ops::Range;
use tree::{Place, Tree, link_id};

/// The widest the text gets, and the space beside it where it's narrower.
const WIDEST: f32 = 720.0;
const MARGIN: f32 = 16.0;
/// How wide the scroll bar is, with the space around it.
const BAR: f32 = 12.0;
/// What an arrow key scrolls by.
const STEP: f64 = 60.0;

/// Shows a [`Conversation`], and lets the person read, select, copy, and follow links.
///
/// Where the end is in view, it stays in view as more arrives, until the person scrolls up or selects
/// something.
pub struct Transcript {
    id: Id,
    conversation: Conversation,
    rows: Rows,
    tree: Tree,
    /// The links of each message, and the id of each.
    links: Vec<Vec<(Reference, Id)>>,
    selection: Option<Selection>,
    press: Press,
    /// How far down the scroll bar's handle the pointer holds it.
    held: Option<f32>,
    pointer: Pos2,
    /// The link that had the keyboard in the last pass.
    focused: Option<Id>,
    typing: bool,
    /// The link that is a widget of egui's in this pass.
    widget: Option<Id>,
}

/// The pointer's button.
#[derive(Default)]
struct Press {
    /// Whether it's down, on a press that began here.
    held: bool,
    /// Whether the end was in view when it went down.
    at_end: bool,
    /// The link it went down on.
    link: Option<Id>,
    /// When and where it last went down, and how often in a row.
    last: Option<(f64, Pos2)>,
    count: u32,
}

/// Where everything is on the screen in this pass.
#[derive(Clone, Copy)]
struct View {
    /// What shows the conversation, without the scroll bar.
    rect: Rect,
    /// Where the text starts, and how wide it is.
    left: f32,
    width: f32,
}

impl Transcript {
    /// An empty one. `name` tells it from others in the same window.
    pub fn new(name: &str) -> Self {
        let id = Id::unique(("transcript", name));
        Self {
            id,
            conversation: Conversation::default(),
            rows: Rows::new(Theme::new(false)),
            tree: Tree::new(id),
            links: Vec::new(),
            selection: None,
            press: Press::default(),
            held: None,
            pointer: Pos2::ZERO,
            focused: None,
            typing: false,
            widget: None,
        }
    }

    /// What it shows.
    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    /// The letters that are selected, as they would be copied.
    pub fn selected(&self) -> Option<String> {
        let range = self.selection?.range(&self.conversation)?;
        Some(self.conversation.copy(range))
    }

    /// Starts a message, and returns its number.
    pub fn add(&mut self, speaker: Speaker) -> usize {
        self.links.push(Vec::new());
        let message = self.conversation.add(speaker);
        self.rows.changed(&self.conversation, message, 0);
        message
    }

    /// Adds text to a message.
    ///
    /// # Panics
    ///
    /// If there is no such message.
    pub fn push(&mut self, message: usize, text: &str) {
        let from = self.conversation.push(message, text);
        self.rows.changed(&self.conversation, message, from);
        let links = &mut self.links[message];
        links.truncate(links.partition_point(|(link, _)| link.at.block < from));
        let more = self.conversation.links(message, from).into_iter();
        links.extend(more.map(|link| {
            let id = link_id(self.id, message, link.source);
            (link, id)
        }));
    }

    /// Goes to the end, and stays there as more arrives.
    pub fn follow(&mut self) {
        self.rows.anchor = rows::Anchor::End;
    }

    /// Shows it in all the space there is. Returns what the person asked for, which [`Self::run`] does.
    #[must_use = "nothing the person asks for happens until it is run"]
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) -> Vec<Command> {
        let outer = ui.available_rect_before_wrap();
        ui.advance_cursor_after_rect(outer);
        let bar = outer.with_min_x((outer.right() - BAR).max(outer.left() + 1.0));
        let rect = outer.with_max_x(bar.left());
        let margin = theme.scaled(MARGIN);
        let width = (rect.width() - 2.0 * margin).clamp(1.0, theme.scaled(WIDEST));
        let view = View {
            rect,
            left: (rect.left() + ((rect.width() - width) / 2.0)).round(),
            width: width.floor(),
        };
        let whole = ui.interact(rect, self.id, Sense::click());
        self.settle(ui, theme, view);

        self.tab_stops(ui, theme, view);
        let mut asked = self.requests(ui, theme, view);
        asked.extend(self.events(ui, view));
        self.scroll(ui, view, outer);
        self.drag(ui, view);
        self.settle(ui, theme, view);
        self.bar(ui, theme, bar);
        self.settle(ui, theme, view);
        self.paint(ui, theme, view);

        let keyboard = whole.focused_via();
        if matches!(
            keyboard,
            Some(FocusDirection::Next | FocusDirection::Previous)
        ) {
            button::ring(ui, theme, rect.shrink(4.0));
        }
        self.tell(ui, view);
        if self.rows.measure(ui.ctx(), &self.conversation) {
            ui.ctx().request_repaint();
        }
        asked
    }

    /// Does what was asked for, by a person or by a program. Returns a command that isn't the
    /// conversation's to run: where a link leads is for the rest of the program to know.
    pub fn run(&mut self, ctx: &Context, command: Command) -> Option<Command> {
        ctx.request_repaint();
        let rows = &mut self.rows;
        let page = (rows.view() - STEP).max(STEP);
        match command {
            Command::Copy => self.copy(ctx),
            Command::SelectAll => {
                rows.hold();
                self.selection = Selection::all(&self.conversation);
            }
            Command::ClearSelection => self.selection = None,
            Command::Scroll(Scroll::Start) => rows.scroll_to(0.0),
            Command::Scroll(Scroll::End) => self.follow(),
            Command::Scroll(Scroll::Up) => rows.scroll_by(-STEP),
            Command::Scroll(Scroll::Down) => rows.scroll_by(STEP),
            Command::Scroll(Scroll::PageUp) => rows.scroll_by(-page),
            Command::Scroll(Scroll::PageDown) => rows.scroll_by(page),
            Command::Open(_) => return Some(command),
        }
        None
    }

    /// Follows the wheel, and a finger on the text.
    fn scroll(&mut self, ui: &Ui, view: View, outer: Rect) {
        let mut by = 0.0;
        if ui.rect_contains_pointer(outer) {
            by = ui.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.y));
        }
        by += ui.input(|input| {
            let began = input.pointer.press_origin();
            let ours = input.any_touches() && began.is_some_and(|pos| view.rect.contains(pos));
            if ours && input.pointer.primary_down() {
                input.pointer.delta().y
            } else {
                0.0
            }
        });
        if by != 0.0 {
            self.rows.scroll_by(-f64::from(by));
        }
    }

    /// The scroll bar, for the pointer. The keyboard scrolls the text itself.
    ///
    /// egui's own scroll area takes an offset back that it's given before it has seen how much has
    /// arrived, so the end wouldn't stay in view.
    fn bar(&mut self, ui: &Ui, theme: &Theme, track: Rect) {
        let length = self.rows.length();
        let response = ui.interact(track, self.id.with("bar"), Sense::DRAG);
        if length <= 0.0 {
            return;
        }
        let track = track.shrink2(vec2(2.0, 4.0));
        let share = f64::from(track.height()) / (length + f64::from(track.height()));
        let size =
            (track.height() * share as f32).clamp(28.0_f32.min(track.height()), track.height());
        let travel = track.height() - size;
        let top = |rows: &Rows| track.top() + travel * (rows.offset / length) as f32;
        if response.drag_started()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let pos = ui
                .input(|input| input.pointer.press_origin())
                .unwrap_or(pos);
            let into = pos.y - top(&self.rows);
            // A press beside the handle brings it there.
            self.held = Some(if (0.0..=size).contains(&into) {
                into
            } else {
                size / 2.0
            });
        }
        if !response.dragged() && !response.is_pointer_button_down_on() {
            self.held = None;
        }
        if let (Some(held), Some(pos)) = (self.held, response.interact_pointer_pos()) {
            let along = (pos.y - held - track.top()) / travel.max(1.0);
            self.rows
                .scroll_to(length * f64::from(along.clamp(0.0, 1.0)));
            self.rows.place_view();
        }
        let handle = Rect::from_min_size(
            pos2(track.left(), top(&self.rows)),
            vec2(track.width(), size),
        );
        let color = if self.held.is_some() || response.hovered() {
            theme.colors.text
        } else {
            theme.colors.border
        };
        ui.painter().rect_filled(handle, 4.0, color);
    }

    fn settle(&mut self, ui: &Ui, theme: &Theme, view: View) {
        let height = view.rect.height();
        self.rows
            .settle(ui.ctx(), &self.conversation, theme, view.width, height);
    }

    fn tell(&mut self, ui: &Ui, view: View) {
        let top = f64::from(view.rect.top()) - self.rows.offset;
        let place = Place {
            conversation: &self.conversation,
            width: view.width,
            origin: vec2(view.left, top as f32),
            widget: self.widget,
            focused: ui
                .memory(|memory| memory.focused())
                .filter(|id| self.link(*id).is_some()),
        };
        self.tree.tell(ui.ctx(), &mut self.rows, &place);
    }

    fn link(&self, id: Id) -> Option<&Reference> {
        let mut links = self.links.iter().flatten();
        links.find(|(_, own)| *own == id).map(|(link, _)| link)
    }

    /// Makes every link a stop for Tab, in view or not, and shows the one that has the keyboard.
    fn tab_stops(&mut self, ui: &Ui, theme: &Theme, view: View) {
        let layer = ui.layer_id();
        let before = ui.memory(|memory| memory.focused());
        self.widget = before.filter(|id| self.link(*id).is_some());
        let tab = ui.input(|input| {
            let tab = |event: &Event| {
                matches!(event, Event::Key { key: Key::Tab, pressed: true, modifiers, .. }
                    if modifiers.is_none())
            };
            input.events.iter().any(tab)
        });
        // From the whole, Tab goes to the first link after the selection, or else in view. Those above
        // are a Shift and Tab away.
        if tab && before == Some(self.id) {
            self.enter(ui);
        } else {
            let links = self.links.iter().flatten().map(|(_, id)| *id);
            let focused = self.widget;
            let (first, rest): (Vec<Id>, Vec<Id>) = match focused {
                Some(focused) => {
                    let all: Vec<Id> = links.collect();
                    let at = all.iter().position(|id| *id == focused).unwrap_or(0);
                    (all[..at].to_vec(), all[at + 1..].to_vec())
                }
                None => (links.collect(), Vec::new()),
            };
            let interested = |ids: Vec<Id>| {
                ui.memory_mut(|memory| {
                    for id in ids {
                        memory.interested_in_focus(id, layer);
                    }
                });
            };
            interested(first);
            if let Some(focused) = focused {
                // What has the keyboard must be a widget, or egui takes the keyboard from it.
                let rect = self.link_rects(view, focused);
                let rect = rect.into_iter().reduce(Rect::union);
                let nowhere = Rect::from_min_size(view.rect.min, vec2(1.0, 1.0));
                ui.interact(rect.unwrap_or(nowhere), focused, Sense::click());
                // egui looks for the pointer on widgets of the last pass, and where a press has just
                // made the link one, takes the press for one elsewhere.
                if self.press.held && self.press.link == Some(focused) {
                    ui.memory_mut(|memory| memory.request_focus(focused));
                }
            }
            interested(rest);
        }

        let focused = ui.memory(|memory| memory.focused());
        let link = focused.filter(|id| self.link(*id).is_some());
        if link != self.focused
            && let Some(at) = link.and_then(|id| self.link(id)).cloned()
        {
            if !self.press.held {
                self.reveal(ui, theme, view, &at);
            }
            ui.ctx().request_repaint();
        }
        self.focused = link;
        if let Some(own) = focused.filter(|id| *id == self.id || link.is_some()) {
            let filter = EventFilter {
                tab: false,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(own, filter));
        }
    }

    /// Makes only the links Tab should reach from the whole stops, so that it goes to the first.
    fn enter(&self, ui: &Ui) {
        let selection = self
            .selection
            .and_then(|selection| selection.place(&self.conversation));
        let top = self.rows.all().get(self.rows.shown.start);
        let Some(from) = selection.or(top.map(|row| At {
            message: row.message,
            block: row.block,
            text: 0,
            offset: 0,
        })) else {
            return;
        };
        let layer = ui.layer_id();
        ui.memory_mut(|memory| {
            for (link, id) in self.links.iter().flatten() {
                if link.at >= from {
                    memory.interested_in_focus(*id, layer);
                }
            }
        });
    }

    fn reveal(&mut self, ui: &Ui, theme: &Theme, view: View, link: &Reference) {
        let Some(row) = self.rows.row(link.at.message, link.at.block) else {
            return;
        };
        let block = &self.conversation.messages()[link.at.message].blocks()[link.at.block];
        let part = |shaped: &shaped::Shaped| {
            let rects = shaped.rects(block, link.at.text, &(link.at.offset..link.end));
            rects.into_iter().reduce(Rect::union)
        };
        self.rows.reveal(ui.ctx(), &self.conversation, row, part);
        self.settle(ui, theme, view);
    }

    /// What an accessibility tool asks for. Where the keyboard goes and what is in view are this
    /// component's own.
    fn requests(&mut self, ui: &Ui, theme: &Theme, view: View) -> Vec<Command> {
        let requests: Vec<(Action, NodeId)> = ui.input(|input| {
            let requests = input.events.iter().filter_map(|event| match event {
                Event::AccessKitActionRequest(request) => {
                    Some((request.action, request.target_node))
                }
                _ => None,
            });
            requests.collect()
        });
        let mut asked = Vec::new();
        for (action, node) in requests {
            let mut links = self.links.iter().flatten();
            let link = links.find(|(_, id)| id.accesskit_id() == node).cloned();
            match (action, link) {
                (Action::Click, Some((link, _))) => asked.push(Command::Open(link.target)),
                (Action::Focus, Some((_, id))) => {
                    ui.memory_mut(|memory| memory.request_focus(id));
                    ui.ctx().request_repaint();
                }
                (Action::ScrollIntoView, Some((link, _))) => {
                    self.reveal(ui, theme, view, &link);
                }
                (Action::ScrollIntoView, None) => {
                    if let Some(row) = self.tree.find(&self.rows, node) {
                        self.rows
                            .reveal(ui.ctx(), &self.conversation, row, |_| None);
                        self.settle(ui, theme, view);
                    }
                }
                _ => {}
            }
        }
        asked
    }

    /// The pointer and the keyboard, in the order things happened.
    fn events(&mut self, ui: &Ui, view: View) -> Vec<Command> {
        let events = ui.input(|input| input.events.clone());
        let mut asked = Vec::new();
        for event in events {
            match event {
                Event::PointerMoved(pos) => {
                    self.pointer = pos;
                    if self.press.held {
                        self.extend(view);
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers,
                } => {
                    let ours = ui.ctx().layer_id_at(pos) == Some(ui.layer_id());
                    if ours && view.rect.contains(pos) && !ui.input(|input| input.any_touches()) {
                        self.pointer = pos;
                        self.press(ui, view, modifiers);
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } if self.press.held => {
                    self.pointer = pos;
                    self.extend(view);
                    asked.extend(self.release(view));
                }
                Event::Copy if !ui.ctx().text_edit_focused() => asked.push(Command::Copy),
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    let focused = ui.memory(|memory| memory.focused());
                    let link = focused.and_then(|id| self.link(id));
                    if focused == Some(self.id) || link.is_some() {
                        let command = keys::command(key, modifiers, link);
                        let once = |command: &Command| matches!(command, Command::Open(_));
                        asked.extend(command.filter(|command| !repeat || !once(command)));
                    }
                }
                _ => {}
            }
        }
        // A press that ended where we weren't told.
        if self.press.held && !ui.input(|input| input.pointer.primary_down()) {
            asked.extend(self.release(view));
        }
        let typing = ui.ctx().text_edit_focused();
        if typing && !self.typing {
            // Text is selected there now, and nowhere else.
            asked.push(Command::ClearSelection);
        }
        self.typing = typing;
        asked
    }

    fn copy(&mut self, ctx: &Context) {
        let Some(selection) = self.selection else {
            return;
        };
        if let Some(clicked) = selection.clicked(&self.conversation) {
            // Only clicked: the passage there is meant, and shown as what was copied.
            self.selection = Some(clicked);
        }
        if let Some(text) = self.selected() {
            ctx.copy_text(text);
        }
    }

    fn press(&mut self, ui: &Ui, view: View, modifiers: Modifiers) {
        let now = ui.input(|input| input.time);
        let options = ui.options(|options| options.input_options);
        let (delay, reach) = (options.max_double_click_delay, options.max_click_dist);
        let again = self
            .press
            .last
            .is_some_and(|(time, pos)| now - time <= delay && pos.distance(self.pointer) <= reach);
        let count = if again { self.press.count % 3 + 1 } else { 1 };
        let link = self.link_at(view, self.pointer);
        self.press = Press {
            held: true,
            at_end: self.rows.at_end(),
            link,
            last: Some((now, self.pointer)),
            count,
        };
        ui.memory_mut(|memory| memory.request_focus(link.unwrap_or(self.id)));
        self.rows.hold();
        let grain = match count {
            1 => Grain::Letter,
            2 => Grain::Word,
            _ => Grain::Passage,
        };
        if modifiers.shift && self.selection.is_some() {
            self.extend(view);
        } else if let Some((near, under)) = self.hit(view, self.pointer) {
            self.selection = Selection::new(&self.conversation, near, under, grain);
        }
    }

    fn extend(&mut self, view: View) {
        if let (Some(mut selection), Some((near, under))) =
            (self.selection, self.hit(view, self.pointer))
        {
            selection.extend(&self.conversation, near, under);
            self.selection = Some(selection);
        }
    }

    /// Asks for a link that was clicked.
    fn release(&mut self, view: View) -> Option<Command> {
        self.press.held = false;
        let marked = self.selection.and_then(|it| it.range(&self.conversation));
        if marked.is_some() {
            return None;
        }
        if self.press.at_end {
            self.follow();
        }
        let still = self.selection.is_none_or(|it| it.is_click());
        let link = self.press.link.filter(|_| still)?;
        let same = self.link_at(view, self.pointer) == Some(link);
        self.link(link)
            .filter(|_| same)
            .map(|link| Command::Open(link.target.clone()))
    }

    /// Scrolls while a selection is drawn past an edge, and takes it along with whatever moved.
    fn drag(&mut self, ui: &Ui, view: View) {
        if !self.press.held {
            return;
        }
        let y = self.pointer.y;
        let over = (y - view.rect.bottom()).max(0.0) + (y - view.rect.top()).min(0.0);
        if over != 0.0 {
            let speed = (over * 12.0).clamp(-1800.0, 1800.0);
            let time = ui.input(|input| input.stable_dt.min(0.1));
            // At least a point, which is what the view moves by.
            let by = (speed * time).abs().max(1.0).copysign(over);
            self.rows.scroll_by(f64::from(by));
            self.rows.hold();
            ui.ctx().request_repaint();
        }
        self.extend(view);
    }

    /// The gap between letters that is nearest to a point, and the start of the letter under it.
    fn hit(&self, view: View, point: Pos2) -> Option<(At, At)> {
        let (first, last) = self.conversation.ends()?;
        let shown = self.rows.shown.clone();
        let rows = self.rows.all();
        let y = f64::from(point.y - view.rect.top()) + self.rows.offset;
        let end = rows.last()?;
        if y > end.top + f64::from(end.height) {
            return Some((last, last));
        }
        if y < rows.first()?.top {
            return Some((first, first));
        }
        let y = y.clamp(
            self.rows.offset,
            self.rows.offset + f64::from(view.rect.height()),
        );
        let off = |row: &rows::Row| {
            (row.top - y)
                .max(y - row.top - f64::from(row.height))
                .max(0.0)
        };
        let with_text = |row: &usize| {
            let shaped = self.rows.shaped(*row);
            shaped.is_some_and(|shaped| !shaped.texts.is_empty())
        };
        let nearest = shown
            .filter(with_text)
            .min_by(|a, b| off(&rows[*a]).total_cmp(&off(&rows[*b])))?;
        let row = &rows[nearest];
        let said = &self.conversation.messages()[row.message];
        let point = pos2(
            point.x - view.left - self.rows.inset(said.speaker),
            (y - row.top) as f32,
        );
        let (text, hit) = self
            .rows
            .shaped(nearest)?
            .hit(&said.blocks()[row.block], point)?;
        let at = |offset| At {
            message: row.message,
            block: row.block,
            text,
            offset,
        };
        Some((at(hit.near), at(hit.under)))
    }

    /// The boxes around a link on the screen, where it's in view.
    fn link_rects(&self, view: View, id: Id) -> Vec<Rect> {
        self.link(id)
            .map(|link| self.rects_of(view, link))
            .unwrap_or_default()
    }

    fn rects_of(&self, view: View, link: &Reference) -> Vec<Rect> {
        let row = self.rows.row(link.at.message, link.at.block);
        let Some((row, shaped)) = row.and_then(|row| Some((row, self.rows.shaped(row)?))) else {
            return Vec::new();
        };
        let origin = self.origin(view, row).to_vec2();
        let block = &self.conversation.messages()[link.at.message].blocks()[link.at.block];
        let rects = shaped.rects(block, link.at.text, &(link.at.offset..link.end));
        rects
            .into_iter()
            .map(|rect| rect.translate(origin))
            .collect()
    }

    fn link_at(&self, view: View, point: Pos2) -> Option<Id> {
        if !view.rect.contains(point) {
            return None;
        }
        for row in &self.rows.all()[self.rows.shown.clone()] {
            let links = &self.links[row.message];
            let start = links.partition_point(|(link, _)| link.at.block < row.block);
            for (link, id) in &links[start..] {
                if link.at.block > row.block {
                    break;
                }
                let rects = self.rects_of(view, link);
                if rects.iter().any(|rect| rect.contains(point)) {
                    return Some(*id);
                }
            }
        }
        None
    }

    /// The top left corner of a row on the screen.
    fn origin(&self, view: View, row: usize) -> Pos2 {
        let row = &self.rows.all()[row];
        let said = &self.conversation.messages()[row.message];
        pos2(
            view.left + self.rows.inset(said.speaker),
            view.rect.top() + (row.top - self.rows.offset) as f32,
        )
    }

    fn paint(&self, ui: &Ui, theme: &Theme, view: View) {
        let painter = ui.painter().with_clip_rect(view.rect);
        let range = self
            .selection
            .and_then(|selection| selection.range(&self.conversation));
        self.paint_boxes(&painter, theme, view);
        for index in self.rows.shown.clone() {
            let Some(shaped) = self.rows.shaped(index) else {
                continue;
            };
            let row = &self.rows.all()[index];
            let block = &self.conversation.messages()[row.message].blocks()[row.block];
            let selected = |text: usize| -> Option<(Range<usize>, bool)> {
                let range = range?;
                let at = At {
                    message: row.message,
                    block: row.block,
                    text,
                    offset: 0,
                };
                let part = self.conversation.part(range, at)?;
                Some((part, at < range.1.start()))
            };
            let origin = self.origin(view, index);
            shaped.paint(&painter, theme, origin, block, selected);
        }
        let over = ui.ctx().layer_id_at(self.pointer) == Some(ui.layer_id())
            && ui.input(|input| input.pointer.latest_pos().is_some());
        if self.press.held || (over && view.rect.contains(self.pointer)) {
            let link = self.link_at(view, self.pointer);
            let dragging = self.press.held && range.is_some();
            ui.ctx().set_cursor_icon(if link.is_some() && !dragging {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Text
            });
        }
        let by_keyboard = matches!(
            ui.memory(|memory| memory.focused_via()),
            Some(FocusDirection::Next | FocusDirection::Previous)
        );
        if let Some(link) = self.focused.filter(|_| by_keyboard) {
            for rect in self.link_rects(view, link) {
                button::ring_in(&painter, theme, rect);
            }
        }
    }

    /// The boxes behind what the person wrote, and behind quotes.
    fn paint_boxes(&self, painter: &eframe::egui::Painter, theme: &Theme, view: View) {
        let rows = self.rows.all();
        let block = |row: usize| {
            let row = &rows[row];
            &self.conversation.messages()[row.message].blocks()[row.block]
        };
        let mut next = self.rows.shown.start;
        while next < self.rows.shown.end {
            let message = rows[next].message;
            let own = self.rows.of(message);
            let person = self.conversation.messages()[message].speaker == Speaker::Person;
            let (from, to) = if person {
                (own.start, own.end)
            } else if block(next).quotes > 0 {
                let quoted = |row: &usize| block(*row).quotes > 0;
                let before = (own.start..next).rev().take_while(quoted).count();
                let after = (next..own.end).take_while(quoted).count();
                (next - before, next + after)
            } else {
                next += 1;
                continue;
            };
            let padding = if person {
                self.rows.inset(Speaker::Person)
            } else {
                self.rows.quoted()
            };
            let depth = (from..to).map(|row| block(row).depth).min().unwrap_or(0);
            let left = if person {
                0.0
            } else {
                shaped::list_indent(theme, depth)
            };
            let last = &rows[to - 1];
            let y = |y: f64| view.rect.top() + (y - self.rows.offset) as f32;
            let whole = Rect::from_min_max(
                pos2(view.left + left, y(rows[from].top) - padding),
                pos2(view.left + view.width, y(last.top) + last.height + padding),
            );
            painter.rect_filled(whole, 6.0, theme.colors.raised);
            next = to;
        }
    }
}
