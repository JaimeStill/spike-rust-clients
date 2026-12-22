//! What is in an item, how its ingest goes, and saving it.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::chat::{happened, hear, the_events};
use crate::support::files::{Place, content, ingest, save, stages, step};
use crate::support::states::{at, of_item, run};
use crate::support::{ANALYSIS, FAILED, PLAIN, PSYOPS, World, detail, item, silence};
use crate::support::{Frame, finished};
use mikoshi_domain::content::Preview;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::items::{IngestState, Item, ItemDetail};
use mikoshi_domain::stages::{Standing, Step};
use mikoshi_fixture::answers::SHARE as SHARED;
use mikoshi_fixture::server::SOON;
use mikoshi_fixture::store::Store;
use mikoshi_state::command::{Change, Command, NoticeKey, Pick, Refusal};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request, Source};
use mikoshi_state::state::{Live, Saving, Start, State};
use mikoshi_state::view::{ItemView, View};
use native_core::content::Kind;

fn shown(state: &State) -> &ItemView {
    let View::Item(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    view
}

#[test]
fn content_is_read_once_for_each_item_and_again_when_asked() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let listen = content(&state).unwrap();
    hear(&mut state, &listen, [Heard::Read(7)]);
    assert_eq!(shown(&state).content().unwrap().read(), 7);
    let made = mikoshi_domain::events::Happening::ItemDeleted(item(PLAIN));
    let events = the_events(&state);
    hear(&mut state, &events, [happened(made)]);
    world.settle(&mut state);
    assert_eq!(
        content(&state),
        Some(listen.clone()),
        "the item was read again"
    );
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    assert_eq!(content(&state), None);
    let fetch = state.control(&Focus::View(InView::Fetch)).unwrap();
    assert_eq!(fetch.kind.click(), Some(&Ok(Command::Fetch)));
    run(&mut state, [Command::Fetch]);
    let again = content(&state).unwrap();
    assert_ne!(again, listen);
    hear(&mut state, &again, [Heard::Preview(Preview::Empty)]);
    assert_eq!(state.check(&Command::Fetch), Err(Refusal::NotThere));
    world.run(&mut state, Command::Open(Location::read(&of_item(FAILED))));
    assert_eq!(shown(&state).content().unwrap().shown().shown(), None);
    world.run(&mut state, Command::Back);
    assert!(content(&state).is_some());
}

#[test]
fn what_is_large_is_read_only_when_it_is_asked_for() {
    let mut state = World::new().open(&of_item(PLAIN));
    let limit = |state: &State| match content(state).unwrap().source {
        Source::Content(_, most) => most,
        other => panic!("{other:?}"),
    };
    assert!(limit(&state) < 1 << 30);
    let listen = content(&state).unwrap();
    let large = Heard::Preview(Preview::Large(Kind::Image));
    hear(&mut state, &listen, [large]);
    run(&mut state, [Command::Fetch]);
    assert_eq!(limit(&state), u64::MAX);
}

#[test]
fn what_is_not_shown_yet_cannot_be_asked_for_and_can_be_saved() {
    let mut state = World::new().open(&of_item(PLAIN));
    let listen = content(&state).unwrap();
    let not_yet = Heard::Preview(Preview::NotYet(Kind::Video));
    hear(&mut state, &listen, [not_yet]);
    assert_eq!(state.check(&Command::Fetch), Err(Refusal::NotThere));
    assert_eq!(state.control(&Focus::View(InView::Fetch)), None);
    let save = state.control(&Focus::View(InView::Save)).unwrap();
    assert!(save.kind.click().unwrap().is_ok(), "{save:?}");
}

#[test]
fn the_stages_open_while_the_ingest_goes_on_and_a_person_says_otherwise() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    assert!(
        !shown(&state).shows_stages(),
        "it was over when it was read"
    );
    assert_eq!(shown(&state).steps(), None, "no event tells of it");
    let listen = stages(&state).unwrap();
    hear(&mut state, &listen, ingest());
    let told = shown(&state).steps().unwrap();
    assert_eq!(told[4].standing, Standing::Failed);
    assert_eq!(told[4].reason.as_deref(), Some("no model"));

    world.run(
        &mut state,
        Command::Change(Change::RetryIngest(item(FAILED))),
    );
    assert_eq!(state.told(), ["The ingest is pending."]);
    hear(
        &mut state,
        &listen,
        [step(Step::Retried), step(Step::Queued)],
    );
    assert!(shown(&state).shows_stages());
    let retry = Command::Change(Change::RetryIngest(item(FAILED)));
    assert_eq!(state.check(&retry), Err(Refusal::NotRetryable));
    run(&mut state, [Command::ToggleStages]);
    assert!(!shown(&state).shows_stages());
    let outcome = IngestState::Completed;
    let over = Step::Ended {
        outcome,
        reason: None,
    };
    run(&mut state, [Command::ToggleStages]);
    hear(&mut state, &listen, [step(over)]);
    assert!(shown(&state).shows_stages(), "the person opened them");

    let missed = Heard::Stage(Told::Connected { missed: true });
    hear(&mut state, &listen, [missed]);
    let told = shown(&state).stages().unwrap().stages().clone();
    assert!(!told.is_over(), "what was told before comes again");
    hear(&mut state, &listen, [Heard::Lost]);
    assert_eq!(shown(&state).stages().unwrap().live(), &Live::Ended);
    assert_eq!(stages(&state), None);
    world.run(&mut state, Command::Reload);
    assert!(stages(&state).is_some());
}

