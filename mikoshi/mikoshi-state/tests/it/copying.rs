//! Opening a copy of what an item holds, in every order of what comes, and with a client over a made-up desktop.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::path::PathBuf;

use crate::support::chat::hear;
use crate::support::files::content;
use crate::support::states::{at, of_item, run};
use crate::support::{PLAIN, PSYOPS, World, detail, gone, item, refusal, silence};
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::copy::{Handed, Step};
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::error::Error;
use mikoshi_domain::items::{Item, ItemDetail};
use mikoshi_state::command::{Command, Pick, Playing, Refusal};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer as Read, Heard, Listen, Request, Source};
use mikoshi_state::state::{Copying, State};
use mikoshi_state::view::{Playback, View};
use native_core::error::Error as ServiceError;
use native_open::opener::Answer;

/// A PDF by this name, with a number of its own.
fn pdf(number: usize, name: &str) -> Item {
    Item {
        id: format!("01a28f30-0000-7000-8000-{number:012}")
            .parse()
            .unwrap(),
        name: name.to_owned(),
        media_type: "application/pdf".to_owned(),
        ..detail(item(PLAIN)).item
    }
}

/// Goes to `held` as the service gives it, or refuses it.
fn go(world: &World, state: &mut State, held: &Item, refused: Option<&Error>) {
    let path = format!("{}/items/{}", at(PSYOPS), held.id);
    run(state, [Command::Open(Location::read(&path))]);
    read(world, state, held, refused);
}

fn read(world: &World, state: &mut State, held: &Item, refused: Option<&Error>) {
    state.settle_with(|request| match request {
        Request::Item(_) => Some(match refused {
            Some(why) => request.failed(why.clone()),
            None => Read::Item(Box::new(Ok(ItemDetail {
                item: held.clone(),
                ..detail(item(PLAIN))
            }))),
        }),
        request => world.answer(request),
    });
}

/// Goes to each of `held` and has a copy of it opened.
fn open(world: &World, state: &mut State, held: &[&Item]) {
    for held in held {
        go(world, state, held, None);
        run(state, [Command::OpenCopy(held.id)]);
    }
}

fn opens(state: &State) -> Vec<Listen> {
    let mut listens = state.listens();
    listens.retain(|it| matches!(it.source, Source::Copy(_)));
    listens
}

fn answered(answer: Answer) -> Handed {
    Handed {
        answer,
        changed: Vec::new(),
    }
}

fn told(state: &mut State) -> Vec<String> {
    state
        .events()
        .iter()
        .filter_map(mikoshi_state::state::Event::told)
        .collect()
}

#[test]
fn a_copy_goes_on_elsewhere_and_its_answer_is_kept_and_told_once() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let held = pdf(1, "plan.pdf");
    let again = Command::OpenCopy(held.id);
    open(&world, &mut state, &[&held]);
    let [listen] = &opens(&state)[..] else {
        panic!("{:?}", state.listens());
    };
    assert_eq!(state.check(&again), Err(Refusal::Opening));
    world.run(&mut state, Command::Open(Location::read(&at(PSYOPS))));
    hear(&mut state, listen, [Heard::Copy(Step::Fetched(5))]);
    assert_eq!(state.copying_of(held.id), Some(&Copying::Fetching(5)));
    hear(&mut state, listen, [Heard::Copy(Step::Handed)]);
    assert_eq!(state.copying_of(held.id), Some(&Copying::Handed));
    assert_eq!(
        state.check(&again),
        Err(Refusal::Opening),
        "the system asks the person"
    );
    state.events();
    let handed = Handed {
        answer: Answer::Opened,
        changed: vec![PathBuf::from("/copies/plan.pdf")],
    };
    hear(&mut state, listen, [Heard::Handed(handed.clone())]);
    let ended = Copying::Ended(Ok(handed));
    assert_eq!(
        state.copying_of(held.id),
        Some(&ended),
        "with where the changed one lies"
    );
    assert_eq!(
        told(&mut state),
        [
            "Your system has a copy of plan.pdf to open. A copy that was changed before is kept: /copies/plan.pdf"
        ]
    );
    assert_eq!(opens(&state), []);
    // What comes after the end, or twice, is nobody's.
    let late = [
        Heard::Handed(answered(Answer::Refused)),
        Heard::Copy(Step::Fetched(1)),
        Heard::Failed(silence()),
        Heard::Lost,
    ];
    hear(&mut state, listen, late);
    assert_eq!(state.copying_of(held.id), Some(&ended));
    assert_eq!(told(&mut state), [""; 0]);
    open(&world, &mut state, &[&held]);
    assert_eq!(state.copying_of(held.id), Some(&Copying::Fetching(0)));
}

