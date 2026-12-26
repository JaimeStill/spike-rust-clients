//! What goes wrong with a helper, and what a person is told. Nothing of one is left behind.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::File;
use std::time::{Duration, Instant};

use native_video::{Helper, Missing, State, Trouble, Video};

use crate::fake::open;
use crate::support::{Bench, Nowhere, PATIENCE, Room, ms, said};

/// The processes that this one started and that aren't gone, by the thread that started them.
fn children() -> usize {
    let mut count = 0;
    for thread in std::fs::read_dir("/proc/self/task").unwrap() {
        let children = std::fs::read_to_string(thread.unwrap().path().join("children"));
        count += children.unwrap_or_default().split_whitespace().count();
    }
    count
}

pub fn none_is_left() {
    let begin = Instant::now();
    while children() > 0 {
        assert!(begin.elapsed() < PATIENCE, "a helper is left");
        std::thread::sleep(ms(1));
    }
}

/// Why it isn't opened.
fn refused(words: &str) -> Trouble {
    let begin = Instant::now();
    let trouble = open(words, Nowhere).err().unwrap();
    assert!(begin.elapsed() < PATIENCE);
    none_is_left();
    trouble
}

#[test]
fn a_helper_that_cant_begin_says_why() {
    assert!(matches!(refused("unloaded 0"), Trouble::NoLibrary { .. }));
    assert!(matches!(refused("bare 0"), Trouble::NoLibrary { .. }));
    assert_eq!(refused("elsewhere 0"), Trouble::NotFound);
    assert_eq!(refused("dies 0"), Trouble::Lost);
    assert_eq!(refused("mute 0"), Trouble::TooSlow);
    assert_eq!(refused("unconfined 0"), Trouble::Unconfined);
    assert_eq!(refused("unknown 0"), Trouble::UnknownKind);
    let missing = refused("neither 0");
    assert!(matches!(missing, Trouble::NoDecoder(Missing { kind, .. }) if kind == "video/x-h264"));
}

#[test]
fn what_isnt_this_versions_helper_isnt_talked_to() {
    assert_eq!(refused("older 0"), Trouble::NotHere);
    assert_eq!(refused("babbles 0"), Trouble::NotHere);
    let none = Helper::at("/usr/lib/no such helper");
    let opened = Video::open(&none, said("plays 1"), Nowhere, || ());
    assert_eq!(opened.err(), Some(Trouble::NotHere));
}

#[test]
fn it_is_given_the_file_and_the_socket_and_nothing_else() {
    // This process has more than those open, one of them to any program that it starts, and an environment.
    let _left = rustix::io::dup(File::open("/proc/self/environ").unwrap()).unwrap();
    assert!(std::env::vars_os().count() > 0);
    let Trouble::NoDecoder(told) = refused("tells 0") else {
        panic!("it is told otherwise");
    };
    // No variable; its own name alone; input, output, errors, its second end of the socket, and the folder it looks in.
    assert_eq!(told.kind, "0 1 5");
}

#[test]
fn a_file_that_is_none_or_too_long_starts_no_helper() {
    let none = Helper::at("/usr/lib/no such helper");
    let refused = |file| Video::open(&none, file, Nowhere, || ()).err().unwrap();
    assert_eq!(refused(File::open("/usr").unwrap()), Trouble::Unreadable);
    let long = said("");
    long.set_len(native_sound::LONGEST + 1).unwrap();
    assert_eq!(refused(long), Trouble::TooLong);
}

