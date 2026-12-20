//! A person at the program: presses, drags, types, and reads the picture, without a window.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]
#![allow(dead_code, reason = "each test file uses a part")]

use accesskit::{ActionRequest, Node, NodeId, TreeUpdate};
use bakeoff_own::{Options, Outcome, Program, Screen};
use imaging::Brush;
use imaging::record::{Clip, Command, Draw, Geometry, Scene};
use kurbo::{Affine, Point, Rect, Shape};
use own_components::Theme;
use own_tree::Request;
use own_tree::widget::{Code, Ime, Key, KeyState, KeyboardEvent, Modifiers, NamedKey, WidgetId};

use skrifa::{FontRef, MetadataProvider};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use ui_events::ScrollDelta;
use ui_events::pointer::{
    PointerButton, PointerButtonEvent, PointerEvent, PointerInfo, PointerScrollEvent, PointerState,
    PointerType, PointerUpdate,
};

pub const ANSWER: &str = include_str!("../../../../fixture/answer.md");

pub struct Person {
    pub program: Program,
    pub outcomes: Vec<Outcome>,
    pub clipboard: String,
    pub size: (u32, u32),
    pub now: Instant,
    held: Modifiers,
}

/// A drawn glyph: the letters it may stand for, none if it is joined from several, and where it is.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub letters: Vec<char>,
    pub at: Point,
}

pub struct Picture {
    pub letters: Vec<Drawn>,
    pub selected: Vec<Rect>,
}

impl Person {
    pub fn at(options: Options, size: (u32, u32)) -> Self {
        let now = Instant::now();
        let mut person = Self {
            program: Program::new(&options, size, 1.0, now),
            outcomes: Vec::new(),
            clipboard: String::new(),
            size,
            now,
            held: Modifiers::empty(),
        };
        person.settle();
        person.look();
        person
    }

    pub fn on(screen: Screen) -> Self {
        let options = Options {
            screen,
            ..Options::default()
        };
        Self::at(options, (1280, 720))
    }

    pub fn settle(&mut self) {
        loop {
            let (requests, outcomes) = self.program.settle();
            self.outcomes.extend(outcomes);
            if requests.is_empty() {
                return;
            }
            for request in requests {
                match request {
                    Request::Copy(text) => self.clipboard = text,
                    Request::Paste => self.program.ui.paste(self.clipboard.clone()),
                    _ => {}
                }
            }
        }
    }

    /// Draws, and returns the picture.
    pub fn look(&mut self) -> Scene {
        let (scene, _) = self.program.ui.draw();
        self.settle();
        scene
    }

    pub fn pass(&mut self, time: Duration) {
        self.now += time;
        self.program.poll(self.now);
        self.look();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = (width, height);
        self.program.ui.resize(width, height);
        self.look();
    }

    fn event(&self, name: &str, state: KeyState, repeat: bool) -> KeyboardEvent {
        let (code, key) = match name {
            "Enter" => (Code::Enter, Key::Named(NamedKey::Enter)),
            "Tab" => (Code::Tab, Key::Named(NamedKey::Tab)),
            "Escape" => (Code::Escape, Key::Named(NamedKey::Escape)),
            "Backspace" => (Code::Backspace, Key::Named(NamedKey::Backspace)),
            "End" => (Code::End, Key::Named(NamedKey::End)),
            "Home" => (Code::Home, Key::Named(NamedKey::Home)),
            "PageUp" => (Code::PageUp, Key::Named(NamedKey::PageUp)),
            " " => (Code::Space, Key::Character(" ".into())),
            letter => (Code::KeyA, Key::Character(letter.into())),
        };
        KeyboardEvent {
            state,
            code,
            key,
            repeat,
            modifiers: self.held,
            ..Default::default()
        }
    }

    pub fn down(&mut self, name: &str) {
        self.program.ui.key(self.event(name, KeyState::Down, false));
        self.settle();
        self.look();
    }

    pub fn repeat(&mut self, name: &str) {
        self.program.ui.key(self.event(name, KeyState::Down, true));
        self.settle();
        self.look();
    }

    pub fn up(&mut self, name: &str) {
        self.program.ui.key(self.event(name, KeyState::Up, false));
        self.settle();
        self.look();
    }

    pub fn key(&mut self, name: &str) {
        self.down(name);
        self.up(name);
    }

    pub fn with(&mut self, held: Modifiers, name: &str) {
        self.held = held;
        self.key(name);
        self.held = Modifiers::empty();
    }