#[test]
fn two_at_once_are_told_apart() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let (first, second) = (pdf(1, "a.pdf"), pdf(2, "b.pdf"));
    open(&world, &mut state, &[&first, &second]);
    let listens = opens(&state);
    hear(&mut state, &listens[1], [Heard::Copy(Step::Handed)]);
    hear(&mut state, &listens[0], [Heard::Copy(Step::Fetched(5))]);
    assert_eq!(state.copying_of(second.id), Some(&Copying::Handed));
    assert_eq!(state.copying_of(first.id), Some(&Copying::Fetching(5)));
    run(&mut state, [Command::StopOpening(first.id)]);
    assert_eq!(opens(&state), listens[1..]);
}

/// Stopped before anything came, as it is fetched, and while the system asks: nobody listens to it any more, which is what
/// ends it, and a late answer changes nothing, though another try is under way by then.
#[test]
fn a_copy_that_is_stopped_stays_so_whatever_comes_late() {
    let world = World::new();
    let steps = [None, Some(Step::Fetched(5)), Some(Step::Handed)];
    let late = [
        Heard::Copy(Step::Handed),
        Heard::Handed(answered(Answer::Opened)),
        Heard::Failed(silence()),
        Heard::Lost,
    ];
    for step in steps {
        for late in &late {
            let mut state = world.open(&of_item(PLAIN));
            let held = pdf(1, "plan.pdf");
            let stop = Command::StopOpening(held.id);
            assert_eq!(state.check(&stop), Err(Refusal::NotThere));
            open(&world, &mut state, &[&held]);
            let listen = opens(&state).remove(0);
            hear(&mut state, &listen, step.map(Heard::Copy));
            state.events();
            run(&mut state, [stop.clone()]);
            assert_eq!(told(&mut state), ["Stopped opening plan.pdf."]);
            assert_eq!(opens(&state), []);
            assert_eq!(state.check(&stop), Err(Refusal::NotThere));
            hear(&mut state, &listen, [late.clone()]);
            assert_eq!(
                state.copying_of(held.id),
                Some(&Copying::Stopped),
                "{step:?}, {late:?}"
            );
            open(&world, &mut state, &[&held]);
            hear(&mut state, &listen, [late.clone()]);
            assert_eq!(
                state.copying_of(held.id),
                Some(&Copying::Fetching(0)),
                "{step:?}, {late:?}"
            );
            assert_eq!(told(&mut state), [""; 0]);
        }
    }
}

#[test]
fn a_person_is_told_what_came_of_it_and_no_more() {
    let cases = [
        (
            Heard::Handed(answered(Answer::Dismissed)),
            "No program was opened for a.pdf.",
        ),
        (
            Heard::Handed(answered(Answer::NoProgram)),
            "Your system has no program for a.pdf.",
        ),
        (
            Heard::Handed(answered(Answer::Refused)),
            "a.pdf holds something else than its name says, so it isn't opened.",
        ),
        (
            Heard::Handed(answered(Answer::Macro)),
            "a.pdf holds a macro, so it isn't opened.",
        ),
        (
            Heard::Handed(answered(Answer::Failed("It broke.".to_owned()))),
            "a.pdf wasn't opened. It broke.",
        ),
        (
            Heard::Handed(answered(Answer::Unable("Install it.".to_owned()))),
            "a.pdf wasn't opened. Install it.",
        ),
        (
            Heard::Failed(ServiceError::File("no room".to_owned()).into()),
            "a.pdf wasn't opened. No room",
        ),
    ];
    let world = World::new();
    for (heard, text) in cases {
        let mut state = world.open(&of_item(PLAIN));
        open(&world, &mut state, &[&pdf(1, "a.pdf")]);
        let listen = opens(&state).remove(0);
        state.events();
        hear(&mut state, &listen, [heard]);
        let told = told(&mut state);
        assert!(
            matches!(&told[..], [it] if it.starts_with(text)),
            "{told:?}"
        );
        assert!(matches!(
            state.copying_of(pdf(1, "").id),
            Some(Copying::Ended(_))
        ));
    }
    let mut state = world.open(&of_item(PLAIN));
    open(&world, &mut state, &[&pdf(1, "a.pdf")]);
    let listen = opens(&state).remove(0);
    hear(&mut state, &listen, [Heard::Lost]);
    assert!(matches!(
        state.copying_of(pdf(1, "").id),
        Some(Copying::Ended(Err(_)))
    ));
}

