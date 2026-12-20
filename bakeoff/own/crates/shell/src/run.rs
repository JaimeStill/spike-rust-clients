//! The event loop.

use crate::{Accepting, Compose, Event, Window};
use std::fmt;
use std::sync::Arc;
use std::time::Instant;
use ui_events_winit::{WindowEventReducer, WindowEventTranslation};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{Ime, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

/// What the window starts as.
#[derive(Clone, Debug)]
pub struct Options {
    /// The title, which is also the window's name to accessibility tools.
    pub title: String,
    /// The width in logical units.
    pub width: f64,
    /// The height in logical units.
    pub height: f64,
}

/// Why the program ended before its window closed.
#[derive(Debug)]
pub enum RunError<E> {
    /// The system gave no window.
    Window(String),
    /// The program stopped.
    Program(E),
}

impl<E: fmt::Display> fmt::Display for RunError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Window(why) => write!(f, "the system gave no window: {why}"),
            Self::Program(fault) => fault.fmt(f),
        }
    }
}

impl<E: std::error::Error> std::error::Error for RunError<E> {}

/// Opens a window, builds the program with `start`, and hands it every event until the window closes.
///
/// # Errors
///
/// When the system gives no window, or the first time the program returns an error.
pub fn run<S, E>(
    options: Options,
    start: impl FnOnce(&mut Window) -> Result<S, E>,
    handle: impl FnMut(&mut S, &mut Window, Event) -> Result<(), E>,
) -> Result<(), RunError<E>> {
    let window_fault = |fault: winit::error::EventLoopError| RunError::Window(fault.to_string());
    let event_loop = EventLoop::<accesskit_winit::Event>::with_user_event()
        .build()
        .map_err(window_fault)?;
    let mut runner = Runner {
        options,
        proxy: event_loop.create_proxy(),
        start: Some(start),
        handle,
        open: None,
        reducer: WindowEventReducer::default(),
        accepting: Accepting::default(),
        fault: None,
    };
    event_loop.run_app(&mut runner).map_err(window_fault)?;
    runner.fault.map_or(Ok(()), Err)
}

struct Runner<S, E, F, H> {
    options: Options,
    proxy: EventLoopProxy<accesskit_winit::Event>,
    start: Option<F>,
    handle: H,
    open: Option<(Window, S)>,
    reducer: WindowEventReducer,
    accepting: Accepting,
    fault: Option<RunError<E>>,
}

impl<S, E, F, H> Runner<S, E, F, H>
where
    F: FnOnce(&mut Window) -> Result<S, E>,
    H: FnMut(&mut S, &mut Window, Event) -> Result<(), E>,
{
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), RunError<E>> {
        let Some(start) = self.start.take() else {
            return Ok(());
        };
        // AccessKit must attach while the window is hidden.
        let attributes = winit::window::Window::default_attributes()
            .with_title(&self.options.title)
            .with_inner_size(LogicalSize::new(self.options.width, self.options.height))
            .with_visible(false);
        let window = event_loop
            .create_window(attributes)
            .map_err(|fault| RunError::Window(fault.to_string()))?;
        let adapter = accesskit_winit::Adapter::with_event_loop_proxy(
            event_loop,
            &window,
            self.proxy.clone(),
        );
        let mut window = Window {
            window: Arc::new(window),
            adapter,
            clipboard: arboard::Clipboard::new().ok(),
            wake: None,
            closing: false,
        };
        let state = start(&mut window).map_err(RunError::Program)?;
        window.window.set_visible(true);
        window.request_draw();
        self.open = Some((window, state));
        Ok(())
    }

    fn send(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        let Some((window, state)) = &mut self.open else {
            return;
        };
        if let Err(fault) = (self.handle)(state, window, event) {
            self.fault = Some(RunError::Program(fault));
            event_loop.exit();
        } else if window.closing {
            // On some systems the input method's state outlives the window unless it is ended.
            window.set_composing(false);
            event_loop.exit();
        }
    }

    fn translate(&mut self, event: WindowEvent) -> Option<Event> {
        let (window, _) = self.open.as_mut()?;
        window.adapter.process_event(&window.window, &event);
        let now = Instant::now();
        Some(match event {
            WindowEvent::CloseRequested => Event::CloseRequested,
            WindowEvent::RedrawRequested => Event::Draw,
            WindowEvent::Focused(focused) => Event::Focused(focused),
            WindowEvent::Resized(size) => Event::Resized {
                width: size.width,
                height: size.height,
            },
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => Event::Rescaled(scale_factor),
            WindowEvent::Ime(ime) => {
                let event = match ime {
                    Ime::Enabled => Compose::Started,
                    Ime::Preedit(text, cursor) => Compose::Preedit { text, cursor },
                    Ime::Commit(text) => Compose::Commit(text),
                    Ime::Disabled => Compose::Stopped,
                };
                self.accepting.compose(&event, now);
                Event::Compose(event)
            }
            // The system makes these up for keys held while the window gains the keyboard.
            WindowEvent::KeyboardInput {
                is_synthetic: true, ..
            } => return None,
            other => match self.reducer.reduce(window.window.scale_factor(), &other)? {
                WindowEventTranslation::Keyboard(key) => {
                    if self.accepting.takes(&key, now) {
                        return None;
                    }
                    Event::Key(key)
                }
                WindowEventTranslation::Pointer(pointer) => Event::Pointer(pointer),
            },
        })
    }
}

impl<S, E, F, H> ApplicationHandler<accesskit_winit::Event> for Runner<S, E, F, H>
where
    F: FnOnce(&mut Window) -> Result<S, E>,
    H: FnMut(&mut S, &mut Window, Event) -> Result<(), E>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(fault) = self.open(event_loop) {
            self.fault = Some(fault);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(event) = self.translate(event) {
            self.send(event_loop, event);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: accesskit_winit::Event) {
        let event = match event.window_event {
            accesskit_winit::WindowEvent::InitialTreeRequested => Event::AccessStarted,
            accesskit_winit::WindowEvent::ActionRequested(request) => Event::Access(request),
            accesskit_winit::WindowEvent::AccessibilityDeactivated => Event::AccessStopped,
        };
        self.send(event_loop, event);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, _: StartCause) {
        let due = self.open.as_mut().is_some_and(|(window, _)| {
            window
                .wake
                .take_if(|time| *time <= Instant::now())
                .is_some()
        });
        if due {
            self.send(event_loop, Event::Woken);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let wake = self.open.as_ref().and_then(|(window, _)| window.wake);
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
