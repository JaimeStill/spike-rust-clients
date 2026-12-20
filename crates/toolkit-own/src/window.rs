//! A window without a screen, which takes the toolkit's own events.

use crate::field::Edit;
use crate::frame::{Frame, Kit, Paint};
use crate::text::Fonts;
use native_toolkit::contract::{Driver, Heard, Watched};
use native_toolkit::router::{Key, Modifiers, Press};
use native_toolkit::{App, Event, Input, Own, Point, ROOT, Rect, Toolkit, Wheel};
use std::collections::HashMap;

/// What a frame takes, in seconds.
const STEP: f32 = 0.016;

/// A program, and all that a window would keep for it.
pub struct Window<A: App> {
    app: Watched<A>,
    toolkit: Toolkit<A::Id>,
    kit: Kit,
    /// What happened since the last frame, and how things stand.
    input: Input,
    /// The keys that are down.
    down: Vec<Key>,
    heard: Heard,
}

impl<A: App> Window<A> {
    /// What the last frame painted, in order.
    pub fn painted(&self) -> &[Paint] {
        &self.kit.painted
    }

    /// What a field, or the program, has put on the clipboard last.
    pub fn copied(&self) -> Option<&str> {
        self.kit.copied.as_deref()
    }

    /// Backspace is pressed, or Delete, or either with the key that means a whole word.
    pub fn erase(&mut self, back: bool, word: bool) {
        self.happens(Event::Own(Own::new(Edit::Erase { back, word })));
    }

    /// Whether the last frame asked for another.
    pub fn is_awake(&self) -> bool {
        self.kit.is_awake
    }

    /// Another accessibility tool comes, which knows nothing.
    pub fn listen_anew(&mut self) {
        self.heard = Heard::default();
        self.input.listener = self.input.listener.map(|number| number + 1);
    }

    fn happens(&mut self, event: Event) {
        self.input.events.push(event);
    }
}

impl<A: App> Driver<A> for Window<A> {
    fn open(size: (f32, f32), app: Watched<A>) -> Self {
        let mut window = Self {
            app,
            toolkit: Toolkit::default(),
            kit: Kit {
                fonts: Fonts::new(),
                fields: HashMap::new(),
                painted: Vec::new(),
                nodes: Vec::new(),
                focus: ROOT,
                copied: None,
                is_awake: false,
            },
            input: Input {
                size,
                step: STEP,
                listener: Some(1),
                ..Input::default()
            },
            down: Vec::new(),
            heard: Heard::default(),
        };
        window.frame();
        window
    }

    fn frame(&mut self) {
        self.input.time += f64::from(STEP);
        let input = self.input.clone();
        self.input.events.clear();
        self.input.wheel = Wheel::default();
        self.kit.fonts.start_frame();
        self.kit.painted.clear();
        self.kit.is_awake = false;
        let mut frame = Frame {
            clip: Rect::sized(Point::ZERO, input.size.0, input.size.1),
            kit: &mut self.kit,
        };
        self.toolkit.frame(&mut self.app, input, &mut frame);
        self.heard.hear(self.kit.nodes.drain(..), self.kit.focus);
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
        self.happens(Event::Key(Press {
            key,
            modifiers,
            repeated,
            composed: false,
        }));
        let typed = match key {
            Key::Char(typed) => typed,
            Key::Space => ' ',
            _ => return,
        };
        if !modifiers.control && !modifiers.alt {
            self.happens(Event::Text(typed.to_string()));
        }
    }

    fn tab(&mut self, back: bool) {
        self.happens(Event::Tab { back });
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
        self.happens(Event::Moved(at));
    }

    fn button(&mut self, at: Point, shift: bool, is_down: bool) {
        self.input.held = is_down;
        self.happens(if is_down {
            let touch = false;
            Event::Down { at, shift, touch }
        } else {
            Event::Up(at)
        });
    }

    fn finger(&mut self, at: Point, is_down: bool) {
        self.input.held = is_down;
        if is_down {
            let (shift, touch) = (false, true);
            self.happens(Event::Down { at, shift, touch });
        } else {
            self.happens(Event::Up(at));
            self.happens(Event::Left);
        }
    }

    fn wheel(&mut self, by: Wheel) {
        self.input.wheel = by;
    }

    fn app(&self) -> &Watched<A> {
        &self.app
    }

    fn app_mut(&mut self) -> &mut Watched<A> {
        &mut self.app
    }

    fn told<T>(&self, read: impl FnOnce(&Heard) -> T) -> T {
        read(&self.heard)
    }
}
