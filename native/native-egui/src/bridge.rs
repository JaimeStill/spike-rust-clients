//! What passes between egui and the toolkit outside a frame: what a person did, on the way in, and what an
//! accessibility tool is told, on the way out.

use crate::files::Door;
use crate::films::Films;
use crate::lines::Broken;
use crate::pictures::Textures;
use eframe::egui::accesskit::{Action, ActionData, Affine, Node, NodeId, TreeInfo};
use eframe::egui::{
    self, Color32, Context, FontId, FullOutput, Galley, Id, ImeEvent, Key as Pressed, Modifiers,
    MouseWheelUnit, Plugin, PointerButton, Pos2, RawInput, Rect, Shape, TouchPhase, pos2,
};
use native_interface::aria::Node as Told;
use native_interface::{Key, Press};
use native_surface::adapter::{Update, accesskit_id, aria_action, aria_id, describe};
use native_surface::{Event, Fingers, Own, Picture, Pinch, Point, Wheel};
use std::collections::BTreeMap;
use std::sync::Arc;

/// How many of a wheel's lines count as a page.
const PAGE: f32 = 12.0;

/// The window's node, as AccessKit names it.
fn root() -> NodeId {
    accesskit_id(native_interface::aria::ROOT)
}

/// Both directions, and what is kept between frames for them.
#[derive(Default)]
pub struct Bridge {
    events: Vec<Event>,
    wheel: Wheel,
    /// The same to the side.
    across: Wheel,
    fingers: Fingers,
    /// Where the pointer is, for what egui says without a place.
    at: Point,
    /// What waits for the next frame from a press on, since egui's field puts its caret where the press is
    /// before it takes the letters typed earlier.
    later: Vec<(egui::Event, bool)>,
    /// The keys that are down. winit's own word for a repeat doesn't reach egui's input.
    down: Vec<Pressed>,
    /// The modifiers of the key that went down last, whether Meta was held, and whether it repeats, for the letter it
    /// types.
    last: (Modifiers, bool, bool),
    /// Whether Meta is held, but on a Mac, where it's egui's command: egui has no word for it elsewhere.
    has_meta: bool,
    /// Whether Meta was held after each change of the modifiers that the window told of since the last frame. egui tells
    /// of the same changes, in order, and not of Meta.
    metas: Vec<bool>,
    /// The field in which an input method composes. It isn't always told that it's over: a field that goes, and a window that
    /// loses the keyboard, end it too.
    composing: Option<NodeId>,
    /// The field in which that ended in mid-word: with nothing said of it, or with the word gone and none in its place. The
    /// person may think that the input method still waits for their Enter, so the next one there sends nothing. It is over once
    /// they do anything else in the field or go to another, and once the field isn't shown.
    cut_off: Option<NodeId>,
    is_touched: bool,
    /// The fields of the last frame: each one's node, id, and what is told of it.
    fields: Vec<(NodeId, Id, Told)>,
    /// The one of them that has the focus.
    typing: Option<NodeId>,
    nodes: Vec<(NodeId, Node)>,
    focus: Option<NodeId>,
    root: Option<(Node, f32)>,
    /// The texts whose lines were broken, as long as each frame asks for them.
    pub broken: Broken,
    /// The pictures on the graphics card, as long as each frame paints them.
    pub pictures: Textures,
    /// Those of videos.
    pub films: Films,
    /// The files that come from outside, and what is asked of the system's dialog.
    pub door: Door,
    /// A text that egui lays out anew only when every other has to be too, and the scale.
    sample: Option<(Arc<Galley>, f32)>,
    /// Counts those times.
    pub fonts: u64,
}

pub fn with<T>(ctx: &Context, use_it: impl FnOnce(&mut Bridge) -> T) -> T {
    use_it(&mut ctx.plugin_or_default::<Bridge>().lock())
}

