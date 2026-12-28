//! A window without a screen, which takes the toolkit's own events.

use crate::field::Edit;
use crate::frame::{Frame, Kit};
use crate::text::Fonts;
use native_contract::{Driver, FRAME_TIME, Heard, Out, Touch, Watched};
use native_frame::{App, Memory};
use native_interface::aria::{Action, NodeId, ROOT};
use native_interface::{Key, Modifiers, Press};
use native_surface::adapter::{Update, accesskit_id};
use native_surface::{
    Ask, AskId, Dialog, Event, FileList, Files, Fingers, Input, Laid, NoFiles, Own, Picking, Pinch,
    Point, Rect, Shape, Wheel,
};
use native_view::Budget;
use std::collections::HashMap;
use std::time::Duration;

/// What a frame takes, in seconds.
const STEP: f32 = FRAME_TIME.as_millis() as f32 / 1000.0;

/// A program, and all that a window would keep for it. It takes the keys of the system that it runs on, or with `MAC` those
/// of a Mac.
pub struct Window<A: App, const MAC: bool = { cfg!(target_os = "macos") }> {
    app: Watched<A>,
    memory: Memory<A::Id>,
    kit: Kit,
    /// What happened since the last frame, and how things stand.
    input: Input,
    /// The keys that are down.
    down: Vec<Key>,
    fingers: Fingers,
    /// Where the pointer is.
    at: Point,
    heard: Heard,
    /// The titles of the dialogs that were opened to pick files, with `None` for each that was closed, and every ask that
    /// opened one.
    picks: Vec<Option<Dialog>>,
    asks: Vec<AskId>,
}

impl<A: App, const MAC: bool> Window<A, MAC> {
    /// For a test that measures memory: what hears its updates keeps no tree of AccessKit's from here on.
    pub fn keep_no_tree(&mut self) {
        self.heard.keep_no_tree();
    }

    /// A font arrives late, as one of the machine's may in a window: the generic sans-serifs are drawn in another face from
    /// the next frame on. What is in a field stays as it is until it is written in.
    pub fn change_fonts(&mut self) {
        self.kit.fonts.change();
    }

    /// It goes to a display of this scale, from the next frame on. It opens on one of 1.
    pub fn move_to_scale(&mut self, scale: f32) {
        self.kit.scale = scale;
    }

    fn happens(&mut self, event: Event) {
        self.input.events.push(event);
    }
}

impl<A: App, const MAC: bool> Driver<A> for Window<A, MAC> {
    const MAC: bool = MAC;

    fn open(size: (f32, f32), app: Watched<A>) -> Self {
        let mut memory = Memory::default();
        memory.set_budget(native_contract::budget());
        let mut window = Self {
            app,
            memory,
            kit: Kit {
                fonts: Fonts::new(),
                paths: Default::default(),
                fields: HashMap::new(),
                painted: Vec::new(),
                nodes: Vec::new(),
                focus: accesskit_id(ROOT),
                copied: None,
                picking: Picking::default(),
                visited: None,
                wake: None,
                shape: None,
                is_closed: false,
                scale: 1.0,
                is_mac: MAC,
            },
            input: Input {
                size,
                step: STEP,
                listener: Some(1),
                ..Input::default()
            },
            down: Vec::new(),
            fingers: Fingers::default(),
            at: Point::ZERO,
            heard: Heard::default(),
            picks: Vec::new(),
            asks: Vec::new(),
        };
        window.frame();
        window
    }

    fn frame(&mut self) {
        self.input.time += f64::from(STEP);
        self.input.events.extend(self.kit.picking.answers());
        for Pinch { by, at, moved } in self.fingers.take() {
            self.input.across.points += moved.0;
            self.input.wheel.points += moved.1;
            self.happens(Event::Zoom { by, at });
        }
        let input = self.input.clone();
        self.input.events.clear();
        (self.input.wheel, self.input.across) = (Wheel::default(), Wheel::default());
        self.kit.start_frame();
        let mut frame = Frame {
            clip: Rect::sized(Point::ZERO, input.size.0, input.size.1),
            kit: &mut self.kit,
        };
        self.memory.frame(&mut self.app, input, &mut frame);
        // Its system opens a dialog as soon as it is asked for, and closes it so.
        match self.kit.picking.due() {
            Some(Ask::Open(dialog, id)) => {
                self.asks.push(id);
                self.picks.push(Some(dialog));
            }
            Some(Ask::Close) => self.picks.push(None),
            None => {}
        }
        let nodes = std::mem::take(&mut self.kit.nodes);
        self.heard.hear(&Update::from_accesskit(
            nodes,
            self.kit.focus,
            accesskit_id(ROOT),
        ));
    }

    fn idle(&mut self, time: Duration) {
        self.input.time += time.as_secs_f64();
    }

    fn resize(&mut self, size: (f32, f32)) {
        self.input.size = size;
    }

