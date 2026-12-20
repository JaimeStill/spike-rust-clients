//! A window without a screen, for tests.

use crate::Program;
use eframe::egui::{
    self, Context, Event, FullOutput, ImeEvent, Modifiers, MouseWheelSource, MouseWheelUnit,
    Plugin, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase, Ui, Vec2,
};
use egui_kittest::Harness;
use native_toolkit::contract::{Driver, Heard, Watched};
use native_toolkit::router::{self, Key};
use native_toolkit::{App, Point, Wheel};

/// A program that tests show, and drive with egui's events.
pub type Window<A> = Harness<'static, Option<Program<A>>>;

/// Opens one. Its program is there once this returns.
pub fn open<A: App + 'static>(size: (f32, f32), app: A) -> Window<A> {
    let mut app = Some(app);
    let show = move |ui: &mut Ui, program: &mut Option<Program<A>>| {
        if let Some(app) = app.take() {
            *program = Some(Program::new(ui.ctx(), app, true));
            ui.ctx().add_plugin(Ears::default());
            // The fonts are there from the next frame on.
            ui.ctx().request_repaint();
        } else if let Some(program) = program {
            program.show(ui);
        }
    };
    let mut window = Harness::builder()
        .with_size(Vec2::from(size))
        .with_step_dt(0.016)
        .with_max_steps(5000)
        .allow_missing_glyphs()
        .build_ui_state(show, None);
    window.run_steps(3);
    window
}

/// Reaches the program in a [`Window`].
pub trait Shown<A: App> {
    /// The program, and where its focus is.
    ///
    /// # Panics
    ///
    /// If the window isn't one that [`open`] made.
    fn program(&self) -> &Program<A>;
    /// The program, to change.
    ///
    /// # Panics
    ///
    /// If the window isn't one that [`open`] made.
    fn app(&mut self) -> &mut A;
}

impl<A: App> Shown<A> for Window<A> {
    fn program(&self) -> &Program<A> {
        let program = self.state().as_ref();
        program.unwrap_or_else(|| panic!("the program starts in the first frame"))
    }

    fn app(&mut self) -> &mut A {
        let program = self.state_mut().as_mut();
        let program = program.unwrap_or_else(|| panic!("the program starts in the first frame"));
        &mut program.app
    }
}

/// A [`Window`] that the toolkit's contract is kept in, driven with the events that egui-winit sends.
pub struct Contract<A: App>(pub Window<Watched<A>>);

/// Hears what egui hands on to accessibility tools.
#[derive(Default)]
struct Ears(Heard);

impl Plugin for Ears {
    fn debug_name(&self) -> &'static str {
        "ears"
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        if let Some(update) = &output.platform_output.accesskit_update {
            self.0.hear(update.nodes.iter().cloned(), update.focus);
        }
    }
}

fn pos(at: Point) -> Pos2 {
    Pos2::new(at.x, at.y)
}

/// egui's name for a key.
fn known(key: Key) -> Option<egui::Key> {
    Some(match key {
        Key::Enter => egui::Key::Enter,
        Key::Space => egui::Key::Space,
        Key::Escape => egui::Key::Escape,
        Key::Up => egui::Key::ArrowUp,
        Key::Down => egui::Key::ArrowDown,
        Key::Left => egui::Key::ArrowLeft,
        Key::Right => egui::Key::ArrowRight,
        Key::Home => egui::Key::Home,
        Key::End => egui::Key::End,
        Key::PageUp => egui::Key::PageUp,
        Key::PageDown => egui::Key::PageDown,
        Key::Char(typed) => return egui::Key::from_name(&typed.to_uppercase().to_string()),
    })
}

impl<A: App> Contract<A> {
    /// Adds to what the next frame gets. egui's harness would show a frame for each event.
    fn event(&mut self, event: Event) {
        self.0.input_mut().events.push(event);
    }
}

impl<A: App + 'static> Driver<A> for Contract<A> {
    fn open(size: (f32, f32), app: Watched<A>) -> Self {
        Self(open(size, app))
    }

    fn frame(&mut self) {
        self.0.step();
    }

    fn resize(&mut self, size: (f32, f32)) {
        self.0.set_size(size.into());
    }

    fn key(&mut self, key: Key, held: router::Modifiers, is_down: bool) {
        let modifiers = Modifiers {
            alt: held.alt,
            ctrl: held.control,
            shift: held.shift,
            mac_cmd: false,
            command: held.control,
        };
        if key == Key::Char('c') && held.control {
            // It says what the keys mean, and not which they were.
            if is_down {
                self.event(Event::Copy);
            }
            return;
        }
        if let Some(key) = known(key) {
            self.event(Event::Key {
                key,
                physical_key: None,
                pressed: is_down,
                // It never says that a key repeats.
                repeat: false,
                modifiers,
            });
        }
        let typed = match key {
            Key::Char(typed) => Some(typed),
            Key::Space => Some(' '),
            _ => None,
        };
        let is_typing = is_down && !held.control && !held.alt;
        if let Some(typed) = typed.filter(|_| is_typing) {
            self.event(Event::Text(typed.to_string()));
        }
    }

    fn tab(&mut self, back: bool) {
        let modifiers = if back {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        for pressed in [true, false] {
            self.event(Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
    }

    fn text(&mut self, text: &str) {
        self.event(Event::Text(text.to_owned()));
    }

    fn compose(&mut self, text: &str) {
        for text in [text, ""] {
            self.event(Event::Ime(ImeEvent::Preedit {
                text: text.to_owned(),
                active_range_chars: None,
            }));
        }
        self.event(Event::Ime(ImeEvent::Commit(text.to_owned())));
        for is_down in [true, false] {
            self.key(Key::Enter, router::Modifiers::NONE, is_down);
        }
    }

    fn point(&mut self, at: Point) {
        self.event(Event::PointerMoved(pos(at)));
    }

    fn button(&mut self, at: Point, shift: bool, is_down: bool) {
        self.event(Event::PointerButton {
            pos: pos(at),
            button: PointerButton::Primary,
            pressed: is_down,
            modifiers: if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            },
        });
    }

    fn finger(&mut self, at: Point, is_down: bool) {
        self.event(Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(0),
            phase: if is_down {
                TouchPhase::Start
            } else {
                TouchPhase::End
            },
            pos: pos(at),
            force: None,
        });
        // It sends what a pointer would do beside it.
        if is_down {
            self.point(at);
        }
        self.button(at, false, is_down);
        if !is_down {
            self.event(Event::PointerGone);
        }
    }

    fn wheel(&mut self, by: Wheel) {
        for (unit, by) in [
            (MouseWheelUnit::Line, by.lines),
            (MouseWheelUnit::Point, by.points),
        ] {
            self.event(Event::MouseWheel {
                unit,
                delta: Vec2::new(0.0, by),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            });
        }
    }

    fn app(&self) -> &Watched<A> {
        &self.0.program().app
    }

    fn app_mut(&mut self) -> &mut Watched<A> {
        self.0.app()
    }

    fn told<T>(&self, read: impl FnOnce(&Heard) -> T) -> T {
        read(&self.0.ctx.plugin::<Ears>().lock().0)
    }
}