impl Bridge {
    /// Returns what happened since the last frame, and how far the wheel turned, down and to the side.
    pub fn start_frame(&mut self, ctx: &Context) -> (Vec<Event>, [Wheel; 2]) {
        self.fields.clear();
        self.typing = None;
        self.broken.start_frame();
        self.pictures.start_frame();
        self.films.start_frame();
        let sample = ctx.fonts_mut(|fonts| {
            fonts.layout_no_wrap("Aa".to_owned(), FontId::proportional(14.0), Color32::BLACK)
        });
        let scale = ctx.pixels_per_point();
        let is_same = self.sample.as_ref().is_some_and(|(before, then)| {
            Arc::ptr_eq(before, &sample) && then.to_bits() == scale.to_bits()
        });
        if !is_same {
            self.sample = Some((sample, scale));
            self.fonts += 1;
        }
        let mut events = std::mem::take(&mut self.events);
        events.extend(self.door.events());
        for Pinch { by, at, moved } in self.fingers.take() {
            self.across.points += moved.0;
            self.wheel.points += moved.1;
            events.push(Event::Zoom { by, at });
        }
        let turned = [&mut self.wheel, &mut self.across].map(std::mem::take);
        (events, turned)
    }

    /// What paints a picture over all of `place`.
    pub fn paints(&mut self, ctx: &Context, picture: &Picture, place: Rect) -> Option<Shape> {
        let most = ctx.input(|input| input.max_texture_side);
        let scale = ctx.pixels_per_point();
        let texture = if let Some(film) = picture.film() {
            if let Some(paints) = self.films.paint(film, place, scale) {
                return Some(paints.into());
            }
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a place's size, held to what the card takes"
            )]
            let pixels = |side: f32| (side * scale).ceil().min(most as f32) as u32;
            let within = (pixels(place.width()), pixels(place.height()));
            self.pictures.of_film(ctx, film, within)
        } else {
            let level = picture.level(place.width() * scale, most)?;
            self.pictures.of(ctx, level, most)
        };
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        Some(Shape::image(texture, place, all, Color32::WHITE))
    }

    /// Notes that a field shows, whether it has the focus, and whether another of its name was there before, or none.
    pub fn shows(&mut self, field: (NodeId, Id, Told), is_focused: bool, is_new: bool) {
        if is_new {
            self.composing = self.composing.filter(|it| *it != field.0);
            self.cut_off = self.cut_off.filter(|it| *it != field.0);
        }
        if is_focused {
            self.typing = Some(field.0);
        }
        self.fields.push(field);
    }

    /// Keeps an accessibility tree update for the end of the frame, where egui's own nodes join it.
    pub fn keep_update(&mut self, update: Update) {
        let (nodes, focus) = update.into_accesskit();
        self.nodes.extend(nodes);
        self.focus = Some(focus);
    }

    /// Notes whether Meta is held after a change of the modifiers, before egui is told of that change.
    pub fn note_meta(&mut self, is_held: bool) {
        self.metas.push(is_held);
    }

    /// The frame's events, each with whether Meta was held then.
    fn with_meta(&mut self, events: Vec<egui::Event>) -> Vec<(egui::Event, bool)> {
        let mut metas = std::mem::take(&mut self.metas).into_iter();
        let events = events.into_iter().map(|event| {
            match event {
                egui::Event::ModifiersChanged(_) => {
                    self.has_meta = metas.next().unwrap_or(self.has_meta);
                }
                // Let go of elsewhere, it isn't told of. A window that gets the focus is told what is held then.
                egui::Event::WindowFocused(false) => self.has_meta = false,
                _ => {}
            }
            (event, self.has_meta)
        });
        events.collect()
    }

    /// Takes over what the toolkit decides. Returns whether egui sees the event too.
    fn take(
        &mut self,
        event: &mut egui::Event,
        (has_meta, is_composed, is_mac): (bool, bool, bool),
    ) -> bool {
        match event {
            egui::Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } => {
                let is_held = self.down.contains(key);
                self.down.retain(|down| down != key);
                if !*pressed {
                    return true;
                }
                self.down.push(*key);
                self.last = (*modifiers, has_meta, is_held || *repeat);
                if *key == Pressed::Tab {
                    let back = modifiers.shift;
                    if !modifiers.command && !modifiers.ctrl && !modifiers.alt && !has_meta {
                        self.events.push(Event::Tab { back });
                    }
                    return false;
                }
                if let Some(back) = travels(*key, *modifiers, is_mac).filter(|_| !has_meta) {
                    // One press is one step, however long it's held. While an input method composes, the key is its.
                    if !self.last.2 && !is_composed {
                        self.events.push(Event::Travel { back, by_key: true });
                    }
                    return false;
                }
                if let Some(key) = meant(*key, *modifiers) {
                    self.press(key, is_composed);
                }
                if *key != Pressed::Escape {
                    self.keep(event);
                }
                false
            }
            // Held with Meta a letter is the desktop's, and types nothing here.
            egui::Event::Text(_) if has_meta => false,
            egui::Event::Text(text) => {
                let mut letters = text.chars();
                if let (Some(letter), None) = (letters.next(), letters.next())
                    && letter != ' '
                {
                    self.press(Key::Char(letter), is_composed);
                }
                self.events.push(Event::Text(std::mem::take(text)));
                false
            }
            egui::Event::Paste(text) => {
                self.events.push(Event::Text(std::mem::take(text)));
                false
            }
            egui::Event::Copy => {
                self.last = (Modifiers::COMMAND, has_meta, false);
                self.press(Key::Char('c'), false);
                self.keep(event);
                false
            }
            egui::Event::Cut | egui::Event::Ime(_) => {
                self.keep(event);
                false
            }
            egui::Event::MouseWheel {
                unit,
                delta,
                phase: TouchPhase::Move,
                modifiers,
                ..
            } => {
                let wheel = |by: f32| {
                    let (lines, points) = match unit {
                        MouseWheelUnit::Point => (0.0, by),
                        MouseWheelUnit::Line => (by, 0.0),
                        MouseWheelUnit::Page => (by * PAGE, 0.0),
                    };
                    Wheel { lines, points }
                };
                if modifiers.command {
                    self.zoom(wheel(delta.y).zoom());
                    return true;
                }
                // With Shift it goes to the side, unless the system has turned it already, as a Mac does.
                let (across, down) = if modifiers.shift {
                    (delta.x + delta.y, 0.0)
                } else {
                    (delta.x, delta.y)
                };
                add(&mut self.across, wheel(across));
                add(&mut self.wheel, wheel(down));
                true
            }
            // Two fingers on a Mac's touchpad.
            egui::Event::Zoom(by) => {
                self.zoom(*by);
                true
            }
            // While two fingers are down, what egui says of one as a pointer is no press and no way it goes.
            egui::Event::PointerMoved(_)
            | egui::Event::PointerButton { .. }
            | egui::Event::PointerGone
                if self.fingers.are_two() =>
            {
                false
            }
            egui::Event::PointerMoved(at) => {
                self.at = point(*at);
                self.pass(Event::Moved(self.at))
            }
            egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            } => {
                let at = point(*pos);
                self.pass(if *pressed {
                    Event::Down {
                        at,
                        shift: modifiers.shift,
                        touch: self.is_touched,
                    }
                } else {
                    Event::Up(at)
                })
            }
            // The buttons on a mouse's side.
            egui::Event::PointerButton {
                button: button @ (PointerButton::Extra1 | PointerButton::Extra2),
                pressed,
                ..
            } => {
                if *pressed {
                    let back = *button == PointerButton::Extra1;
                    let by_key = false;
                    self.events.push(Event::Travel { back, by_key });
                }
                false
            }
            egui::Event::PointerGone => self.pass(Event::Left),
            egui::Event::Touch { id, phase, pos, .. } => {
                self.is_touched = matches!(phase, TouchPhase::Start | TouchPhase::Move);
                let at = point(*pos);
                match phase {
                    TouchPhase::Start if self.fingers.down(id.0, at) => self.pass(Event::Lost),
                    TouchPhase::Start => true,
                    TouchPhase::Move => {
                        self.fingers.go(id.0, at);
                        true
                    }
                    TouchPhase::End | TouchPhase::Cancel => {
                        if self.fingers.up(id.0) {
                            self.events.push(Event::Left);
                        }
                        true
                    }
                }
            }
            egui::Event::WindowFocused(false) => {
                self.down.clear();
                self.pass(Event::Lost)
            }
            egui::Event::AccessKitActionRequest(request) => {
                let node = request.target_node;
                let field = self.fields.iter().find(|(own, ..)| *own == node);
                let is_ours = matches!(request.action, Action::Focus | Action::Click);
                if let Some((_, id, _)) = field.filter(|_| !is_ours) {
                    // Only egui can change what is in a field.
                    request.target_node = id.accesskit_id();
                    self.keep(event);
                    return false;
                }
                if let (Action::SetValue, Some(ActionData::NumericValue(value))) =
                    (request.action, &request.data)
                {
                    self.events.push(Event::AskedValue(aria_id(node), *value));
                }
                if let Some(action) = aria_action(request.action) {
                    self.events.push(Event::Asked(action, aria_id(node)));
                }
                // A part of a field, such as a run of its text, is egui's.
                field.is_none() && !is_ours
            }
            _ => true,
        }
    }

    fn pass(&mut self, event: Event) -> bool {
        self.events.push(event);
        true
    }

    fn zoom(&mut self, by: f32) {
        self.events.push(Event::Zoom { by, at: self.at });
    }

    /// Hands on what only egui's field understands.
    fn keep(&mut self, event: &egui::Event) {
        self.events.push(Event::Own(Own::new(event.clone())));
    }

    fn press(&mut self, key: Key, composed: bool) {
        let (modifiers, meta, repeated) = self.last;
        self.events.push(Event::Key(Press {
            key,
            modifiers: native_interface::Modifiers {
                shift: modifiers.shift,
                control: modifiers.ctrl || modifiers.command,
                alt: modifiers.alt,
                meta,
            },
            repeated,
            composed,
        }));
    }
}

