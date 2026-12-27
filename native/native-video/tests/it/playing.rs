//! What a person sees and hears of a video that plays, by a helper that does as it should.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::time::Instant;

use native_sound::Fault;
use native_video::{Now, Picture, Sound, State};

use crate::fake::{number, open};
use crate::support::{Bench, Nowhere, Room, ms};

/// Each look showed the newest picture that was due, but for the time that a look takes; and nothing older came after.
fn in_time(looks: &[Now]) {
    for pair in looks.windows(2) {
        assert!(number(&pair[1]) >= number(&pair[0]));
        assert!(pair[1].place >= pair[0].place);
    }
    for now in looks {
        let at = now.frame.as_ref().unwrap().at;
        assert!(at <= now.place, "{at:?} is shown at {:?}", now.place);
    }
}

/// How many pictures were seen between the first and the last.
fn seen(looks: &[Now]) -> usize {
    let mut numbers: Vec<_> = looks.iter().map(number).collect();
    numbers.dedup();
    numbers.len()
}

#[test]
fn a_video_shows_its_first_picture_plays_with_its_sound_and_ends() {
    let room = Room::default();
    let mut bench = open("plays 1000", room.clone()).unwrap();
    let now = bench.begins();
    assert_eq!((now.state.clone(), now.place), (State::Paused, ms(0)));
    assert_eq!((now.length, number(&now)), (Some(ms(1_000)), 0));
    assert_eq!((now.picture, now.sound), (Picture::Plays, Sound::Plays));
    assert_eq!(now.next, None, "it stands");
    let frame = now.frame.unwrap();
    // Three by two, each four thirds as wide as high, and on its side.
    assert_eq!((frame.shown(), frame.colours.is_hdr), ((2, 4), false));

    let begin = Instant::now();
    bench.video.play();
    assert_eq!(bench.video.now().state, State::Playing);
    let looks = bench.ends();
    assert!(begin.elapsed() >= ms(950), "{:?}", begin.elapsed());
    in_time(&looks);
    // Most of 25: a machine that is busy may miss some.
    assert!(seen(&looks) > 12, "{}", seen(&looks));
    let last = looks.last().unwrap();
    assert_eq!((number(last), last.place), (24, ms(1_000)));
    let heard = room.heard();
    assert_eq!(heard.len(), 96_000, "each sample, and no more");
    assert!(heard.is_sorted(), "in its order");
}

#[test]
fn a_pause_holds_picture_and_place_and_a_seek_shows_the_picture_there() {
    let room = Room::default();
    let mut bench = open("late 60000", room.clone()).unwrap();
    bench.video.play();
    bench.until("it plays", |now| now.place > ms(200));
    bench.video.pause();
    std::thread::sleep(ms(150));
    let paused = bench.video.now();
    std::thread::sleep(ms(150));
    let now = bench.video.now();
    assert_eq!((&now.state, now.place), (&State::Paused, paused.place));
    assert_eq!(now.frame, paused.frame);

    // Forth and back, faster than the helper follows, and each time what is shown last is what was asked for last.
    for to in [30_000, 2_000, 41_000, 5_000] {
        for by in 0..5 {
            bench.video.seek(ms(to + 400 * by));
        }
        let to = ms(to + 1_600);
        let picture = u64::try_from(to.as_millis()).unwrap() / 40 % 256;
        bench.until("it is there", |now| {
            now.frame.is_some() && number(now) == picture && now.place == to
        });
        // And nothing of an earlier place comes after it.
        std::thread::sleep(ms(30));
        assert_eq!(number(&bench.video.now()), picture);
    }
    let before = room.heard().len();
    bench.video.play();
    bench.until("it plays on", |now| now.place > ms(7_000));
    let heard = room.heard();
    let first = heard[before..].iter().find(|it| **it > 0.0).unwrap();
    assert!(
        (first - 0.6).abs() < 0.02,
        "6.6 seconds in, and not {first}"
    );
}

/// A window that isn't in view draws nothing, and a picture that is scrolled away isn't asked for. The sound goes on, past
/// the pictures that are sent ahead and past the time that a helper may hang, and who comes back sees the picture of that
/// place at once.
#[test]
fn a_video_that_nobody_looks_at_goes_on_and_is_at_its_place_when_one_does() {
    // Led by the sound, and by the system's clock.
    for words in ["in-order 60000", "silent 60000"] {
        let room = Room::default();
        let mut bench = open(words, room.clone()).unwrap();
        bench.begins();
        bench.video.play();
        std::thread::sleep(ms(4_000));
        let now = bench.video.now();
        assert_eq!(now.state, State::Playing, "{words}");
        assert!(now.place > ms(3_000), "{words}: {:?}", now.place);
        let behind = now.place.saturating_sub(now.frame.as_ref().unwrap().at);
        assert!(behind < ms(300), "{words}: {behind:?} behind");
        if words.starts_with("in-order") {
            assert!(room.heard().len() > 3 * 96_000, "{}", room.heard().len());
        }
    }
}

