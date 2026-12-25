//! Times what the UI's thread does while 2,000 files that were picked at once go up:
//!
//! ```sh
//! cargo run --release -p mikoshi-state --example uploads
//! ```

use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use mikoshi_domain::uploads::{Doing, Now, Reached};
use mikoshi_state::app::App;
use mikoshi_state::command::{Command, Task};
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::{Focus, InDialog, InHeader};
use mikoshi_state::handed::Handed;
use mikoshi_state::request::{Answer, Heard, Request, Source};
use mikoshi_state::service::Options;
use mikoshi_state::state::{Start, State};
use mikoshi_state::uploads::UploadId;
use native_core::request::Access;
use native_http::client::{self, Client};
use native_http::runtime::Runtime;

const FILES: usize = 2_000;
const VISIBLE: usize = 40;
const TIMES: usize = 200;

/// Times `work` on a state of its own each time.
fn time<T>(what: &str, mut before: impl FnMut() -> T, mut work: impl FnMut(&mut T)) {
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..TIMES {
        let mut on = before();
        let start = Instant::now();
        work(&mut on);
        times.push(start.elapsed());
    }
    told(what, times);
}

fn told(what: &str, mut times: Vec<Duration>) {
    times.sort_unstable();
    let median = times[times.len() / 2];
    let worst = times[times.len() - 1];
    println!("{what}: {median:?} (median), {worst:?} (worst)");
}

fn files() -> Vec<PathBuf> {
    let files = 0..FILES;
    files
        .map(|it| {
            PathBuf::from(format!(
                "/home/someone/recordings/of a year/tape {it:05}.txt"
            ))
        })
        .collect()
}

/// Lists them and says that they go, as a person does.
fn pick(state: &mut State) {
    _ = state.run(Command::Take(Handed::dropped(files(), Vec::new())));
    _ = state.run(Command::Upload(ContextId::ROOT, files()));
}

/// A note is written for one after the other, and the rest waits.
fn all_noted(state: &mut State) {
    state.settle_with(|request| match request {
        Request::Note(..) => Some(Answer::Note(Ok(()))),
        _ => None,
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut picked = State::new(Start::in_zone(Zone::UTC));
    time(
        "picking them",
        || State::new(Start::in_zone(Zone::UTC)),
        |state| {
            pick(state);
            black_box(state);
        },
    );
    pick(&mut picked);
    let mut noted = picked.clone();
    all_noted(&mut noted);
    _ = noted.run(Command::Begin(Task::Upload));
    for (name, state) in [("not one noted", &picked), ("all noted", &noted)] {
        println!("{name}:");
        let listens = state.listens();
        let first = listens
            .iter()
            .find(|it| matches!(it.source, Source::Upload(..)));
        let first = first.ok_or("nothing is sent")?;
        let sent = Now {
            length: 10,
            reached: Reached::Nothing,
            kept: Some(1),
            doing: Doing::Sending(1),
        };
        time(
            "  hearing how far one is",
            || state.clone(),
            |state| state.hear(first, Heard::Upload(sent.clone())),
        );
        time(
            "  asking what it waits for",
            || (),
            |()| {
                black_box((state.waits_for(), state.listens()));
            },
        );
        let waits = state.waits_for().into_iter();
        let mut waits = waits.filter(|it| matches!(it.request, Request::Note(..)));
        if let Some(wait) = waits.next() {
            time(
                "  taking in that one was noted",
                || state.clone(),
                |state| {
                    state.answer(&wait, Answer::Note(Ok(())));
                    black_box(&state);
                },
            );
        }
    }
    let ids: Vec<UploadId> = noted.uploads().iter().map(|it| it.id()).collect();
    let visible = &ids[FILES - VISIBLE..];
    time(
        "the button in the header",
        || (),
        |()| {
            black_box(noted.control(&Focus::Header(InHeader::Upload)));
        },
    );
    time(
        "the 40 rows in sight",
        || (),
        |()| {
            for &id in visible {
                for control in [
                    InDialog::Uploaded(id),
                    InDialog::Pause(id),
                    InDialog::Cancel(id),
                ] {
                    black_box(noted.control(&Focus::Dialog(control)));
                }
            }
        },
    );
    time(
        "every control, which no frame asks for",
        || (),
        |()| {
            black_box(noted.controls());
        },
    );

    // Nothing listens there and no file is there, so all of them fail, one soon after the other.
    let client = Client::new(
        "http://127.0.0.1:9/api",
        Access::ReadWrite,
        client::Options::default(),
    )
    .map_err(|it| it.in_log().to_string())?;
    let runtime = Arc::new(Runtime::new().map_err(|it| it.in_log().to_string())?);
    let (start, options) = (Start::in_zone(Zone::UTC), Options::default());
    let mut app = App::new(Disk::none(client), runtime, start, options, || {});
    let begun = Instant::now();
    _ = app.run(Command::Take(Handed::dropped(files(), Vec::new())));
    _ = app.run(Command::Upload(ContextId::ROOT, files()));
    println!("a whole client picks them: {:?}", begun.elapsed());
    let mut frames = Vec::new();
    while begun.elapsed() < Duration::from_secs(20)
        && app.state().uploads().iter().any(|it| !it.is_stopped())
    {
        let start = Instant::now();
        app.settle();
        frames.push(start.elapsed());
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("{} frames until all have failed", frames.len());
    told("a frame", frames);
    Ok(())
}