/// Playing fetches into the cache and a copy into its own folder, so the two are two fetches: one that is stopped, that a
/// person leaves, or that ends takes nothing from the other.
#[test]
fn a_recording_that_is_played_and_copied_at_once_is_two_fetches_that_end_apart() {
    let world = World::new();
    let held = Item {
        media_type: "audio/ogg".to_owned(),
        ..pdf(1, "tape.ogg")
    };
    let copy = Command::OpenCopy(held.id);
    let play = Command::Recording(Playing::Play);
    for both in [[copy.clone(), play.clone()], [play, copy]] {
        let mut state = world.open(&of_item(PLAIN));
        go(&world, &mut state, &held, None);
        let listen = content(&state).unwrap();
        let playable = Heard::Preview(Preview::Playable(Kind::Audio, None));
        hear(&mut state, &listen, [playable]);
        run(&mut state, both);
        let (copied, played) = (opens(&state).remove(0), content(&state).unwrap());
        assert_ne!(copied.turn, played.turn);
        hear(&mut state, &played, [Heard::Read(7)]);
        hear(&mut state, &copied, [Heard::Copy(Step::Fetched(5))]);
        let coming = |state: &State| match state.view() {
            View::Item(view) => match view.content().unwrap().playback() {
                Some(Playback::Coming(read)) => Some(read),
                _ => None,
            },
            _ => None,
        };
        let copying = |state: &State| state.copying_of(held.id).cloned();
        assert_eq!(coming(&state), Some(7));
        assert_eq!(copying(&state), Some(Copying::Fetching(5)));
        state.events();

        let mut unplayed = state.clone();
        run(&mut unplayed, [Command::StopFetching]);
        assert_eq!(told(&mut unplayed), ["Stopped reading tape.ogg."]);
        assert_eq!((coming(&unplayed), content(&unplayed)), (None, None));
        assert_eq!(copying(&unplayed), Some(Copying::Fetching(5)));
        assert_eq!(opens(&unplayed), std::slice::from_ref(&copied));

        let mut uncopied = state.clone();
        run(&mut uncopied, [Command::StopOpening(held.id)]);
        assert_eq!(told(&mut uncopied), ["Stopped opening tape.ogg."]);
        assert_eq!(opens(&uncopied), []);
        assert_eq!(coming(&uncopied), Some(7));
        assert_eq!(content(&uncopied).as_ref(), Some(&played));

        let mut opened = state.clone();
        let ended = Heard::Handed(answered(Answer::Opened));
        hear(&mut opened, &copied, [ended]);
        assert_eq!(coming(&opened), Some(7));

        // What was to be played goes with its page, and the copy goes on.
        go(&world, &mut state, &pdf(2, "b.pdf"), None);
        assert!(!state.listens().contains(&played));
        assert_eq!(opens(&state), [copied]);
        hear(&mut state, &played, [Heard::Failed(silence())]);
        assert_eq!(copying(&state), Some(Copying::Fetching(5)));
    }
}