/// Plays it all, so many milliseconds, from its beginning, and once more from near its end.
fn plays_alone(bench: &mut Bench, long: u64) {
    bench.begins();
    let begin = Instant::now();
    bench.video.play();
    let looks = bench.ends();
    assert!(begin.elapsed() >= ms(long - 20), "{:?}", begin.elapsed());
    in_time(&looks);
    assert!(seen(&looks) > 7, "{}", seen(&looks));
    assert_eq!(looks.last().unwrap().place, ms(long));
    bench.video.seek(ms(400));
    let now = bench.until("it is back", |now| number(now) == 10).pop();
    assert_eq!(now.unwrap().state, State::Paused, "the end stopped it");
    bench.video.play();
    bench.ends();
    // Play begins anew after the end.
    bench.video.play();
    bench.until("it begins again", |now| {
        now.state == State::Playing && now.place > ms(0) && now.place < ms(300)
    });
}

#[test]
fn a_video_without_sound_plays_by_the_systems_clock() {
    let mut bench = open("silent 600", Room::default()).unwrap();
    assert_eq!(bench.video.now().sound, Sound::None);
    plays_alone(&mut bench, 600);
}

#[test]
fn a_video_whose_sound_nothing_decodes_plays_and_says_what_is_missing() {
    let mut bench = open("unheard 600", Room::default()).unwrap();
    let Sound::NoDecoder(missing) = bench.video.now().sound else {
        panic!("it says something else");
    };
    assert_eq!(
        (&*missing.kind, &*missing.name),
        ("audio/mpeg", "a decoder")
    );
    plays_alone(&mut bench, 600);
}

#[test]
fn a_video_whose_picture_nothing_decodes_is_heard_alone() {
    let room = Room::default();
    let mut bench = open("unseen 300", room.clone()).unwrap();
    bench.video.play();
    let looks = bench.ends();
    let last = looks.last().unwrap();
    assert!(matches!(&last.picture, Picture::NoDecoder(it) if it.kind == "video/x-h264"));
    assert_eq!((last.frame.clone(), last.place), (None, ms(300)));
    assert_eq!(room.heard().len(), 28_800);
}

#[test]
fn where_no_sound_server_answers_the_picture_plays_alone_and_says_so() {
    // Longer than the sound that is sent ahead, which has to be let go for more pictures to come.
    let mut bench = open("plays 4200", Nowhere).unwrap();
    plays_alone(&mut bench, 4_200);
    assert_eq!(bench.video.now().sound, Sound::Silent(Fault::NoServer));
}

#[test]
fn a_sound_server_that_goes_away_leaves_the_picture_playing_from_its_place() {
    let room = Room::default();
    let mut bench = open("plays 1600", room.clone()).unwrap();
    bench.video.play();
    let before = bench
        .until("it plays", |now| now.place > ms(300))
        .pop()
        .unwrap();
    room.leaves();
    let looks = bench.until("it goes on", |now| {
        now.sound == Sound::Silent(Fault::ServerGone) && now.place > ms(700)
    });
    let after = looks.iter().find(|it| it.sound != Sound::Plays).unwrap();
    assert!(after.place >= before.place, "{:?}", after.place);
    assert!(after.place < before.place + ms(300), "{:?}", after.place);
    assert_eq!(bench.ends().last().unwrap().place, ms(1_600));
}

/// Play tries the server again: the picture goes on without it where it is still away, and with it once it is back.
#[test]
fn play_brings_the_sound_back_once_its_server_is_there() {
    let room = Room::default();
    let mut bench = open("plays 60000", room.clone()).unwrap();
    bench.video.play();
    bench.until("it plays", |now| now.place > ms(300));
    room.is_away(true);
    room.leaves();
    let silent = |now: &Now| now.sound != Sound::Plays;
    bench.until("it is silent", |now| silent(now) && now.place > ms(700));
    // A person goes elsewhere meanwhile, which asks the helper by numbers of its own.
    for to in [5_000, 9_000, 7_000] {
        bench.video.seek(ms(to));
    }
    bench.until("it plays there", |now| now.place > ms(7_100));
    let before = room.heard().len();
    bench.video.pause();
    bench.video.play();
    let looks = bench.until("it goes on in silence", |now| now.place > ms(7_500));
    assert!(looks.iter().all(silent), "it said that it was heard");
    room.is_away(false);
    bench.video.pause();
    let from = bench.video.now().place;
    bench.video.play();
    bench.until("it is heard", |now| now.sound == Sound::Plays);
    let looks = bench.until("it plays on", |now| now.place > from + ms(400));
    in_time(&looks);
    let heard = room.heard();
    let first = heard[before..].iter().find(|it| **it > 0.0).unwrap();
    // Each hundredth of a second sounds as itself.
    let past = (first - from.as_secs_f32()).rem_euclid(1.0);
    assert!(!(0.03..0.98).contains(&past), "{first} at {from:?}");
}

#[test]
fn a_sound_that_is_shorter_than_its_pictures_ends_in_silence_and_they_play_on() {
    let room = Room::default();
    let mut bench = open("short-sound 1000", room.clone()).unwrap();
    bench.begins();
    bench.video.play();
    let looks = bench.ends();
    in_time(&looks);
    assert_eq!(number(looks.last().unwrap()), 24);
    let heard = room.heard();
    assert_eq!(heard.len(), 96_000);
    assert!(heard[48_000..].iter().all(|it| *it == 0.0));
}