/// What was typed into a field, as egui's takes it.
pub fn theirs(event: &Event) -> Option<egui::Event> {
    match event {
        // A field of one line makes spaces of the line breaks in what is pasted.
        Event::Text(text) if text.contains('\n') => Some(egui::Event::Paste(text.clone())),
        Event::Text(text) => Some(egui::Event::Text(text.clone())),
        Event::Own(own) => own.get().cloned(),
        _ => None,
    }
}

fn add(to: &mut Wheel, by: Wheel) {
    to.lines += by.lines;
    to.points += by.points;
}

fn point(at: Pos2) -> Point {
    Point::new(at.x, at.y)
}

/// A key that can mean a command. What types a letter comes as that letter, unless it's held with another.
fn meant(key: Pressed, modifiers: Modifiers) -> Option<Key> {
    Some(match key {
        Pressed::Enter => Key::Enter,
        Pressed::Space => Key::Space,
        Pressed::Escape => Key::Escape,
        Pressed::ArrowUp => Key::Up,
        Pressed::ArrowDown => Key::Down,
        Pressed::ArrowLeft => Key::Left,
        Pressed::ArrowRight => Key::Right,
        Pressed::Home => Key::Home,
        Pressed::End => Key::End,
        Pressed::PageUp => Key::PageUp,
        Pressed::PageDown => Key::PageDown,
        _ if modifiers.command || modifiers.ctrl => {
            let typed = match key {
                Pressed::Plus => "+",
                Pressed::Minus => "-",
                Pressed::Equals => "=",
                _ => key.name(),
            };
            let mut letters = typed.chars();
            let letter = letters.next().filter(|_| letters.next().is_none())?;
            Key::Char(letter.to_ascii_lowercase())
        }
        _ => return None,
    })
}

