//! Opens the sample on the screen `LOOK_SCREEN` names, in the theme `LOOK_THEME` names.
//!
//! `SAMPLE_MEASURE` is `scroll`, `live`, or `rest`. `SAMPLE_SYSTEM_FONTS` leaves the bundled fonts
//! out, and `SAMPLE_LOCALE` picks between the system's Chinese and Japanese fonts. `SAMPLE_HOLD`
//! stops a live answer at that many characters, until a key or a button is let go.

use std::env;
use std::process::ExitCode;

use bakeoff_egui::model::screen::Screen;
use bakeoff_egui::ui::{Measure, Options, Sample};
use eframe::egui::{Theme, ViewportBuilder};

fn main() -> ExitCode {
    let outcome = options().and_then(|options| {
        let native = eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_title("Mikoshi")
                .with_inner_size([1280.0, 720.0])
                .with_min_inner_size([360.0, 320.0]),
            ..Default::default()
        };
        eframe::run_native(
            "bakeoff-egui",
            native,
            Box::new(|creation| Ok(Box::new(Sample::new(&creation.egui_ctx, options)))),
        )
        .map_err(|fault| fault.to_string())
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("bakeoff-egui: {fault}");
            ExitCode::FAILURE
        }
    }
}

fn options() -> Result<Options, String> {
    let screen = env::var("LOOK_SCREEN").ok();
    Ok(Options {
        blink: screen.is_none(),
        screen: screen.map_or(Ok(Screen::Main), |name| name.parse())?,
        theme: match env::var("LOOK_THEME").as_deref() {
            Ok("light") => Some(Theme::Light),
            Ok("dark") => Some(Theme::Dark),
            Ok(name) => return Err(format!("no theme '{name}'")),
            Err(_) => None,
        },
        system_fonts_only: env::var_os("SAMPLE_SYSTEM_FONTS").is_some(),
        locale: env::var("SAMPLE_LOCALE").ok(),
        hold: match env::var("SAMPLE_HOLD") {
            Ok(count) => Some(count.parse().map_err(|_| format!("no number '{count}'"))?),
            Err(_) => None,
        },
        measure: match env::var("SAMPLE_MEASURE").as_deref() {
            Ok("scroll") => Some(Measure::Scroll),
            Ok("live") => Some(Measure::Live),
            Ok("rest") => Some(Measure::Rest),
            Ok(name) => return Err(format!("nothing to measure called '{name}'")),
            Err(_) => None,
        },
    })
}
