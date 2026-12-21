//! The desktop entrypoint: it owns the process, reads the facts that are the process's own, hands them to the
//! composition root, and exits with the code its run returns.
//!
//! `MIKOSHI_URL` names the service, by default this experiment's own at `http://127.0.0.1:18080/api`.
//! `LOOK_THEME=dark` says the system's scheme is dark, as the look harness sets it.

use std::path::PathBuf;
use std::process::ExitCode;

use mikoshi_app::root::{self, Entry, Outcome};
use native_components::tokens::Source;
use native_sdk::folders::{Folders, system_data};

const NAME: &str = "mikoshi";
const OWN: &str = "http://127.0.0.1:18080/api";

fn main() -> ExitCode {
    let Some(folders) = Folders::of(NAME) else {
        eprintln!("mikoshi: this system doesn't say where a person's files are");
        return ExitCode::FAILURE;
    };
    let mut sets: Vec<(Source, PathBuf)> = system_data(NAME)
        .into_iter()
        .map(|it| (Source::System, it.join("themes")))
        .collect();
    sets.push((Source::Person, folders.data.join("themes")));
    let entry = Entry {
        service: std::env::var("MIKOSHI_URL").unwrap_or_else(|_| OWN.to_owned()),
        dark: std::env::var("LOOK_THEME").as_deref() == Ok("dark"),
        folders,
        sets,
    };
    match root::run(entry) {
        Outcome::Closed | Outcome::HandedOver => ExitCode::SUCCESS,
        Outcome::Failed(why) => {
            eprintln!("mikoshi: {why}");
            ExitCode::FAILURE
        }
    }
}