/// Whether a key goes back or forward among the places a person has been, as the system's browsers have it, and whether
/// it goes back: Alt with an arrow, but on a Mac, where that is a field's and Command with a bracket goes.
fn travels(key: Pressed, held: Modifiers, is_mac: bool) -> Option<bool> {
    let is_held = if is_mac {
        held.command && !held.ctrl && !held.alt && !held.shift
    } else {
        held.alt && !held.ctrl && !held.shift
    };
    match key {
        Pressed::BrowserBack => Some(true),
        Pressed::BrowserForward => Some(false),
        Pressed::ArrowLeft if is_held && !is_mac => Some(true),
        Pressed::ArrowRight if is_held && !is_mac => Some(false),
        Pressed::OpenBracket if is_held && is_mac => Some(true),
        Pressed::CloseBracket if is_held && is_mac => Some(false),
        _ => None,
    }
}

impl Plugin for Bridge {
    fn debug_name(&self) -> &'static str {
        "the toolkit's bridge"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        self.door.hear(ctx, input);
        let mut events = std::mem::take(&mut self.later);
        events.extend(self.with_meta(std::mem::take(&mut input.events)));
        let mut events = events.into_iter();
        let is_mac = ctx.os().is_mac();
        let mut is_typed = false;
        // Only a field composes. winit says that the input method was turned off, and egui doesn't hand that on.
        let typing = self.typing;
        if self.composing.is_some() && self.composing != typing {
            self.cut_off = self.composing.take();
        }
        let is_shown = |field: &NodeId| self.fields.iter().any(|it| it.0 == *field);
        let is_there = |field: &NodeId| typing.is_none_or(|it| it == *field) && is_shown(field);
        self.cut_off = self.cut_off.filter(is_there);
        let mut is_composed = self.composing.is_some();
        let mut at = ctx.input(|input| input.pointer.latest_pos());
        while let Some((mut event, has_meta)) = events.next() {
            if is_typed && matches!(event, egui::Event::PointerButton { pressed: true, .. }) {
                self.later.push((event, has_meta));
                self.later.extend(events);
                ctx.request_repaint();
                break;
            }
            let mut is_for_cut_off = false;
            match &event {
                egui::Event::PointerMoved(to) => at = Some(*to),
                egui::Event::Text(_) | egui::Event::Paste(_) => {
                    is_typed = typing.is_some();
                    self.cut_off = self.cut_off.filter(|_| !is_typed);
                }
                egui::Event::Ime(ImeEvent::Preedit { text, .. }) if text.is_empty() => {
                    // Where a word was confirmed, that is said right after. A desktop may clear it before it says that the window
                    // lost the keyboard. One that is empty already says nothing: it comes also as a field has the focus again.
                    self.cut_off = self.composing.take().or(self.cut_off);
                }
                egui::Event::Ime(ImeEvent::Preedit { .. }) => {
                    self.composing = typing;
                    is_composed |= typing.is_some();
                    self.cut_off = self.cut_off.filter(|_| typing.is_none());
                }
                egui::Event::Ime(ImeEvent::Commit(_)) => {
                    is_composed = true;
                    (self.composing, self.cut_off) = (None, None);
                }
                egui::Event::WindowFocused(false) => {
                    is_composed = false;
                    self.cut_off = self.composing.take().or(self.cut_off);
                }
                egui::Event::Key {
                    key: Pressed::Enter,
                    pressed: true,
                    ..
                } if typing.is_some() => is_for_cut_off = self.cut_off.take().is_some(),
                // It leaves the field, and does nothing in it.
                egui::Event::Key {
                    key: Pressed::Tab, ..
                } => {}
                egui::Event::Key { pressed: true, .. } | egui::Event::Copy | egui::Event::Cut
                    if typing.is_some() && !is_composed =>
                {
                    self.cut_off = None;
                }
                _ => {}
            }
            let is_composed = is_composed || is_for_cut_off;
            let were_two = self.fingers.are_two();
            let mut is_lost = matches!(event, egui::Event::WindowFocused(false));
            if self.take(&mut event, (has_meta, is_composed, is_mac)) {
                input.events.push(event);
            }
            is_lost |= self.fingers.are_two() && !were_two;
            if is_lost && let Some(pos) = at {
                // egui waits for a release that never comes, or that isn't handed on, and its field would go on selecting.
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                });
            }
        }
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        let nodes = std::mem::take(&mut self.nodes);
        let Some(update) = &mut output.platform_output.accesskit_update else {
            return;
        };
        if self.root.is_none() && nodes.is_empty() {
            // Nothing has been shown yet.
            return;
        }
        // Of egui's own nodes only the fields are kept, with what is in them.
        let mut theirs: BTreeMap<NodeId, Node> =
            std::mem::take(&mut update.nodes).into_iter().collect();
        for (node, id, told) in &self.fields {
            let Some(mut field) = theirs.remove(&id.accesskit_id()) else {
                continue;
            };
            describe(&mut field, told);
            field.clear_labelled_by();
            let mut inside = field.children().to_vec();
            while let Some(id) = inside.pop() {
                if let Some(part) = theirs.remove(&id) {
                    inside.extend(part.children());
                    update.nodes.push((id, part));
                }
            }
            update.nodes.push((*node, field));
        }
        let scale = output.pixels_per_point;
        for (id, node) in nodes {
            if id == root() {
                self.root = Some((node, 0.0));
            } else {
                update.nodes.push((id, node));
            }
        }
        if let Some((root, told)) = &mut self.root
            && told.to_bits() != scale.to_bits()
        {
            *told = scale;
            root.set_transform(Affine::scale(f64::from(scale)));
            update.nodes.push((self::root(), root.clone()));
        }
        update.tree = Some(TreeInfo::new(root()));
        update.focus = self.focus.unwrap_or_else(root);
    }
}
