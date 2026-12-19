//! Opens the window on the screen and theme that `look` names.
use bakeoff_iced::ui::app::{App, Screen, Setup};
use bakeoff_iced::ui::bench::Job;
use std::env::var;
use std::process::ExitCode;

fn main() -> ExitCode {
    let named = var("LOOK_SCREEN");
    let name = named.as_deref().unwrap_or("main");
    let Some((_, screen)) = Screen::ALL.into_iter().find(|screen| screen.0 == name) else {
        eprintln!(
            "no screen '{name}': {}",
            Screen::ALL.map(|s| s.0).join(", ")
        );
        return ExitCode::FAILURE;
    };
    let number = |name| var(name).ok().and_then(|n| n.parse().ok());
    let setup = Setup {
        dark: var("LOOK_THEME").as_deref() == Ok("dark"),
        still: named.is_ok(),
        job: Job::from_env(),
        copies: number("BENCH_COPIES").unwrap_or(0),
        split: var("BENCH_SPLIT").is_ok(),
        hold: number("HOLD"),
        ..Setup::new(screen)
    };
    #[cfg(feature = "measure")]
    bakeoff_iced::ui::bench::profile::start();

    let run = iced::application(move || App::new(setup), App::update, App::view)
        .title("Mikoshi in Iced")
        .theme(App::theme)
        .subscription(App::subscription)
        .run();
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
