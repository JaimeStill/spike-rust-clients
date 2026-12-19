//! Opens the probe's window on the screen and theme that `look` names.
use iced::Theme;
use iced_probe::app::{App, Screen};
use std::process::ExitCode;

fn main() -> ExitCode {
    let name = std::env::var("LOOK_SCREEN").unwrap_or_else(|_| "main".into());
    let screen = match name.as_str() {
        "main" => Screen::Main,
        "stock" => Screen::Stock,
        "dialog" => Screen::Dialog,
        _ => {
            eprintln!("no screen '{name}': main, stock, or dialog");
            return ExitCode::FAILURE;
        }
    };
    let theme = match std::env::var("LOOK_THEME").as_deref() {
        Ok("dark") => Theme::Dark,
        _ => Theme::Light,
    };
    let run = iced::application(
        move || App::new(screen, theme.clone()),
        App::update,
        App::view,
    )
    .title("Iced probe")
    .theme(App::theme)
    .run();
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
