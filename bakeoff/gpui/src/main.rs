//! Opens the bake-off's screen in a window.

use std::{env, process::ExitCode, time::Duration};

use bakeoff_gpui::{
    app::{self, Bakeoff, Options},
    fixture::Screen,
};
use gpui_kit::{AppContext as _, WindowOptions, component::ThemeMode};

fn main() -> ExitCode {
    let name = env::var("LOOK_SCREEN").unwrap_or_else(|_| "main".to_owned());
    let screen: Screen = match name.parse() {
        Ok(screen) => screen,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let options = Options {
        theme: match env::var("LOOK_THEME").as_deref() {
            Ok("dark") => ThemeMode::Dark,
            _ => ThemeMode::Light,
        },
        steady: env::var_os("LOOK_SCREEN").is_some(),
        hold: env::var("LOOK_HOLD")
            .ok()
            .and_then(|seconds| seconds.parse().ok())
            .map_or(Duration::ZERO, Duration::from_secs),
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            app::init(&options, cx);
            let window = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                cx.new(|cx| Bakeoff::new(screen, options.hold, window, cx))
            });
            #[cfg(feature = "measure")]
            bakeoff_gpui::measure::start(window, cx);
            #[cfg(not(feature = "measure"))]
            gpui_kit::TaskExt::detach_and_log_err(window, cx);
        });
    ExitCode::SUCCESS
}