#[test]
fn only_a_file_has_stages() {
    let state = World::new().open(&of_item(ANALYSIS));
    assert_eq!(stages(&state), None);
    assert_eq!(state.control(&Focus::View(InView::Stages)), None);
    assert!(content(&state).is_some());
}

#[test]
fn a_save_goes_on_elsewhere_and_its_failure_leads_back() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let held = Box::new(detail(item(PLAIN)).item);
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    let pick = Command::Pick(Pick::Place(held.clone()));
    assert_eq!(button.kind.click(), Some(&Ok(pick)));
    // The person opened a dialog while the system's own was open.
    run(&mut state, [Command::ShowHelp]);
    let to_disk = Command::Save(held, PathBuf::from("a"));
    run(&mut state, [to_disk.clone(), Command::Close]);
    assert_eq!(state.check(&to_disk), Err(Refusal::Saving));
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    let stop = Command::StopSaving(item(PLAIN));
    assert_eq!(button.kind.click(), Some(&Ok(stop.clone())));
    world.run(&mut state, Command::Open(Location::read(&at(PSYOPS))));
    let listen = save(&state).unwrap();
    hear(&mut state, &listen, [Heard::Read(5)]);
    assert_eq!(state.saves()[0].written(), 5);
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    let notice = state.notices().get(&NoticeKey::Save(item(PLAIN))).unwrap();
    assert_eq!(notice.to, Location::read(&of_item(PLAIN)));
    run(&mut state, [to_disk.clone()]);
    assert!(state.notices().is_empty());
    run(&mut state, [stop]);
    assert_eq!(save(&state), None);
    let stopped = Saving::Done("Stopped saving item 3.".to_owned());
    assert_eq!(state.saving_of(item(PLAIN)), Some(stopped));
    assert!(state.notices().is_empty(), "the person knows");
}

/// What is said of a download that failed is one thing, in the notices and where it was asked for: dismissing the notice
/// leaves it said there, and what is forgotten is forgotten in both.
#[test]
fn a_failed_download_says_the_same_in_its_notice_and_in_its_place() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let own = shown(&state).detail().shown().unwrap().item.clone();
    // The same by a number of its own.
    let like = |number: usize| Item {
        id: format!("01a28f30-0000-7000-8000-{number:012}")
            .parse()
            .unwrap(),
        ..own.clone()
    };
    let fails = |state: &mut State, item: &Item| {
        run(state, [Command::Save(Box::new(item.clone()), "a".into())]);
        let listen = save(state).unwrap();
        hear(state, &listen, [Heard::Failed(silence())]);
    };
    let first = like(1);
    fails(&mut state, &first);
    let key = NoticeKey::Save(first.id);
    let said = state.notices().get(&key).unwrap().text.clone();
    assert_eq!(
        state.saving_of(first.id),
        Some(Saving::Failed(said.clone()))
    );
    let version = state.notices().version();
    run(&mut state, [Command::Dismiss(key.clone())]);
    assert_eq!(state.notices().get(&key), None);
    assert_eq!(state.notices().version(), version + 1);
    assert_eq!(state.saving_of(first.id), Some(Saving::Failed(said)));
    assert_eq!(
        state.run(Command::Dismiss(key.clone())),
        Err(Refusal::NotThere)
    );
    // Another fails, and then it does again, which is news again.
    fails(&mut state, &like(2));
    fails(&mut state, &first);
    assert!(state.notices().get(&key).is_some());
    run(&mut state, [Command::Dismiss(key)]);

    // Fifty are remembered: the one that was seen goes first, though one is older, and then the oldest with its notice.
    for number in 3..=51 {
        fails(&mut state, &like(number));
    }
    assert_eq!(state.saving_of(first.id), None);
    assert_eq!(state.notices().len(), 50);
    fails(&mut state, &like(52));
    let second = like(2).id;
    assert_eq!(state.saving_of(second), None);
    assert_eq!(state.notices().get(&NoticeKey::Save(second)), None);
    assert_eq!(state.notices().len(), 50);

    // One that ends well has no notice, and is said all the same: it takes the place of the oldest.
    let last = like(53);
    run(
        &mut state,
        [Command::Save(Box::new(last.clone()), "a".into())],
    );
    let listen = save(&state).unwrap();
    hear(&mut state, &listen, [Heard::Saved("/x/a.txt".into())]);
    let saved = Saving::Done("Saved a.txt in x.".to_owned());
    assert_eq!(state.saving_of(last.id), Some(saved));
    assert_eq!(state.saving_of(like(3).id), None);
    assert_eq!(state.notices().len(), 49);
}

