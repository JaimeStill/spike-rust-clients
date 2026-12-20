//! A window without a screen, for tests.

use crate::Program;
use eframe::egui::{self, Modifiers, PointerButton, Pos2, Ui, Vec2};
use egui_kittest::Harness;
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::router::Key;
use native_toolkit::{App, Point};

/// A program that tests show, and drive with egui's events.
pub type Window<A> = Harness<'static, Option<Program<A>>>;

/// Opens one. Its program is there once this returns.
pub fn open<A: App + 'static>(size: (f32, f32), app: A) -> Window<A> {
    let mut app = Some(app);
    let show = move |ui: &mut Ui, program: &mut Option<Program<A>>| {
        if let Some(app) = app.take() {
            *program = Some(Program::new(ui.ctx(), app, true));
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

/// A [`Window`] that the toolkit's contract is kept in.
pub struct Contract<A: App>(Window<Watched<A>>);

impl<A: App> Contract<A> {
    /// Where the focus is.
    pub fn focus(&self) -> Option<&A::Id> {
        self.0.program().focus()
    }

    /// As egui-winit sends a key, which never says that it repeats.
    fn send(&mut self, key: egui::Key, pressed: bool, modifiers: Modifiers) {
        self.0.event(egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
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

    fn key(&mut self, key: Key, is_down: bool) {
        let known = match key {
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
            Key::Char(typed) => {
                let name = typed.to_uppercase().to_string();
                let Some(known) = egui::Key::from_name(&name) else {
                    return;
                };
                known
            }
        };
        self.send(known, is_down, Modifiers::NONE);
        let typed = match key {
            Key::Char(typed) => Some(typed),
            Key::Space => Some(' '),
            _ => None,
        };
        if let Some(typed) = typed.filter(|_| is_down) {
            self.0.event(egui::Event::Text(typed.to_string()));
        }
    }

    fn tab(&mut self, back: bool) {
        let modifiers = if back {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        for is_down in [true, false] {
            self.send(egui::Key::Tab, is_down, modifiers);
        }
    }

    fn button(&mut self, at: Point, is_down: bool) {
        let pos = Pos2::new(at.x, at.y);
        self.0.event(egui::Event::PointerMoved(pos));
        self.0.event(egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: is_down,
            modifiers: Modifiers::NONE,
        });
    }

    fn app(&self) -> &Watched<A> {
        &self.0.program().app
    }
}
