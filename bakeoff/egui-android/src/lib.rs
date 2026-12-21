//! Opens the egui sample on Android.
//!
//! It reads system properties, as Android gives an app no environment: `debug.bakeoff.screen` and
//! `debug.bakeoff.theme` stand for `LOOK_SCREEN` and `LOOK_THEME`. With `debug.bakeoff.shell` set
//! to `1` it adds what `insets.rs` and `keyboard.rs` do, which eframe and winit leave out.
//! Without it, the sample runs on eframe alone. `debug.bakeoff.app` set to `transcript` shows the fixture's
//! answer in our transcript component instead, on our toolkit, with the shell.

#![cfg(target_os = "android")]

mod clipboard;
mod insets;
mod keyboard;
mod shell;
mod transcript;

use android_system_properties::AndroidSystemProperties;
use bakeoff_egui::model::screen::Screen;
use bakeoff_egui::ui::{Options, Sample};
use eframe::egui::Theme;
use winit::platform::android::activity::AndroidApp;

#[allow(
    unsafe_code,
    reason = "android-activity finds the entry point by its unmangled name"
)]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("bakeoff")
            .with_max_level(log::LevelFilter::Info),
    );
    let properties = AndroidSystemProperties::new();
    let property = |name: &str| {
        properties
            .get(&format!("debug.bakeoff.{name}"))
            .filter(|value| !value.is_empty())
    };
    let options = Options {
        screen: property("screen")
            .and_then(|name| name.parse().ok())
            .unwrap_or(Screen::Main),
        theme: match property("theme").as_deref() {
            Some("light") => Some(Theme::Light),
            Some("dark") => Some(Theme::Dark),
            _ => None,
        },
        blink: false,
        system_fonts_only: false,
        locale: property("locale"),
        hold: None,
        earlier: 0,
        split: false,
        skip: false,
        measure: None,
    };
    let with_shell = property("shell").as_deref() == Some("1");
    let is_ours = property("app").as_deref() == Some("transcript");
    log::info!("starting, shell {with_shell}, transcript {is_ours}");
    let outcome = if is_ours {
        let dark = options.theme == Some(Theme::Dark);
        shell::run(
            app,
            Box::new(move |ctx| {
                let reading = transcript::Reading::new(ctx, dark);
                // The shipped default's stacks, resolved among the system's faces.
                let tokens = native_components::tokens::Sets::shipped();
                let choice = native_components::tokens::Choice::default();
                let light = native_components::tokens::Scheme::Light;
                let letters = tokens.map(|sets| sets.resolve(&choice, light).letters);
                let stacks = letters
                    .map(|it| vec![it.ui, it.body, it.code])
                    .unwrap_or_default();
                let desktop = native_catalog::Desktop::default();
                let fonts = native_catalog::Fonts::read(&[], desktop).feed(stacks);
                Box::new(native_egui::Program::new(ctx, reading, false, &fonts))
            }),
        )
    } else if with_shell {
        shell::run(
            app,
            Box::new(move |ctx| Box::new(Sample::new(ctx, options))),
        )
    } else {
        run_plain(app, options)
    };
    log::info!("ended: {outcome:?}");
}

fn run_plain(app: AndroidApp, options: Options) -> eframe::Result {
    let native = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    eframe::run_native(
        "bakeoff-egui",
        native,
        Box::new(|creation| {
            log_adapter(creation);
            Ok(Box::new(Sample::new(&creation.egui_ctx, options)))
        }),
    )
}

fn log_adapter(creation: &eframe::CreationContext<'_>) {
    if let Some(render) = &creation.wgpu_render_state {
        log::info!("adapter {:?}", render.adapter.get_info());
    }
}
