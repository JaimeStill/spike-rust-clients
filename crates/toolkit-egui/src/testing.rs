//! A window without a screen, for tests.

use crate::Program;
use eframe::egui::{Ui, Vec2};
use egui_kittest::Harness;
use native_toolkit::App;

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
