//! The program's window, around eframe's.
//!
//! eframe doesn't tell its app when an accessibility tool asks for the tree anew, and an app that isn't told
//! sends only what changed since, on which AccessKit panics. So this notes it.

use crate::files::providers::{self, Picker};
use crate::{Program, bridge, files};
use eframe::egui::{Context, Id, ViewportBuilder};
use eframe::{CreationContext, EframeWinitApplication, NativeOptions, UserEvent};
use native_catalog::Resolving;
use native_frame::App;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

/// How a window starts.
#[derive(Debug)]
pub struct Options<'a> {
    /// Its title.
    pub title: &'a str,
    /// How wide and high it is.
    pub size: (f32, f32),
    /// Whether the caret stays lit, so that a picture of the window comes to rest.
    pub is_still: bool,
    /// The faces text is drawn in, each stack of the token sets resolved by the catalog, taken when the first frame
    /// is made: resolving goes on while the window and its graphics start.
    pub fonts: Resolving,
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
    /// window take the focus. The event loop activates the window with it as soon as it wakes, without waiting for
    /// a frame, which a window on another workspace or behind another doesn't get. Without one, Wayland can only be
    /// asked for the person's attention, which a compositor shows as it chooses, such as marking the window urgent;
    /// that request waits for a frame. A raise without a token leaves one still waiting where it is.
    pub fn raise(&self, token: Option<String>) {
        let has_token = token.is_some();
        if let Some(token) = token
            && let Ok(mut pending) = self.1.lock()
        {
            *pending = Some(token);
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
        // The repaint it asks for wakes the event loop, which takes the token; see `Loop::user_event`.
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
        // One sample of each pixel, and no depth. What films.rs paints by is made for the same, or the card refuses it.
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..NativeOptions::default()
    };
    let is_still = options.is_still;
    let fonts = options.fonts;
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    let context = Rc::new(OnceCell::new());
    let kept = context.clone();
    let shown = Rc::new(RefCell::new(None));
    let left = shown.clone();
    let token = Arc::new(Mutex::new(None));
    let pending = Arc::clone(&token);
    let handles = Rc::new(Cell::new(None));
    let noted = Rc::clone(&handles);
    let inner = eframe::create_native(
        options.title,
        native,
        Box::new(move |creation| {
            kept.get_or_init(|| creation.egui_ctx.clone());
            noted.set(raw_handles(creation));
            let waker = Waker(creation.egui_ctx.clone(), pending);
            let app = build(&adapter(creation), waker);
            let program = Program::new(&creation.egui_ctx, app, is_still, &fonts.feed());
            bridge::with(&creation.egui_ctx, |bridge| {
                bridge.door.has_picker = true;
                if let Some(card) = &creation.wgpu_render_state {
                    bridge.films.paint_by(card);
                }
            });
            let drops = noted
                .get()
                .and_then(|it| providers::hear(&creation.egui_ctx, it));
            Ok(Box::new(Handing {
                program: Some(program),
                _drops: drops,
                to: left,
            }))
        }),
        &events,
    );
    // The loop drops eframe's program, and so hands the app on, by the time it ends.
    let ran = events.run_app(&mut Loop {
        inner,
        context,
        token,
        handles,
        picker: Picker::default(),
    });
    let app = shown.borrow_mut().take();
    ran?;
    Ok(app)
}

/// A program that hands its app on when eframe drops it, for [`open`] to return.
struct Handing<A: App> {
    program: Option<Program<A>>,
    /// Heard for as long as the window is open.
    _drops: Option<providers::Drops>,
    to: Rc<RefCell<Option<A>>>,
}

impl<A: App> eframe::App for Handing<A> {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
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

/// The window's own handles, as the system has them, kept from its creation for as long as it is open.
pub(crate) type Handles = (RawDisplayHandle, RawWindowHandle);

fn raw_handles(creation: &CreationContext<'_>) -> Option<Handles> {
    let display = creation.display_handle().ok()?.as_raw();
    let window = creation.window_handle().ok()?.as_raw();
    Some((display, window))
}

/// Activates the window with `token` where the system has xdg-activation, and asks for attention where that fails.
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn activate(context: &Context, handles: Handles, token: &str) {
    if let Err(why) = crate::activation::activate(handles, token) {
        eprintln!("can't bring the window to the front: {why}");
        let attention = eframe::egui::UserAttentionType::Informational;
        context.send_viewport_cmd(eframe::egui::ViewportCommand::RequestUserAttention(
            attention,
        ));
    }
}

/// Elsewhere the focus asked for is the system's own way.
#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
)))]
fn activate(_context: &Context, _handles: Handles, _token: &str) {}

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
    /// The activation token a [`Waker::raise`] left, taken at the loop's next wake.
    token: Arc<Mutex<Option<String>>>,
    /// The window's handles, from its creation until it is asked to close.
    handles: Rc<Cell<Option<Handles>>>,
    picker: Picker,
}

/// Notes it where a tool asks for the tree anew, for a loop that isn't [`open`]'s, such as a phone's.
pub fn note_request(context: &Context, event: &UserEvent) {
    if let UserEvent::AccessKitActionRequest(request) = event
        && let accesskit_winit::WindowEvent::InitialTreeRequested = request.window_event
    {
        context.data_mut(|data| *data.get_temp_mut_or_default::<u64>(counter()) += 1);
    }
}

/// Notes whether Meta is held where the modifiers change, before egui is told, which has no word for it but on a Mac,
/// where it's the command key; for a loop that isn't [`open`]'s too.
pub fn note_meta(context: &Context, event: &WindowEvent) {
    if let WindowEvent::ModifiersChanged(held) = event {
        let is_held = held.state().super_key() && !context.os().is_mac();
        bridge::with(context, |bridge| bridge.note_meta(is_held));
    }
}

impl ApplicationHandler<UserEvent> for Loop<'_> {
    fn user_event(&mut self, events: &ActiveEventLoop, event: UserEvent) {
        if let Some(context) = self.context.get() {
            note_request(context, &event);
            let token = self.token.lock().ok().and_then(|mut it| it.take());
            if let (Some(token), Some(handles)) = (token, self.handles.get()) {
                activate(context, handles, &token);
            }
            if let Some(ask) = bridge::with(context, |bridge| bridge.door.picking.due()) {
                files::answer(&mut self.picker, context, ask, self.handles.get());
            }
        }
        self.inner.user_event(events, event);
    }

    fn new_events(&mut self, events: &ActiveEventLoop, cause: StartCause) {
        self.inner.new_events(events, cause);
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        self.inner.resumed(events);
    }

    // The window's handles are cleared on a close request: a later prompt that could cancel a close ("really
    // close?") must keep them, or a raise after a cancelled close is silently dropped.
    fn window_event(&mut self, events: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        // Its surface may go with the next event, so nothing activates it after this.
        if matches!(event, WindowEvent::CloseRequested | WindowEvent::Destroyed) {
            self.handles.set(None);
        }
        if let Some(context) = self.context.get() {
            note_meta(context, &event);
        }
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
        self.handles.set(None);
        self.inner.exiting(events);
    }

    fn memory_warning(&mut self, events: &ActiveEventLoop) {
        self.inner.memory_warning(events);
    }
}