/// Plays it until it fails, and gives why. What was shown stays, and it still answers.
fn fails(words: &str) -> Trouble {
    let mut bench = open(words, Room::default()).unwrap();
    bench.video.play();
    let why = failure(&mut bench);
    none_is_left();
    let now = bench.video.now();
    bench.video.play();
    bench.video.seek(ms(5));
    bench.video.pause();
    let again = bench.video.now();
    assert_eq!(again.state, now.state, "it failed for good");
    assert_eq!(again.frame, now.frame);
    // Whoever opens it once more goes on from the place that a person chooses meanwhile.
    bench.video.seek(ms(700));
    let there = bench.until("it is at the place", |now| now.place == ms(700));
    assert_eq!(there.last().unwrap().state, now.state);
    std::thread::sleep(ms(60));
    assert_eq!(bench.video.now().place, ms(700), "{words}: it stands");
    why
}

fn failure(bench: &mut Bench) -> Trouble {
    let looks = bench.until("it fails", |now| matches!(now.state, State::Failed(_)));
    let State::Failed(why) = looks.last().unwrap().state.clone() else {
        panic!("it does not");
    };
    why
}

#[test]
fn a_helper_that_ends_hangs_or_finds_damage_ends_its_video_alone() {
    assert_eq!(fails("leaves 1000"), Trouble::Lost);
    assert_eq!(fails("damaged 1000"), Trouble::Damaged);
    assert_eq!(fails("hangs 1000"), Trouble::TooSlow);
    assert_eq!(fails("half 1000"), Trouble::TooSlow);
    assert_eq!(fails("stops 1000"), Trouble::TooSlow);
}

#[test]
fn a_video_whose_helper_stops_stands_there_and_says_that_it_waits_before_it_fails() {
    // By the player's clock and by the system's.
    for words in ["hangs 1000", "stops 1000"] {
        let mut bench = open(words, Room::default()).unwrap();
        bench.begins();
        bench.video.play();
        let mut waited = None;
        let begin = Instant::now();
        let failed = loop {
            let now = bench.video.now();
            assert!(now.place <= ms(120), "two pictures came: {:?}", now.place);
            if now.is_waiting {
                assert_eq!(now.state, State::Playing);
                waited.get_or_insert(begin.elapsed());
            }
            if let State::Failed(why) = now.state {
                assert!(!now.is_waiting);
                break why;
            }
            assert!(begin.elapsed() < PATIENCE);
            std::thread::sleep(ms(5));
        };
        assert!(waited.unwrap() >= ms(1_000));
        assert_eq!(failed, Trouble::TooSlow);
    }
}

/// Its pictures have no room left, since nothing plays them: only the sound tells that it hangs.
#[test]
fn a_helper_that_sends_its_pictures_and_never_its_sound_hangs() {
    assert_eq!(fails("soundless 60000"), Trouble::TooSlow);
}

#[test]
fn a_helper_that_sends_more_than_it_may_is_ended() {
    assert_eq!(fails("floods 60000"), Trouble::Broken);
    assert_eq!(fails("floods-sound 60000"), Trouble::Broken);
    assert_eq!(fails("huge 1000"), Trouble::Broken);
}

#[test]
fn a_video_that_stands_for_longer_than_a_helper_may_hang_plays_on() {
    let mut bench = open("plays 60000", Room::default()).unwrap();
    bench.begins();
    // Longer than this helper is given.
    std::thread::sleep(Duration::from_millis(2_500));
    bench.video.play();
    bench.until("it plays on", |now| now.place > ms(500));
}

#[test]
fn a_dropped_video_returns_at_once_and_its_helper_is_gone() {
    for words in ["plays 60000", "silent 60000", "hangs 1000"] {
        let mut bench = open(words, Room::default()).unwrap();
        bench.video.play();
        bench.begins();
        let begin = Instant::now();
        drop(bench);
        assert!(begin.elapsed() < ms(500), "{:?}", begin.elapsed());
        none_is_left();
    }
}

#[test]
fn a_helper_that_isnt_let_run_is_as_one_that_isnt_there() {
    let file = Helper::at("/etc/passwd").within(ms(500));
    let opened = Video::open(&file, said("plays 1"), Nowhere, || ());
    assert_eq!(opened.err(), Some(Trouble::NotHere));
}
