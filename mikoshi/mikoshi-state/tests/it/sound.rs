//! A recording in an item: asked for, fetched, played, and let go of. Nothing here is heard, nor looks for a device.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::support::chat::hear;
use crate::support::files::content;
use crate::support::states::{of_item, run};
use crate::support::{FAILED, Frame, PLAIN, World, detail, silence};
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::made::Made;
use mikoshi_domain::content::recording::video::Trouble as Unwatched;
use mikoshi_domain::content::recording::{
    Drawn, Event, Known, Progress, Recording, State as Stands,
};
use mikoshi_domain::content::{Asked, Preview};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::server::SOON;
use mikoshi_fixture::speaker::{Fault, Quiet, Speaker, Then, Tone};
use mikoshi_state::command::{Command, Playing, Refusal};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source};
use mikoshi_state::state::{Start, State};
use mikoshi_state::view::{Playback, View};

const LONG: Duration = Duration::from_secs(60);

/// The service, whose items are all recordings.
fn answer(world: &World, request: &Request) -> Option<Answer> {
    if let Request::Item(id) = request {
        let mut own = detail(*id);
        own.item.media_type = "audio/ogg".to_owned();
        return Some(Answer::Item(Box::new(Ok(own))));
    }
    world.answer(request)
}

/// Runs it, and has what it waits for answered.
fn go(world: &World, state: &mut State, command: Command) {
    run(state, [command]);
    state.settle_with(|it| answer(world, it));
}

/// The item as a recording that nobody asked to play.
fn unasked(world: &World) -> State {
    let mut state = State::new(Start {
        location: Location::read(&of_item(PLAIN)),
        ..Start::in_zone(Zone::UTC)
    });
    state.settle_with(|it| answer(world, it));
    state.told();
    let listen = content(&state).unwrap();
    let it = Heard::Preview(Preview::Playable(Kind::Audio, None));
    hear(&mut state, &listen, [it]);
    state
}

fn tone(speaker: impl Speaker + 'static) -> Recording {
    Recording::of_sound(Tone::new(LONG, Then::Ends), speaker).unwrap()
}

/// Presses Play, and gives it this sound.
fn play(state: &mut State, sound: &Recording) {
    run(state, [Command::Recording(Playing::Play)]);
    let listen = content(state).unwrap();
    hear(
        state,
        &listen,
        [Heard::Preview(Preview::Recording(sound.clone()))],
    );
}

fn label(state: &State) -> Option<String> {
    let own = state.control(&Focus::View(InView::Play))?;
    Some(own.label)
}

fn told_by(state: &State) -> Option<Listen> {
    let mut listens = state.listens().into_iter();
    listens.find(|it| matches!(it.source, Source::Recording(_)))
}

