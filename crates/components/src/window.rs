//! The program's window, around eframe's.

use eframe::egui::{Context, Id, ViewportBuilder};
use eframe::{App, EframeWinitApplication, NativeOptions, UserEvent};
use std::cell::OnceCell;
use std::rc::Rc;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

/// Opens a window, and returns when it has closed. `build` makes what it shows.
///
/// A program with a [`crate::Transcript`] opens its window here and not through eframe. eframe doesn't
/// tell its app when an accessibility tool asks for the tree anew, and a transcript that isn't told
/// sends only what changed since, on which AccessKit panics.
///
/// # Errors
///
/// If there is no display, or nothing to draw with.
pub fn open<A: App + 'static>(
    title: &str,
    size: [f32; 2],
    build: impl FnOnce(&Context) -> A + 'static,
) -> eframe::Result {
    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(size)
            .with_min_inner_size([320.0, 240.0]),
        ..NativeOptions::default()
    };
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    let context = Rc::new(OnceCell::new());
    let kept = context.clone();
    let inner = eframe::create_native(
        title,
        options,
        Box::new(move |creation| {
            kept.get_or_init(|| creation.egui_ctx.clone());
            Ok(Box::new(build(&creation.egui_ctx)))
        }),
        &events,
    );
    events.run_app(&mut Program { inner, context })?;
    Ok(())
}

/// How often an accessibility tool has asked for the tree.
pub fn times_tree_requested(ctx: &Context) -> u64 {
    ctx.data(|data| data.get_temp(counter())).unwrap_or(0)
}

fn counter() -> Id {
    Id::unique("times an accessibility tool asked for the tree")
}

/// eframe's program, which passes every event on and notes one kind.
struct Program<'a> {
    inner: EframeWinitApplication<'a>,
    context: Rc<OnceCell<Context>>,
}

impl ApplicationHandler<UserEvent> for Program<'_> {
    fn user_event(&mut self, events: &ActiveEventLoop, event: UserEvent) {
        if let UserEvent::AccessKitActionRequest(request) = &event
            && let accesskit_winit::WindowEvent::InitialTreeRequested = request.window_event
            && let Some(context) = self.context.get()
        {
            context.data_mut(|data| *data.get_temp_mut_or_default::<u64>(counter()) += 1);
        }
        self.inner.user_event(events, event);
    }

    fn new_events(&mut self, events: &ActiveEventLoop, cause: StartCause) {
        self.inner.new_events(events, cause);
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        self.inner.resumed(events);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        self.inner.window_event(events, window, event);
    }

    fn device_event(&mut self, events: &ActiveEventLoop, device: DeviceId, event: DeviceEvent) {
        self.inner.device_event(events, device, event);
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.inner.about_to_wait(events);
    }

    fn suspended(&mut self, events: &ActiveEventLoop) {
        self.inner.suspended(events);
    }

    fn exiting(&mut self, events: &ActiveEventLoop) {
        self.inner.exiting(events);
    }

    fn memory_warning(&mut self, events: &ActiveEventLoop) {
        self.inner.memory_warning(events);
    }
}