#[test]
fn a_download_goes_to_the_person_s_downloads_by_a_name_made_safe() {
    let world = World::new();
    let start = Start {
        location: Location::read(&of_item(PLAIN)),
        downloads: Some(PathBuf::from("/downloads")),
        ..Start::default()
    };
    let mut state = State::new(start);
    world.settle(&mut state);
    let mut held = detail(item(PLAIN)).item;
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    assert_eq!(button.label, format!("Download {}", held.name));
    let to = |name: &str| PathBuf::from("/downloads").join(name);
    let save = Command::Save(Box::new(held.clone()), to(&held.name));
    assert_eq!(button.kind.click(), Some(&Ok(save)));
    held.name = "../../.evil".to_owned();
    let answer = |request: &Request| match request {
        Request::Item(_) => Some(Answer::Item(Box::new(Ok(ItemDetail {
            item: held.clone(),
            ..detail(item(PLAIN))
        })))),
        _ => None,
    };
    run(&mut state, [Command::Reload]);
    state.settle_with(answer);
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    let Some(Ok(Command::Save(_, to))) = button.kind.click() else {
        panic!("{button:?}");
    };
    assert_eq!(*to, PathBuf::from("/downloads/evil"));
}

#[test]
fn an_item_shows_and_is_saved_whole_or_not_at_all() {
    let store = Store::new(4, |it| it);
    let held = store.add("../../evil.txt", "text/plain", b"a ghost", &[SHARED]);
    let place = Place::new("shown", store);
    let mut app = place.open(&format!("/contexts/{SHARED}/items/{}", held.id));
    finished(&mut app, SOON);
    let View::Item(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let Some(Preview::Text(text)) = view.content().unwrap().shown().shown() else {
        panic!("{:?}", view.content());
    };
    assert_eq!((text.kind, &*text.text), (Kind::Text, "a ghost"));
    let item = Box::new(view.detail().shown().unwrap().item.clone());
    let to = place.folder.join("chosen.txt");
    let folder = place.folder.file_name().unwrap().display();
    assert_eq!(app.run(Command::Save(item.clone(), to.clone())), Ok(()));
    assert_eq!(
        finished(&mut app, SOON).told,
        [format!("Saved chosen.txt in {folder}.")]
    );
    let saved = Saving::Done(format!("Saved chosen.txt in {folder}."));
    assert_eq!(app.state().saving_of(held.id.parse().unwrap()), Some(saved));
    assert_eq!(fs::read(&to).unwrap(), b"a ghost");
    // As a browser does, it never writes over what is there.
    fs::write(&to, b"mine").unwrap();
    assert_eq!(app.run(Command::Save(item.clone(), to.clone())), Ok(()));
    assert_eq!(
        finished(&mut app, SOON).told,
        [format!("Saved chosen (1).txt in {folder}.")]
    );
    assert_eq!(fs::read(&to).unwrap(), b"mine");
    assert_eq!(
        fs::read(place.folder.join("chosen (1).txt")).unwrap(),
        b"a ghost"
    );

    let nowhere = place.folder.join("no").join("such").join("folder.txt");
    assert_eq!(app.run(Command::Save(item, nowhere)), Ok(()));
    let [told] = &finished(&mut app, SOON).told[..] else {
        panic!("it is told once");
    };
    assert!(told.contains("evil.txt wasn't saved"), "{told}");
    assert!(told.contains("can't make the folder"), "{told}");
    let failed = Saving::Failed(told.clone());
    assert_eq!(
        app.state().saving_of(held.id.parse().unwrap()),
        Some(failed)
    );
}

/// A client that ended in the middle of a save noted what it was writing.
#[test]
fn what_a_crash_left_of_a_save_goes_when_a_client_opens() {
    let store = Store::new(4, |it| it);
    let held = store.add("tape.txt", "text/plain", b"a ghost", &[SHARED]);
    let place = Place::new("left", store);
    let left = place.file(".tape.txt.7-99-1.part", b"a gh");
    let mine = place.file(".mine.part", b"mine");
    let ended = place.folders().state.join("saves").join("1-7");
    fs::create_dir_all(&ended).unwrap();
    let note = serde_json::to_vec(&left).unwrap();
    fs::write(ended.join("0.json"), note).unwrap();
    let mut app = place.open(&format!("/contexts/{SHARED}/items/{}", held.id));
    let since = Instant::now();
    while left.exists() && since.elapsed() < SOON {
        app.finish(Duration::from_millis(10));
    }
    assert!(!left.exists() && mine.exists());

    finished(&mut app, SOON);
    let item = Box::new(shown(app.state()).detail().shown().unwrap().item.clone());
    let away = place
        .folder
        .join("unplugged")
        .join("tapes")
        .join("tape.txt");
    assert_eq!(app.run(Command::Save(item, away)), Ok(()));
    let told = finished(&mut app, SOON).told;
    assert!(told[0].contains("tape.txt wasn't saved"), "{told:?}");
    assert!(
        place.notes().is_empty(),
        "nothing was begun: {:?}",
        place.notes()
    );
}
