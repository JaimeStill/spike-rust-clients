//! eframe's application, with what it lacks on Android added through its public hooks: the safe area, the
//! keyboard, the accessibility tree's bounds, the clipboard, and an end when the activity is gone.

use std::cell::OnceCell;
use std::rc::Rc;

use eframe::egui::accesskit::Rect;
use eframe::egui::{Context, FullOutput, OutputCommand, RawInput, Ui, UiBuilder};
use eframe::{EframeWinitApplication, UserEvent};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;
use winit::window::WindowId;

use crate::insets;
use crate::keyboard::Keyboard;

/// What the shell shows, made once there is a context.
pub type Build = Box<dyn FnOnce(&Context) -> Box<dyn eframe::App>>;

/// Runs what `build` makes with the insets, the keyboard, and the clipboard connected.
pub fn run(app: AndroidApp, build: Build) -> eframe::Result {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .with_android_app(app.clone())
        .build()?;
    let context = Rc::new(OnceCell::new());
    let shared = Rc::clone(&context);
    let hooked = app.clone();
    let inner = eframe::create_native(
        "bakeoff-egui",
        eframe::NativeOptions::default(),
        Box::new(move |creation| {
            crate::log_adapter(creation);
            let _ = shared.set(creation.egui_ctx.clone());
            Ok(Box::new(Shell {
                view: build(&creation.egui_ctx),
                keyboard: Keyboard::new(hooked.clone()),
                app: hooked,
            }))
        }),
        &event_loop,
    );
    let mut waker = Waker {
        inner,
        seen: Default::default(),
        app,
        open: false,
        context,
    };
    event_loop.run_app(&mut waker)?;
    Ok(())
}

struct Shell {
    view: Box<dyn eframe::App>,
    keyboard: Keyboard,
    app: AndroidApp,
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        // egui's root covers the whole window, behind the bars as well.
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
        let safe = UiBuilder::new().max_rect(ui.ctx().content_rect());
        self.view.ui(&mut ui.new_child(safe), frame);
    }

    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        input.safe_area_insets = Some(insets::safe_area(&self.app, ctx.pixels_per_point()));
        self.keyboard.read(ctx, input);
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        // Android takes a node without bounds for an invisible one, and skips all it holds.
        // egui gives its root and its containers none.
        if let Some(tree) = &mut output.platform_output.accesskit_update {
            let window = ctx.viewport_rect();
            let bounds = Rect::new(0.0, 0.0, window.width().into(), window.height().into());
            for (_, node) in &mut tree.nodes {
                if node.bounds().is_none() {
                    node.set_bounds(bounds);
                }
            }
        }
        self.keyboard
            .write(ctx, output.platform_output.accesskit_update.as_ref());
        for command in &output.platform_output.commands {
            if let OutputCommand::CopyText(text) = command {
                crate::clipboard::copy(&self.app, text);
            }
        }
    }
}

/// Asks for a frame when the insets or the keyboard's text changed: winit wakes for both, and
/// drops them.
struct Waker<'a> {
    inner: EframeWinitApplication<'a>,
    app: AndroidApp,
    context: Rc<OnceCell<Context>>,
    seen: ([i32; 4], String),
    /// Whether there is a window. android-activity crashes when it is asked for the insets or the
    /// text while the activity is still being created.
    open: bool,
}

impl ApplicationHandler<UserEvent> for Waker<'_> {
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if !self.open {
            if destroyed(&self.app) {
                // winit neither ends its loop nor can make a second one, and Android waits for
                // this thread. A process left behind would hang when the app is opened again.
                log::info!("the activity is gone");
                std::process::exit(0);
            }
            self.inner.about_to_wait(event_loop);
            return;
        }
        let now = (
            insets::pixels(&self.app),
            format!("{:?}", self.app.text_input_state()),
        );
        if now != self.seen
            && let Some(context) = self.context.get()
        {
            log::info!("insets: {:?}", now.0);
            context.request_repaint();
            self.seen = now;
        }
        self.inner.about_to_wait(event_loop);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.inner.new_events(event_loop, cause);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.open = true;
        self.inner.resumed(event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.open = false;
        self.inner.suspended(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        if let Some(context) = self.context.get() {
            // Our toolkit sends the whole tree again only when it knows that it was asked for.
            native_egui::note_request(context, &event);
        }
        self.inner.user_event(event_loop, event);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.inner.window_event(event_loop, id, event);
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.inner.device_event(event_loop, id, event);
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.exiting(event_loop);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.memory_warning(event_loop);
    }
}

#[allow(
    unsafe_code,
    reason = "android-activity gives the virtual machine and the activity as pointers"
)]
fn destroyed(app: &AndroidApp) -> bool {
    // SAFETY: both pointers stay valid while `app` is held, which its documentation promises.
    let (machine, activity) = unsafe {
        (
            jni::JavaVM::from_raw(app.vm_as_ptr().cast()),
            app.activity_as_ptr().cast(),
        )
    };
    machine
        .attach_current_thread(|env| {
            // SAFETY: as above, and nothing here deletes the reference.
            let activity = unsafe { jni::objects::JObject::from_raw(env, activity) };
            env.call_method(
                &activity,
                jni::jni_str!("isDestroyed"),
                jni::jni_sig!("()Z"),
                &[],
            )?
            .z()
        })
        .unwrap_or(false)
}
