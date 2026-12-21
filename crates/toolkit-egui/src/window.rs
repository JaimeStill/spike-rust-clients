//! The program's window, around eframe's.
//!
//! eframe doesn't tell its app when an accessibility tool asks for the tree anew, and an app that isn't told
//! sends only what changed since, on which AccessKit panics. So this notes it.

use crate::Program;
use eframe::egui::{Context, Id, ViewportBuilder};
use eframe::{CreationContext, EframeWinitApplication, NativeOptions, UserEvent};
use native_toolkit::App;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

/// How a window starts.
#[derive(Clone, Copy, Debug)]
pub struct Options<'a> {
    /// Its title.
    pub title: &'a str,
    /// How wide and high it is.
    pub size: (f32, f32),
    /// Whether the caret stays lit, so that a picture of the window comes to rest.
    pub is_still: bool,
}

/// Reaches an open window from any thread: to have it draw again, or to bring it to the front.
#[derive(Clone, Debug)]
pub struct Waker(Context, Arc<Mutex<Option<String>>>);

impl Waker {
    /// Has the window draw another frame soon. It never blocks.
    pub fn wake(&self) {
        self.0.request_repaint();
    }

    /// Closes the window, as the person closing it would: for the system's request that the program stop.
    pub fn close(&self) {
        self.0
            .send_viewport_cmd(eframe::egui::ViewportCommand::Close);
        self.0.request_repaint();
    }

    /// Brings the window to the front, as when a second launch hands over to it.
    ///
    /// `token` is the launch's activation token (`XDG_ACTIVATION_TOKEN`), with which a Wayland compositor lets a
    /// window take the focus; the next frame activates the window with it. Without one, Wayland can only be asked
    /// for the person's attention, which a compositor shows as it chooses, such as marking the window urgent.
    pub fn raise(&self, token: Option<String>) {
        let has_token = token.is_some();
        if let Ok(mut pending) = self.1.lock() {
            *pending = token;
        }
        self.0
            .send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
        if !has_token {
            let attention = eframe::egui::UserAttentionType::Informational;
            self.0
                .send_viewport_cmd(eframe::egui::ViewportCommand::RequestUserAttention(
                    attention,
                ));
        }
        self.0.request_repaint();
    }
}

/// Opens a window, and returns what it showed once it has closed, so that its owner can shut it down: `None` where
/// the system had dropped it already. `build` makes what it shows, from the name of what draws it and the window's
/// [`Waker`].
///
/// # Errors
///
/// If there is no display, or nothing to draw with.
pub fn open<A: App + 'static>(
    options: Options<'_>,
    build: impl FnOnce(&str, Waker) -> A + 'static,
) -> eframe::Result<Option<A>> {
    let native = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(options.title)
            .with_inner_size([options.size.0, options.size.1])
            .with_min_inner_size([320.0, 240.0]),
        ..NativeOptions::default()
    };
    let is_still = options.is_still;
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    let context = Rc::new(OnceCell::new());
    let kept = context.clone();
    let shown = Rc::new(RefCell::new(None));
    let left = shown.clone();
    let token = Arc::new(Mutex::new(None));
    let pending = Arc::clone(&token);
    let inner = eframe::create_native(
        options.title,
        native,
        Box::new(move |creation| {
            kept.get_or_init(|| creation.egui_ctx.clone());
            let waker = Waker(creation.egui_ctx.clone(), pending);
            let app = build(&adapter(creation), waker);
            let program = Program::new(&creation.egui_ctx, app, is_still);
            Ok(Box::new(Handing {
                program: Some(program),
                to: left,
                token,
            }))
        }),
        &events,
    );
    // The loop drops eframe's program, and so hands the app on, by the time it ends.
    let ran = events.run_app(&mut Loop { inner, context });
    let app = shown.borrow_mut().take();
    ran?;
    Ok(app)
}

/// A program that hands its app on when eframe drops it, for [`open`] to return.
struct Handing<A: App> {
    program: Option<Program<A>>,
    to: Rc<RefCell<Option<A>>>,
    /// The activation token a [`Waker::raise`] left for the next frame.
    token: Arc<Mutex<Option<String>>>,
}

impl<A: App> eframe::App for Handing<A> {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, frame: &mut eframe::Frame) {
        let token = self.token.lock().ok().and_then(|mut it| it.take());
        if let Some(token) = token {
            activate(ui.ctx(), frame, &token);
        }
        if let Some(program) = &mut self.program {
            program.show(ui);
        }
    }
}

impl<A: App> Drop for Handing<A> {
    fn drop(&mut self) {
        if let Some(program) = self.program.take() {
            *self.to.borrow_mut() = Some(program.app);
        }
    }
}

/// Activates the window with `token` where the system has xdg-activation, and asks for attention where that fails.
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn activate(context: &Context, frame: &eframe::Frame, token: &str) {
    match crate::activation::activate(frame, token) {
        Ok(_) => {}
        Err(why) => {
            eprintln!("can't bring the window to the front: {why}");
            let attention = eframe::egui::UserAttentionType::Informational;
            context.send_viewport_cmd(eframe::egui::ViewportCommand::RequestUserAttention(
                attention,
            ));
        }
    }
}

/// Elsewhere the focus asked for is the system's own way.
#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
)))]
fn activate(_context: &Context, _frame: &eframe::Frame, _token: &str) {}

fn adapter(creation: &CreationContext<'_>) -> String {
    let state = creation.wgpu_render_state.as_ref();
    state.map_or_else(
        || "no adapter".to_owned(),
        |state| {
            let info = state.adapter.get_info();
            format!("{} ({:?}), {}", info.name, info.backend, info.driver_info)
        },
    )
}

/// How often an accessibility tool has asked for the tree.
pub(crate) fn times_tree_requested(ctx: &Context) -> u64 {
    ctx.data(|data| data.get_temp(counter())).unwrap_or(0)
}

fn counter() -> Id {
    Id::unique("times an accessibility tool asked for the tree")
}

/// eframe's program, which passes every event on and notes one kind.
struct Loop<'a> {
    inner: EframeWinitApplication<'a>,
    context: Rc<OnceCell<Context>>,
}

/// Notes it where a tool asks for the tree anew, for a loop that isn't [`open`]'s, such as a phone's.
pub fn note_request(context: &Context, event: &UserEvent) {
    if let UserEvent::AccessKitActionRequest(request) = event
        && let accesskit_winit::WindowEvent::InitialTreeRequested = request.window_event
    {
        context.data_mut(|data| *data.get_temp_mut_or_default::<u64>(counter()) += 1);
    }
}

impl ApplicationHandler<UserEvent> for Loop<'_> {
    fn user_event(&mut self, events: &ActiveEventLoop, event: UserEvent) {
        if let Some(context) = self.context.get() {
            note_request(context, &event);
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
