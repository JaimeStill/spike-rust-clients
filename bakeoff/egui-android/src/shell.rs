//! eframe's application, with what it lacks on Android added through its public hooks.

use std::cell::OnceCell;
use std::rc::Rc;

use bakeoff_egui::ui::{Options, Sample};
use eframe::egui::{Context, FullOutput, RawInput, Ui};
use eframe::{EframeWinitApplication, UserEvent};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;
use winit::window::WindowId;

use crate::insets;
use crate::keyboard::Keyboard;

/// Runs the sample with the insets and the keyboard connected.
pub fn run(app: AndroidApp, options: Options) -> eframe::Result {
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
                sample: Sample::new(&creation.egui_ctx, options),
                keyboard: Keyboard::new(hooked.clone()),
                app: hooked,
            }))
        }),
        &event_loop,
    );
    let mut waker = Waker {
        inner,
        seen: (insets::pixels(&app), String::new()),
        app,
        context,
    };
    event_loop.run_app(&mut waker)?;
    Ok(())
}

struct Shell {
    sample: Sample,
    keyboard: Keyboard,
    app: AndroidApp,
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.sample.ui(ui, frame);
    }

    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        input.safe_area_insets = Some(insets::safe_area(&self.app, ctx.pixels_per_point()));
        self.keyboard.read(ctx, input);
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        self.keyboard
            .write(ctx, output.platform_output.accesskit_update.as_ref());
    }
}

/// Asks for a frame when the insets or the keyboard's text changed: winit wakes for both, and
/// drops them.
struct Waker<'a> {
    inner: EframeWinitApplication<'a>,
    app: AndroidApp,
    context: Rc<OnceCell<Context>>,
    seen: ([i32; 4], String),
}

impl ApplicationHandler<UserEvent> for Waker<'_> {
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = (
            insets::pixels(&self.app),
            format!("{:?}", self.app.text_input_state()),
        );
        if now != self.seen
            && let Some(context) = self.context.get()
        {
            context.request_repaint();
            self.seen = now;
        }
        self.inner.about_to_wait(event_loop);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.inner.new_events(event_loop, cause);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.resumed(event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.inner.suspended(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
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
