//! Uploads over many clients, one after the other: each goes on with what is on disk, wherever the one before it ended.

use std::collections::BTreeMap;
use std::path::PathBuf;

use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use mikoshi_domain::uploads::{Cancelled, Order, Reached};
use mikoshi_state::command::Command;
use mikoshi_state::disk::{Left, Noted};
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::uploads::{Stage, UploadId};
use native_core::error::Error as ServiceError;

use crate::support::files::{placed, sending};
use crate::support::states::Dice;
use crate::support::{SHARE, TOUR, context, gone, item, silence};

type Disk = BTreeMap<UploadId, Noted>;

fn notes(state: &State) -> Vec<Wait> {
    let waits = state.waits_for().into_iter();
    let notes = waits.filter(|it| matches!(it.request, Request::Note(..)));
    notes.collect()
}

fn put(disk: &mut Disk, note: &Wait) {
    match &note.request {
        Request::Note(id, Some(noted)) => _ = disk.insert(*id, (**noted).clone()),
        Request::Note(id, None) => _ = disk.remove(id),
        other => panic!("{other:?}"),
    }
}

fn work(state: &State) -> Vec<(UploadId, Listen, Order)> {
    let listens = state.listens().into_iter();
    let work = listens.filter_map(|it| match it.source.clone() {
        Source::Upload(id, order) | Source::Cancel(id, order) => Some((id, it, order)),
        _ => None,
    });
    work.collect()
}

fn open(uploads: Vec<(u64, Noted)>) -> State {
    let left = Left {
        uploads,
        ..Left::default()
    };
    State::new(Start {
        left,
        ..Start::in_zone(Zone::UTC)
    })
}

/// What is known of each upload that isn't over, as far as a person sees it.
fn unfinished(state: &State) -> Vec<(UploadId, String, ContextId, bool)> {
    let open = state.uploads().iter().filter(|it| !it.is_over());
    let open = open.map(|it| {
        let is_paused = *it.stage() == Stage::Paused;
        (it.id(), it.name().to_owned(), it.context(), is_paused)
    });
    open.collect()
}

fn noted(disk: &Disk) -> Vec<(UploadId, String, ContextId, bool)> {
    let noted = disk.iter().map(|(id, noted)| {
        let name = noted.order.path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        (*id, name, noted.order.context, noted.is_paused)
    });
    noted.collect()
}

/// Something the work on an upload says.
fn news(dice: &mut Dice, listen: &Listen) -> Heard {
    if matches!(listen.source, Source::Cancel(..)) {
        return match dice.roll(4) {
            0 => Heard::Failed(silence()),
            1 => Heard::Cancelled(Cancelled::Arrived(item(1))),
            _ => Heard::Cancelled(Cancelled::Stopped),
        };
    }
    match dice.roll(8) {
        0 => Heard::Failed(silence()),
        1 => Heard::Failed(gone()),
        2 => Heard::Failed(Error::Service(ServiceError::FileChanged)),
        3 => Heard::Lost,
        4 | 5 => sending(9, Reached::Arrived(item(7))),
        it => placed(item(1), it == 6),
    }
}

/// The rules: (1) a client that opens finds every note there is, each as it was noted, and no other upload; (2) it goes
/// on from where the note says; and (3) once no note is being written, the disk holds just the uploads that aren't
/// over, as they stand. A client can end while notes are being written, of which some are on disk then.
#[test]
fn whatever_a_client_was_doing_when_it_ended_the_next_goes_on_with_what_is_on_disk() {
    let (mut restarts, mut found) = (0, 0);
    for seed in 1..=150 {
        let mut dice = Dice(seed * 0x9e37_79b9);
        let mut state = open(Vec::new());
        let mut disk = Disk::new();
        let mut files = 0;
        for step in 0..150 {
            let told = format!("seed {seed}, step {step}");
            match dice.roll(12) {
                0 => {
                    let new = files..files + [1, 3, 14][dice.roll(3)];
                    files = new.end;
                    let paths = new.map(|it| PathBuf::from(format!("/files/{it}")));
                    let to = context([SHARE, TOUR][dice.roll(2)]);
                    state.run(Command::Upload(to, paths.collect())).unwrap();
                }
                it @ 1..=4 if !state.uploads().is_empty() => {
                    let id = state.uploads()[dice.roll(state.uploads().len())].id();
                    let command: fn(UploadId) -> Command = match it {
                        1 => Command::Pause,
                        2 => Command::GoOn,
                        3 => Command::Cancel,
                        _ => Command::Clear,
                    };
                    // One that can't be so now is refused.
                    _ = state.run(command(id));
                }
                5 if dice.roll(3) == 0 => {
                    for note in notes(&state) {
                        if dice.roll(2) == 0 {
                            put(&mut disk, &note);
                        }
                    }
                    state = open((0..).zip(disk.values().cloned()).collect());
                    let ids = state.uploads().iter().map(|it| it.id());
                    disk = ids.zip(disk.into_values()).collect();
                    assert_eq!(unfinished(&state), noted(&disk), "{told}");
                    // Each is asked for from there: what begins at once, and any of them once it is given up.
                    let mut given_up = state.clone();
                    for id in disk.keys() {
                        given_up.run(Command::Cancel(*id)).unwrap();
                    }
                    assert_eq!(work(&given_up).len(), disk.len(), "{told}");
                    for (id, _, order) in work(&state).into_iter().chain(work(&given_up)) {
                        assert_eq!(order, disk[&id].order, "{told}");
                    }
                    restarts += 1;
                    found += disk.len();
                }
                6..=8 => {
                    let notes = notes(&state);
                    if !notes.is_empty() {
                        let note = &notes[dice.roll(notes.len())];
                        put(&mut disk, note);
                        state.answer(note, Answer::Note(Ok(())));
                    }
                }
                _ => {
                    let work = work(&state);
                    if !work.is_empty() {
                        let (_, listen, _) = &work[dice.roll(work.len())];
                        state.hear(listen, news(&mut dice, listen));
                    }
                }
            }
        }
        // Of each file, at most the note that is being written and the one after it.
        for _ in 0..2 * files {
            if let Some(note) = notes(&state).first() {
                put(&mut disk, note);
                state.answer(note, Answer::Note(Ok(())));
            }
        }
        assert_eq!(notes(&state), [], "seed {seed}: it writes on");
        assert_eq!(unfinished(&state), noted(&disk), "seed {seed}");
        for upload in state.uploads().iter().filter(|it| !it.is_over()) {
            if let Some(now) = upload.now() {
                let order = &disk[&upload.id()].order;
                assert_eq!(order.reached, now.reached, "seed {seed}");
            }
        }
    }
    assert!(restarts > 500 && found > 2_000, "{restarts}, {found}");
}