fn until(is_so: impl Fn() -> bool) {
    let begun = Instant::now();
    while !is_so() {
        assert!(begun.elapsed() < SOON);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// It is fetched by the way that all content is, which says how much has come, can be stopped, and can fail.
#[test]
fn a_recording_is_fetched_once_a_person_presses_play_and_can_be_stopped_on_its_way() {
    let world = World::new();
    let mut state = unasked(&world);
    assert_eq!(content(&state), None, "nobody asked");
    assert!(label(&state).unwrap().starts_with("Play "));
    assert_eq!(state.check(&Command::StopFetching), Err(Refusal::NotThere));

    run(&mut state, [Command::Recording(Playing::Play)]);
    let listen = content(&state).unwrap();
    assert!(matches!(listen.source, Source::Content(_, Asked::ByPerson)));
    let coming = |state: &State| match state.view() {
        View::Item(view) => match view.content().unwrap().playback() {
            Some(Playback::Coming(read)) => Some(read),
            _ => None,
        },
        _ => None,
    };
    assert_eq!(coming(&state), Some(0));
    hear(&mut state, &listen, [Heard::Read(1_000)]);
    assert_eq!(coming(&state), Some(1_000));
    assert_eq!(label(&state).as_deref(), Some("Stop"));
    // A second Play has nothing to do.
    let again = Command::Recording(Playing::Play);
    assert_eq!(state.check(&again), Err(Refusal::NotThere));

    run(&mut state, [Command::StopFetching]);
    assert_eq!((content(&state), coming(&state)), (None, None));
    assert!(label(&state).unwrap().starts_with("Play "));

    run(&mut state, [again]);
    let listen = content(&state).unwrap();
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    assert_eq!(label(&state).as_deref(), Some("Try again"));
    run(&mut state, [Command::Fetch]);
    assert_eq!(coming(&state), Some(0));
}

/// What tells how loud a sound is, of which nothing is known.
struct Unread(#[expect(dead_code, reason = "a test counts who holds it")] Arc<()>);

impl Drawn for Unread {
    fn known(&self) -> Known {
        Known {
            until: Duration::ZERO,
            progress: Progress::Reading,
        }
    }

    fn loudest(&self, _: Duration, _: Duration, count: usize) -> Vec<Option<f32>> {
        vec![None; count]
    }
}

/// The one hold of a sound is the view's, so nothing plays on elsewhere, and there are never two: what listens to it, which
/// goes on for a moment after, doesn't count.
#[test]
fn a_sound_plays_as_it_comes_and_ends_as_a_person_leaves() {
    let world = World::new();
    let mut state = unasked(&world);
    let quiet = Quiet::default();
    let own = Arc::new(());
    let sound = tone(quiet.clone()).drawn_by(Unread(Arc::clone(&own)));
    play(&mut state, &sound);
    assert_eq!(label(&state), None, "the bar has its place");
    assert_eq!(sound.now().state, Stands::Playing);
    until(|| quiet.running() == 1);
    run(&mut state, [Command::Recording(Playing::Pause)]);
    assert_eq!(sound.now().state, Stands::Paused);
    run(&mut state, [Command::Recording(Playing::Seek(LONG / 2))]);
    assert_eq!(sound.now().place, LONG / 2);
    run(&mut state, [Command::Recording(Playing::Play)]);
    until(|| quiet.running() == 1);

    drop(sound);
    let listen = told_by(&state).unwrap();
    go(
        &world,
        &mut state,
        Command::Open(Location::read(&of_item(FAILED))),
    );
    until(|| quiet.running() == 0);
    assert_eq!(
        Arc::strong_count(&own),
        1,
        "nothing reads its file on, and there is one such reading at a time"
    );
    drop(listen);
    assert!(state.recording().is_none() && told_by(&state).is_none());
    // Coming back it is to be played anew, and nothing is fetched for that before.
    go(&world, &mut state, Command::Back);
    assert!(state.recording().is_none());
    let listen = content(&state).unwrap();
    assert!(matches!(listen.source, Source::Content(_, Asked::ByNobody)));
}

/// How loud sounds are is one choice for all of them, for as long as the client is open.
#[test]
fn the_volume_and_a_mute_hold_for_the_next_sound() {
    let world = World::new();
    let mut state = unasked(&world);
    let first = tone(Quiet::still());
    play(&mut state, &first);
    run(&mut state, [Command::Recording(Playing::Volume(0.4))]);
    run(&mut state, [Command::Recording(Playing::Mute(true))]);
    assert_eq!(first.now().volume, 0.0);
    let loudness = state.loudness();
    assert_eq!((loudness.volume, loudness.is_muted), (0.4, true));

    let other = Location::read(&of_item(FAILED));
    go(&world, &mut state, Command::Open(other));
    let listen = content(&state).unwrap();
    let it = Heard::Preview(Preview::Playable(Kind::Audio, None));
    hear(&mut state, &listen, [it]);
    let next = tone(Quiet::still());
    play(&mut state, &next);
    assert_eq!(next.now().volume, 0.0, "it stays muted");
    run(&mut state, [Command::Recording(Playing::Mute(false))]);
    assert_eq!(next.now().volume, 0.4);
    // A person who turns it up wants to hear it, and what is no number changes nothing.
    run(&mut state, [Command::Recording(Playing::Mute(true))]);
    run(&mut state, [Command::Recording(Playing::Volume(3.0))]);
    run(&mut state, [Command::Recording(Playing::Volume(f32::NAN))]);
    assert_eq!(next.now().volume, 1.0);
    assert!(!state.loudness().is_muted);
}

/// Where it ends and why it stops are told once each, and it is listened to again after that.
#[test]
fn the_end_of_a_sound_and_a_fault_are_told() {
    let world = World::new();
    let mut state = unasked(&world);
    let sound = tone(Quiet::still());
    play(&mut state, &sound);
    state.told();
    for (event, said) in [
        (Event::Ended, "is over."),
        (
            Event::Failed(Fault::NoServer.into()),
            "stopped. There is no sound server.",
        ),
    ] {
        let listen = told_by(&state).unwrap();
        hear(&mut state, &listen, [Heard::Recording(event)]);
        let told = state.told();
        assert!(told.len() == 1 && told[0].ends_with(said), "{told:?}");
        assert_ne!(told_by(&state).unwrap(), listen, "it is asked for the next");
    }
}

/// One that stopped, and is opened once more by Play, goes on from the place that its bar showed: also where it takes two
/// tries. Who stops the fetching begins anew.
#[test]
fn a_recording_that_stopped_goes_on_from_its_place() {
    let world = World::new();
    let middle = LONG / 2;
    for (tries, is_stopped) in [(1, false), (2, false), (1, true)] {
        let mut state = unasked(&world);
        let first = tone(Quiet::refusing(Fault::Broken));
        first.seek(middle);
        play(&mut state, &first);
        until(|| matches!(first.now().state, Stands::Failed(_)));
        assert_eq!(first.now().place, middle);
        for _ in 1..tries {
            run(&mut state, [Command::Recording(Playing::Play)]);
            let listen = content(&state).unwrap();
            hear(&mut state, &listen, [Heard::Failed(silence())]);
            assert_eq!(label(&state).as_deref(), Some("Try again"));
            run(&mut state, [Command::Fetch]);
        }
        if is_stopped {
            run(&mut state, [Command::Recording(Playing::Play)]);
            run(&mut state, [Command::StopFetching]);
        }
        if tries == 1 {
            run(&mut state, [Command::Recording(Playing::Play)]);
        }
        let next = tone(Quiet::still());
        let listen = content(&state).unwrap();
        let it = Heard::Preview(Preview::Recording(next.clone()));
        hear(&mut state, &listen, [it]);
        let now = next.now();
        let from = if is_stopped { Duration::ZERO } else { middle };
        assert_eq!((now.state, now.place), (Stands::Playing, from), "{tries}");
    }
}

/// A person moves the bar of a video that stopped, as past the place that stops it each time, and Play goes on from there. From
/// its end it begins anew.
#[test]
fn a_video_that_stopped_goes_on_from_where_its_bar_was_moved_to() {
    let world = World::new();
    for (to, from) in [
        (LONG / 2, LONG / 2),
        (LONG, Duration::ZERO),
        (LONG - Duration::from_millis(200), Duration::ZERO),
    ] {
        let mut state = unasked(&world);
        let film = || Made::sound(LONG).watched((16, 9));
        play(&mut state, &Recording::made(film().fails(Unwatched::Lost)));
        run(&mut state, [Command::Recording(Playing::Seek(to))]);
        run(&mut state, [Command::Recording(Playing::Play)]);
        let next = Recording::made(film());
        let listen = content(&state).unwrap();
        let it = Heard::Preview(Preview::Recording(next.clone()));
        hear(&mut state, &listen, [it]);
        let now = next.now();
        assert_eq!((now.state, now.place), (Stands::Playing, from));
    }
}

/// None of these has a sound to act on.
#[test]
fn what_isn_t_open_takes_no_command() {
    let world = World::new();
    let state = unasked(&world);
    for playing in [
        Playing::Pause,
        Playing::Seek(LONG),
        Playing::Volume(0.5),
        Playing::Mute(true),
    ] {
        let command = Command::Recording(playing);
        assert_eq!(state.check(&command), Err(Refusal::NotThere));
    }
    let state = world.open("/");
    let play = Command::Recording(Playing::Play);
    assert_eq!(state.check(&play), Err(Refusal::NotThere));
}