#[test]
fn what_may_not_be_opened_is_refused_before_it_is_asked_for() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let other = |name: &str, media_type: &str| {
        let mut item = pdf(1, name);
        item.media_type = media_type.to_owned();
        item
    };
    let mut empty = pdf(1, "a.pdf");
    empty.size = 0;
    for item in [
        other("a.sh", "text/x-shellscript"),
        other("a.sh", "application/pdf"),
        other("a.pdf", "text/plain"),
        empty,
    ] {
        go(&world, &mut state, &item, None);
        let open = Command::OpenCopy(item.id);
        assert_eq!(state.run(open), Err(Refusal::NotOpened), "{item:?}");
    }
    assert_eq!(opens(&state), []);
}

/// A copy may lie on the disk for a week, and what may be opened again is what the service gives this person now.
#[test]
fn an_item_that_doesn_t_show_any_more_hands_out_no_copy() {
    let world = World::new();
    let held = pdf(1, "a.pdf");
    let again = Command::OpenCopy(held.id);
    let mut opened = world.open(&of_item(PLAIN));
    assert_eq!(opened.check(&again), Err(Refusal::NotThere), "never read");
    open(&world, &mut opened, &[&held]);
    let listen = opens(&opened).remove(0);
    let ended = Heard::Handed(answered(Answer::Opened));
    hear(&mut opened, &listen, [ended]);
    assert_eq!(opened.check(&again), Ok(()));
    let mut elsewhere = opened.clone();
    go(&world, &mut elsewhere, &pdf(2, "b.pdf"), None);
    assert_eq!(elsewhere.run(again.clone()), Err(Refusal::NotThere));
    for why in [refusal(403, "not yours"), gone()] {
        let mut state = opened.clone();
        run(&mut state, [Command::Reload]);
        read(&world, &mut state, &held, Some(&why));
        assert_eq!(state.run(again.clone()), Err(Refusal::NotThere), "{why:?}");
        // Nor on the way back to it.
        go(&world, &mut state, &pdf(2, "b.pdf"), None);
        go(&world, &mut state, &held, Some(&why));
        assert_eq!(state.run(again.clone()), Err(Refusal::NotThere), "{why:?}");
        assert_eq!(opens(&state), []);
    }
    // Where the service is away for a while alone, nothing says that they may not.
    let mut state = opened.clone();
    run(&mut state, [Command::Reload]);
    read(&world, &mut state, &held, Some(&silence()));
    assert_eq!(state.check(&again), Ok(()));
    go(&world, &mut state, &pdf(2, "b.pdf"), None);
    go(&world, &mut state, &held, Some(&silence()));
    assert_eq!(state.check(&again), Err(Refusal::NotThere), "never read");
}

/// Whoever sends the command, such as a tool that read the page before, gets no more than its controls offer now.
#[test]
fn what_was_refused_or_is_gone_is_neither_saved_nor_played_by_whoever_asks() {
    let world = World::new();
    let held = Item {
        media_type: "audio/ogg".to_owned(),
        ..pdf(1, "tape.ogg")
    };
    let of = || Box::new(held.clone());
    let play = Command::Recording(Playing::Play);
    let pick = Command::Pick(Pick::Place(of()));
    let save = Command::Save(of(), "a".into());
    let all = [&play, &pick, &save];
    let mut opened = world.open(&of_item(PLAIN));
    go(&world, &mut opened, &held, None);
    let listen = content(&opened).unwrap();
    let playable = Heard::Preview(Preview::Playable(Kind::Audio, None));
    hear(&mut opened, &listen, [playable]);
    assert_eq!(all.map(|it| opened.check(it)), [const { Ok(()) }; 3]);
    let refused = [refusal(403, "not yours"), refusal(401, "who"), gone()];
    let cases = refused.map(|it| (it, Err(Refusal::NotThere)));
    for (why, answer) in cases.into_iter().chain([(silence(), Ok(()))]) {
        let mut state = opened.clone();
        run(&mut state, [Command::Reload]);
        read(&world, &mut state, &held, Some(&why));
        for command in all {
            let mut state = state.clone();
            assert_eq!(state.run(command.clone()), answer, "{why:?}: {command:?}");
            assert_eq!(
                state.saves().len(),
                usize::from(answer.is_ok() && *command == save)
            );
        }
    }
    // A place that was chosen in the system's own dialog comes once the person is elsewhere too, and is asked for only here.
    go(&world, &mut opened, &pdf(2, "b.pdf"), None);
    assert_eq!(opened.check(&save), Ok(()));
    assert_eq!(opened.check(&pick), Err(Refusal::NotThere));
    assert_eq!(opened.check(&play), Err(Refusal::NotThere));
}