    fn key(&mut self, key: Key, modifiers: Modifiers, is_down: bool) {
        let repeated = self.down.contains(&key);
        self.down.retain(|down| *down != key);
        if !is_down {
            return;
        }
        self.down.push(key);
        // On a Mac a command is held with Command, which the toolkit knows as Control, as from the other backend.
        let is_command = if MAC {
            modifiers.meta
        } else {
            modifiers.control
        };
        let modifiers = Modifiers {
            control: modifiers.control || is_command,
            meta: modifiers.meta && !MAC,
            ..modifiers
        };
        self.happens(Event::Key(Press {
            key,
            modifiers,
            repeated,
            composed: false,
        }));
        let typed = match key {
            Key::Char(letter @ ('a' | 'c' | 'x')) if is_command => {
                self.happens(Event::Own(Own::new(Edit::Command(letter))));
                return;
            }
            Key::Char(typed) => typed,
            Key::Space => ' ',
            _ => return,
        };
        if !modifiers.control && !modifiers.alt && !modifiers.meta {
            self.happens(Event::Text(typed.to_string()));
        }
    }

    fn tab(&mut self, back: bool) {
        self.happens(Event::Tab { back });
    }

    fn travel(&mut self, back: bool, by_key: bool) {
        self.happens(Event::Travel { back, by_key });
    }

    fn text(&mut self, text: &str) {
        self.happens(Event::Text(text.to_owned()));
    }

    fn compose(&mut self, text: &str) {
        for text in [text, ""] {
            let edit = Edit::Compose(text.to_owned());
            self.happens(Event::Own(Own::new(edit)));
        }
        self.text(text);
        self.happens(Event::Key(Press {
            composed: true,
            ..Key::Enter.into()
        }));
    }

    fn point(&mut self, at: Point) {
        self.at = at;
        self.happens(Event::Moved(at));
    }

    fn button(&mut self, at: Point, shift: bool, is_down: bool) {
        self.at = at;
        self.input.held = is_down;
        self.happens(if is_down {
            let touch = false;
            Event::Down { at, shift, touch }
        } else {
            Event::Up(at)
        });
    }

    fn lose(&mut self) {
        self.happens(Event::Lost);
    }

    fn touch(&mut self, finger: u64, touch: Touch) {
        match touch {
            Touch::Down(at) => {
                if self.fingers.down(finger, at) {
                    self.input.held = false;
                    self.happens(Event::Lost);
                } else if !self.fingers.are_two() {
                    self.at = at;
                    self.input.held = true;
                    let (shift, touch) = (false, true);
                    self.happens(Event::Down { at, shift, touch });
                }
            }
            Touch::Moved(at) => {
                self.fingers.go(finger, at);
                if !self.fingers.are_two() {
                    self.point(at);
                }
            }
            Touch::Up(at) => {
                let were_two = self.fingers.are_two();
                if !were_two {
                    self.input.held = false;
                    self.happens(Event::Up(at));
                }
                if self.fingers.up(finger) || !were_two {
                    self.happens(Event::Left);
                }
            }
        }
    }

    fn wheel_with(&mut self, by: Wheel, held: Modifiers) {
        if if MAC { held.meta } else { held.control } {
            let (by, at) = (by.zoom(), self.at);
            self.happens(Event::Zoom { by, at });
        } else if held.shift {
            self.input.across = by;
        } else {
            self.input.wheel = by;
        }
    }

    fn ask(&mut self, action: Action, node: NodeId) {
        self.happens(Event::Asked(action, node));
    }

    fn ask_value(&mut self, node: NodeId, value: f64) {
        self.happens(Event::AskedValue(node, value));
    }

    fn erase(&mut self, back: bool, word: bool) {
        self.happens(Event::Own(Own::new(Edit::Erase { back, word })));
    }

    fn app(&self) -> &Watched<A> {
        &self.app
    }

    fn memory(&self) -> &Memory<A::Id> {
        &self.memory
    }

    fn app_mut(&mut self) -> &mut Watched<A> {
        &mut self.app
    }

    fn told<T>(&self, read: impl FnOnce(&Heard) -> T) -> T {
        read(&self.heard)
    }

    fn screen(&self) -> Vec<Out> {
        self.kit.painted.clone()
    }

    fn is_kept(one: &Laid, other: &Laid) -> bool {
        std::ptr::eq(one, other)
    }

    fn wakes(&self) -> Option<Duration> {
        self.kit.wake
    }

    fn shape(&self) -> Option<Shape> {
        self.kit.shape
    }

    fn copied(&mut self) -> Option<String> {
        self.kit.copied.take()
    }

    fn files(&mut self, files: Files) {
        self.happens(Event::Files(files));
    }

    fn answer(&mut self, ask: usize, files: Result<FileList, NoFiles>) {
        self.kit.picking.answer(self.asks[ask], files);
    }

    fn picks(&mut self) -> Vec<Option<Dialog>> {
        std::mem::take(&mut self.picks)
    }

    fn visited(&mut self) -> Option<String> {
        self.kit.visited.take()
    }

    fn set_budget(&mut self, budget: Budget) {
        self.memory.set_budget(budget);
    }

    fn is_closed(&self) -> bool {
        self.kit.is_closed
    }
}
