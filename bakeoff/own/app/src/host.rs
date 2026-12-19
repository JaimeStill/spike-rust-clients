//! The window: carries events to the program, and what it asks back.

use crate::measure::Measure;
use crate::{Options, Program};
use own_draw::{Canvas, DrawError};
use own_shell::{Compose, Event, RunError, Window};
use own_tree::Request;
use own_tree::widget::{Ime, KeyState, PointerEvent};
use std::time::Instant;

struct Host {
    program: Program,
    canvas: Canvas,
    measure: Option<Measure>,
}

/// Opens the window, and returns when it closes.
///
/// # Errors
///
/// When there is no window, or nothing can be drawn in it.
pub fn run(options: Options) -> Result<(), RunError<DrawError>> {
    let window = own_shell::Options {
        title: "Mikoshi".to_owned(),
        width: 1280.0,
        height: 720.0,
    };
    let start = |window: &mut Window| {
        let (width, height) = window.size();
        let canvas = Canvas::new(window.surface(), width, height)?;
        println!("adapter {}", canvas.adapter());
        let now = Instant::now();
        Ok(Host {
            program: Program::new(&options, (width, height), window.scale(), now),
            canvas,
            measure: options.measure.then(|| Measure::new(now)),
        })
    };
    own_shell::run(window, start, Host::handle)
}

impl Host {
    fn handle(&mut self, window: &mut Window, event: Event) -> Result<(), DrawError> {
        let ui = &mut self.program.ui;
        match event {
            Event::Draw => self.draw(window)?,
            Event::Resized { width, height } => {
                self.canvas.resize(width, height);
                ui.resize(width, height);
            }
            Event::Rescaled(scale) => ui.rescale(scale),
            Event::Focused(focused) => ui.focus_window(focused),
            Event::Key(key) => {
                let released = key.state == KeyState::Up;
                ui.key(key);
                self.resume(window, released);
            }
            Event::Pointer(pointer) => {
                let released = matches!(pointer, PointerEvent::Up(_));
                ui.pointer(pointer);
                self.resume(window, released);
            }
            Event::Compose(compose) => ui.compose(match compose {
                Compose::Started => Ime::Enabled,
                Compose::Preedit { text, cursor } => Ime::Preedit(text, cursor),
                Compose::Commit(text) => Ime::Commit(text),
                Compose::Stopped => Ime::Disabled,
            }),
            Event::Woken => ui.tick(),
            Event::AccessStarted => self.program.describe(true),
            Event::AccessStopped => self.program.describe(false),
            Event::Access(request) => ui.access(request),
            Event::CloseRequested => window.close(),
        }
        self.settle(window);
        Ok(())
    }

    fn resume(&mut self, window: &Window, released: bool) {
        if released && self.program.is_live() {
            self.program.resume(Instant::now());
            window.request_draw();
        }
    }

    fn draw(&mut self, window: &mut Window) -> Result<(), DrawError> {
        let started = Instant::now();
        let more = self.program.poll(started);
        self.settle(window);
        let (scene, update) = self.program.ui.draw();
        let built = started.elapsed();
        if let Some(update) = update {
            window.update_access(update);
        }
        let drawn = self.canvas.present(&scene, || window.before_present())?;
        if let Some(measure) = &mut self.measure
            && let Some(drawn) = drawn
        {
            measure.frame(Instant::now(), built + drawn, self.program.is_live());
        }
        if more || self.measure.as_ref().is_some_and(Measure::waits) {
            window.request_draw();
        }
        Ok(())
    }

    fn settle(&mut self, window: &mut Window) {
        loop {
            let (requests, outcomes) = self.program.settle();
            for outcome in outcomes {
                println!("{outcome}");
            }
            if requests.is_empty() {
                break;
            }
            for request in requests {
                self.grant(window, request);
            }
        }
        window.wake_at(self.program.ui.deadline());
    }

    fn grant(&mut self, window: &mut Window, request: Request) {
        match request {
            Request::Draw => window.request_draw(),
            Request::Composing(allowed) => window.set_composing(allowed),
            Request::Caret(at) => window.set_caret(at.x0, at.y0, at.width(), at.height()),
            Request::Copy(text) => {
                window.copy(text);
            }
            Request::Paste => {
                if let Some(text) = window.paste() {
                    self.program.ui.paste(text);
                }
            }
            Request::Cursor(cursor) => window.set_cursor(cursor),
            // The program has answered these.
            Request::Action(..) | Request::CopySelection => {}
        }
    }
}
