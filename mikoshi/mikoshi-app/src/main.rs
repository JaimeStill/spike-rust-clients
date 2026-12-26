//! The desktop entrypoint: it owns the process, reads the facts that are the process's own, hands them to the
//! composition root, and leaves by [`root::leave`] with the code its run returns. `main` can't return, so there is no
//! other way out of it, and a panic goes that way too.
//!
//! Before all of that it asks whether it was started for a PDF, by a copy of itself that shows one: then it draws one page
//! and ends, with no window and none of these facts (`docs/decisions/0016-pdf.md`).
//!
//! `MIKOSHI_URL` names the service, by default this experiment's own at `http://127.0.0.1:18080/api`, a development
//! address that a shipped program must not fall back on. The access travels with the address: write at this
//! experiment's own alone, and read-only anywhere else. `MIKOSHI_READ_ONLY`, set to anything, makes it read-only
//! there too: it only ever takes away.
//! `XDG_ACTIVATION_TOKEN` is the launcher's token for this launch to take the focus with, which a second launch
//! passes on to the running copy (freedesktop's startup notification); it is removed from the environment, as the
//! specification asks, so that nothing this starts inherits it.
//! `LOOK_THEME`, `dark` or `light`, stands in for the scheme the system prefers, as the look harness sets it, and
//! `LOOK_AT`, such as `/contexts/<id>`, for a person's going there, in a development build alone. Without it the app opens where it was left, and the first time at the root.

use std::panic::catch_unwind;
use std::path::PathBuf;

use mikoshi_app::root::{self, Entry, OWN, Outcome, access_to};
use mikoshi_screens::scheme_named;
use mikoshi_state::location::Location;
use native_catalog::Source;
use native_http::folders::{Folders, downloads, system_data};

const NAME: &str = "mikoshi";
/// What a program of Rust's ends with after a panic, whose words it has said by then.
const PANICKED: i32 = 101;

/// The system's allocator, with a limit in the process that draws a PDF's page alone.
/// How the program gives back what is large, whatever makes it, is said in `main`.
#[global_allocator]
static MEMORY: native_pdf::Memory = native_pdf::Memory;

/// Takes the launcher's activation token out of the environment, as the specification asks. Called before anything
/// here starts a thread.
#[expect(
    unsafe_code,
    reason = "the entrypoint clears what only it may read, before any thread reads it"
)]
fn take_token() -> Option<String> {
    let token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
    // SAFETY: no other thread runs yet.
    unsafe {
        std::env::remove_var("XDG_ACTIVATION_TOKEN");
    }
    token
}

fn main() -> ! {
    native_pdf::answer();
    native_pdf::Memory::give_back();
    root::leave(catch_unwind(run).unwrap_or(PANICKED))
}

/// Runs the app, and gives the code to end with.
fn run() -> i32 {
    let token = take_token();
    let Some(folders) = Folders::of(NAME) else {
        eprintln!("mikoshi: this system doesn't say where a person's files are");
        return 1;
    };
    let mut sets: Vec<(Source, PathBuf)> = system_data(NAME)
        .into_iter()
        .map(|it| (Source::System, it.join("themes")))
        .collect();
    sets.push((Source::Person, folders.data.join("themes")));
    let mut fonts: Vec<PathBuf> = system_data(NAME)
        .into_iter()
        .map(|it| it.join("fonts"))
        .collect();
    fonts.push(folders.data.join("fonts"));
    let stop = root::Stop::default();
    trap(&stop);
    let service = std::env::var("MIKOSHI_URL").unwrap_or_else(|_| OWN.to_owned());
    let scheme = match scheme_named(std::env::var("LOOK_THEME").ok().as_deref()) {
        Ok(scheme) => scheme,
        Err(why) => {
            eprintln!("mikoshi: {why}");
            return 1;
        }
    };
    let only_reads = std::env::var_os("MIKOSHI_READ_ONLY").is_some();
    // A person gives no location from outside yet (A15): only the builds that the look harness runs hear one.
    let at = std::env::var("LOOK_AT")
        .ok()
        .filter(|_| cfg!(debug_assertions));
    let entry = Entry {
        access: access_to(&service, only_reads),
        service,
        scheme,
        location: at.as_deref().map(Location::read),
        folders,
        downloads: downloads(),
        sets,
        fonts,
        stop,
        token,
    };
    match root::run(entry) {
        Outcome::Closed | Outcome::HandedOver => 0,
        Outcome::Failed(why) => {
            eprintln!("mikoshi: {why}");
            1
        }
    }
}

/// Answers the host's requests to stop, as closing the window: SIGTERM, SIGINT, and SIGHUP, which a log-out sends.
/// Where they can't be trapped, they end the process as they would have, and the state's writing behind each choice
/// is what keeps it.
#[cfg(unix)]
fn trap(stop: &root::Stop) {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    use signal_hook::iterator::Signals;
    let mut signals = match Signals::new([SIGTERM, SIGINT, SIGHUP]) {
        Ok(signals) => signals,
        Err(error) => {
            eprintln!("mikoshi: a request to stop will end it at once: {error}");
            return;
        }
    };
    let stop = stop.clone();
    let spawned = std::thread::Builder::new()
        .name("mikoshi-signals".to_owned())
        .spawn(move || {
            for _ in signals.forever() {
                stop.ask();
            }
        });
    if let Err(error) = spawned {
        eprintln!("mikoshi: a request to stop will end it at once: {error}");
    }
}

/// Windows' end of session is M4's.
#[cfg(not(unix))]
fn trap(_stop: &root::Stop) {}