    pub fn command(&mut self, letter: &str) {
        let mac = cfg!(target_os = "macos");
        self.with(
            if mac {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
            letter,
        );
    }

    pub fn text(&mut self, text: &str) {
        for letter in text.chars() {
            self.key(&letter.to_string());
        }
    }

    pub fn compose(&mut self, text: &str) {
        self.program.ui.compose(Ime::Preedit(text.to_owned(), None));
        self.settle();
    }

    pub fn commit(&mut self, text: &str) {
        self.program.ui.compose(Ime::Preedit(String::new(), None));
        self.program.ui.compose(Ime::Commit(text.to_owned()));
        self.settle();
    }

    fn pointer(&self, at: Point, count: u8) -> (PointerInfo, PointerState) {
        let info = PointerInfo {
            pointer_id: Some(ui_events::pointer::PointerId::PRIMARY),
            persistent_device_id: None,
            pointer_type: PointerType::Mouse,
        };
        let state = PointerState {
            position: (at.x, at.y).into(),
            count,
            modifiers: self.held,
            ..Default::default()
        };
        (info, state)
    }

    fn send(&mut self, event: PointerEvent) {
        self.program.ui.pointer(event);
        self.settle();
    }

    pub fn move_to(&mut self, at: Point) {
        let (pointer, current) = self.pointer(at, 0);
        self.send(PointerEvent::Move(PointerUpdate {
            pointer,
            current,
            coalesced: Vec::new(),
            predicted: Vec::new(),
        }));
    }

    pub fn press(&mut self, at: Point, count: u8) {
        self.move_to(at);
        let (pointer, state) = self.pointer(at, count);
        self.send(PointerEvent::Down(PointerButtonEvent {
            button: Some(PointerButton::Primary),
            pointer,
            state,
        }));
    }

    pub fn release(&mut self, at: Point) {
        let (pointer, state) = self.pointer(at, 1);
        self.send(PointerEvent::Up(PointerButtonEvent {
            button: Some(PointerButton::Primary),
            pointer,
            state,
        }));
        self.look();
    }

    pub fn click(&mut self, at: Point) {
        self.press(at, 1);
        self.release(at);
    }

    pub fn drag(&mut self, from: Point, to: Point) {
        self.press(from, 1);
        self.move_to(to);
        self.release(to);
    }

    pub fn scroll(&mut self, at: Point, lines: f32) {
        let (pointer, state) = self.pointer(at, 0);
        self.send(PointerEvent::Scroll(PointerScrollEvent {
            pointer,
            delta: ScrollDelta::LineDelta(0.0, lines),
            state,
        }));
        self.look();
    }

    pub fn copy(&mut self) -> String {
        self.clipboard.clear();
        self.command("c");
        self.clipboard.clone()
    }

    /// The whole interface as accessibility tools see it.
    pub fn tree(&mut self) -> Tree {
        self.program.describe(false);
        self.program.describe(true);
        let update = self.program.ui.draw().1.unwrap();
        self.settle();
        Tree(update)
    }

    /// The name of the control with the focus.
    pub fn focused(&mut self) -> String {
        let tree = self.tree();
        tree.name(tree.0.focus)
    }

    /// Goes to a control by Tab, the way a person without a mouse does.
    pub fn tab_to(&mut self, name: &str) {
        for _ in 0..40 {
            if self.focused() == name {
                return;
            }
            self.key("Tab");
        }
        panic!("Tab doesn't reach {name:?}");
    }

    pub fn act(&mut self, name: &str, action: accesskit::Action) {
        let target_node = self.tree().find(name);
        self.program.ui.access(ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node,
            data: None,
        });
        self.settle();
        self.look();
    }

    pub fn focus_id(&self) -> Option<WidgetId> {
        self.program.ui.focused()
    }
}

pub struct Tree(pub TreeUpdate);

impl Tree {
    pub fn node(&self, id: NodeId) -> &Node {
        &self
            .0
            .nodes
            .iter()
            .find(|(found, _)| *found == id)
            .unwrap()
            .1
    }

    pub fn name(&self, id: NodeId) -> String {
        self.node(id).label().unwrap_or_default().to_owned()
    }