/// Fifty are remembered, and one that is under way is never forgotten for one that has ended.
#[test]
fn the_last_of_each_item_is_remembered_up_to_a_limit() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let id = |number| pdf(number, "").id;
    open(&world, &mut state, &[&pdf(1, "a.pdf")]);
    for number in 2..=51 {
        open(&world, &mut state, &[&pdf(number, "a.pdf")]);
        let listen = opens(&state).pop().unwrap();
        hear(
            &mut state,
            &listen,
            [Heard::Handed(answered(Answer::Opened))],
        );
    }
    assert_eq!(state.copying_of(id(1)), Some(&Copying::Fetching(0)));
    assert_eq!(state.copying_of(id(2)), None);
    assert!(state.copying_of(id(3)).is_some());
}

#[cfg(target_os = "linux")]
mod over_a_desktop {
    use super::{Answer, Command, Copying, answered};
    use crate::support::files::Place;
    use crate::support::finished;
    use mikoshi_fixture::answers::SHARE as SHARED;
    use mikoshi_fixture::server::SOON;
    use mikoshi_fixture::store::Store;
    use mikoshi_state::view::View;
    use native_fixture::desktop::{BOUND, Desktop};
    use native_open::opener::Opener;
    use std::time::{Duration, SystemTime};

    #[test]
    fn a_client_opens_a_copy_and_clears_the_old_ones_as_it_opens() {
        let store = Store::new(4, |it| it);
        let held = store.add("plan.pdf", "application/pdf", b"%PDF-1.7 a plan", &[SHARED]);
        let mut place = Place::new("copied", store);
        let desktop = Desktop::new(true);
        let path = format!("/contexts/{SHARED}/items/{}", held.id);
        let id = held.id.parse().unwrap();
        let item = |app: &mikoshi_state::app::App| {
            let View::Item(view) = app.state().view() else {
                panic!("{:?}", app.state().view());
            };
            view.detail().shown().unwrap().item.id
        };
        // Without one, as every test has it that doesn't say so, no desktop is reached.
        let mut app = place.open(&path);
        finished(&mut app, SOON);
        assert_eq!(app.run(Command::OpenCopy(item(&app))), Ok(()));
        finished(&mut app, SOON);
        let none = Answer::Unable("Copies can't be opened here.".to_owned());
        let none = Copying::Ended(Ok(answered(none)));
        assert_eq!(app.state().copying_of(id), Some(&none));
        drop(app);

        place.opener = Some(Opener::over(&desktop.address));
        let mut app = place.open(&path);
        finished(&mut app, SOON);
        let person = std::thread::spawn(move || {
            let asked = desktop.asked.recv_timeout(BOUND).unwrap();
            desktop.answer(&asked.request, 0);
            asked.bytes
        });
        assert_eq!(app.run(Command::OpenCopy(item(&app))), Ok(()));
        finished(&mut app, SOON);
        assert_eq!(person.join().unwrap(), b"%PDF-1.7 a plan");
        let opened = Copying::Ended(Ok(answered(Answer::Opened)));
        assert_eq!(app.state().copying_of(id), Some(&opened));
        drop(app);

        let copies = place.folder.join("state").join("copies");
        let folder = std::fs::read_dir(copies).unwrap().next().unwrap().unwrap();
        let copy = folder.path().join("plan.pdf");
        let file = std::fs::File::open(&copy).unwrap();
        let long_ago = SystemTime::now() - Duration::from_secs(8 * 24 * 60 * 60);
        file.set_modified(long_ago).unwrap();
        let _app = place.open("/");
        let since = std::time::Instant::now();
        while copy.exists() {
            assert!(since.elapsed() < SOON, "it is there still");
            std::thread::yield_now();
        }
    }
}