    pub fn has(&self, name: &str) -> bool {
        self.0
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some(name))
    }

    pub fn find(&self, name: &str) -> NodeId {
        let focusable = |node: &Node| node.supports_action(accesskit::Action::Focus);
        let mut nodes = self.0.nodes.iter();
        let found = nodes.find(|(_, node)| node.label() == Some(name) && focusable(node));
        found.unwrap_or_else(|| panic!("no control {name:?}")).0
    }

    /// Where a control is, in logical units.
    pub fn bounds(&self, name: &str) -> Rect {
        self.place(self.find(name))
    }

    /// Where a node is, in logical units.
    pub fn place(&self, mut id: NodeId) -> Rect {
        let bounds = self.node(id).bounds().unwrap();
        let mut rect = Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y1);
        loop {
            if let Some(transform) = self.node(id).transform() {
                rect = Affine::new(transform.as_coeffs()).transform_rect_bbox(rect);
            }
            let parent = self
                .0
                .nodes
                .iter()
                .find(|(_, node)| node.children().contains(&id));
            match parent {
                Some((parent, _)) => id = *parent,
                None => return rect,
            }
        }
    }
}

/// Reads the letters and the selection's color from a recorded scene, as someone looking at it would:
/// what is clipped away doesn't count, and neither do the selected letters painted over the plain ones.
pub fn read(scene: &Scene, theme: &Theme) -> Picture {
    let mut fonts: HashMap<(u64, u32), HashMap<u32, Vec<char>>> = HashMap::new();
    let mut clips: Vec<Rect> = Vec::new();
    let mut picture = Picture {
        letters: Vec::new(),
        selected: Vec::new(),
    };
    for command in scene.commands() {
        match command {
            Command::PushClip(id) => {
                let Clip::Fill {
                    transform, shape, ..
                } = scene.clip(*id)
                else {
                    panic!("a stroke for a clip")
                };
                let bounds = match shape {
                    Geometry::Rect(rect) => *rect,
                    Geometry::RoundedRect(rect) => rect.rect(),
                    Geometry::Path(path) => path.bounding_box(),
                };
                clips.push(transform.transform_rect_bbox(bounds));
            }
            Command::PopClip => {
                clips.pop();
            }
            Command::Draw(id) => match scene.draw_op(*id) {
                Draw::Fill {
                    transform,
                    brush: Brush::Solid(color),
                    shape: Geometry::Rect(rect),
                    ..
                } if *color == theme.selection => {
                    picture.selected.push(transform.transform_rect_bbox(*rect));
                }
                Draw::GlyphRun(run) if run.brush != Brush::Solid(theme.selected()) => {
                    let key = (run.font.data.id(), run.font.index);
                    let letters = fonts.entry(key).or_insert_with(|| {
                        let font = FontRef::from_index(run.font.data.data(), run.font.index);
                        let mut letters: HashMap<u32, Vec<char>> = HashMap::new();
                        for (letter, glyph) in font.unwrap().charmap().mappings() {
                            let letter = char::from_u32(letter).unwrap();
                            letters.entry(glyph.to_u32()).or_default().push(letter);
                        }
                        letters
                    });
                    for glyph in &run.glyphs {
                        let at = Point::new(f64::from(glyph.x), f64::from(glyph.y));
                        let at = run.transform * at;
                        if clips.iter().all(|clip| clip.contains(at)) {
                            picture.letters.push(Drawn {
                                letters: letters.get(&glyph.id).cloned().unwrap_or_default(),
                                at,
                            });
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    picture
}

impl Picture {
    /// The letters on the selection's color, without spaces.
    pub fn highlighted(&self) -> Vec<&Drawn> {
        let on = |drawn: &&Drawn| {
            let inside = Point::new(drawn.at.x + 0.6, drawn.at.y - 2.0);
            self.selected.iter().any(|rect| rect.contains(inside))
        };
        let space = |drawn: &&Drawn| drawn.letters.contains(&' ');
        self.letters
            .iter()
            .filter(on)
            .filter(|drawn| !space(drawn))
            .collect()
    }

    /// Whether text has exactly the highlighted letters. A glyph joined from several letters, as code
    /// fonts have, stands for any one.
    pub fn shows(&self, text: &str) -> Result<(), String> {
        let highlighted = self.highlighted();
        let letters: Vec<char> = text
            .chars()
            .filter(|letter| !letter.is_whitespace())
            .collect();
        let same = |(drawn, letter): (&&Drawn, &char)| {
            drawn.letters.is_empty() || drawn.letters.contains(letter)
        };
        if highlighted.len() == letters.len() && highlighted.iter().zip(&letters).all(same) {
            return Ok(());
        }
        let shown: String = highlighted
            .iter()
            .map(|drawn| drawn.letters.first().copied().unwrap_or('?'))
            .collect();
        Err(format!("highlighted {shown:?}\ncopied {text:?}"))
    }
}

/// A small generator of repeatable choices.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, below: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * below
    }

    pub fn point(&mut self, width: f64, height: f64) -> Point {
        Point::new(self.roll(width), self.roll(height))
    }
}
