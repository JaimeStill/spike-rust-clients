//! The rules of playing, with no file, no output and no clock: each test says what happened, when, and what is next.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::time::Duration;

use native_sound::transport::{ASKED_EVERY, Do, GOES_ON, LATER, SILENT, Transport};
use native_sound::{Event, Fault, Shape, State};

const RATE: usize = 1_000;

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// A frame is a millisecond, and the whole is ten seconds.
fn transport() -> Transport {
    Transport::new(Shape::new(1_000, 1).unwrap(), Some(ms(10_000)))
}

/// Does what is next until there is nothing more, with an output that takes 200 frames and a source that gives 50 at a time.
/// Gives what was done.
fn go(transport: &mut Transport, source: &mut Source, now: Duration) -> Vec<Do> {
    let mut done = Vec::new();
    while let Some(next) = transport.next(now) {
        done.push(next);
        assert!(done.len() < 200, "it never rests: {done:?}");
        match next {
            Do::Open => {
                transport.opened(now);
                transport.wants(200);
            }
            Do::Seek { number, to } => {
                *source = Source {
                    number,
                    at: to,
                    end: source.end,
                }
            }
            Do::Read if source.at >= source.end => transport.ended(source.number, Some(source.end)),
            Do::Read => {
                assert!(transport.piece(source.number, source.at, 50));
                source.at += 50;
            }
            Do::Write(_) | Do::Run(_) | Do::Flush(_) | Do::Finish | Do::Ask | Do::Close => {}
        }
    }
    done
}

struct Source {
    number: u32,
    at: u64,
    end: u64,
}

fn source() -> Source {
    Source {
        number: 0,
        at: 0,
        end: 10_000,
    }
}

/// One that plays, and was heard to 100 ms at 1 s.
fn playing() -> (Transport, Source) {
    let mut transport = transport();
    let mut source = source();
    transport.play();
    go(&mut transport, &mut source, ms(0));
    transport.wants(1_000);
    go(&mut transport, &mut source, ms(500));
    transport.heard(0, 100, ms(1_000));
    go(&mut transport, &mut source, ms(1_000));
    (transport, source)
}

fn place(transport: &Transport, now: u64) -> Duration {
    transport.moving(ms(now)).0
}

#[test]
fn nothing_is_opened_until_it_is_played_and_nothing_runs_before_there_is_sound() {
    let mut transport = transport();
    let mut source = source();
    assert_eq!(transport.next(ms(0)), None);
    assert_eq!((transport.state(), transport.due()), (State::Paused, None));
    transport.play();
    let done = go(&mut transport, &mut source, ms(0));
    let filled = [Do::Read, Do::Write(50)].repeat(4);
    assert_eq!(
        done,
        [vec![Do::Open], filled, vec![Do::Run(true), Do::Ask]].concat()
    );
    assert_eq!(transport.state(), State::Playing);

    // Where the source has nothing yet, the output is open and waits for it, paused.
    let mut transport = self::transport();
    transport.play();
    assert_eq!(transport.next(ms(0)), Some(Do::Open));
    transport.opened(ms(0));
    transport.wants(200);
    assert_eq!(transport.next(ms(0)), Some(Do::Read));
    transport.later(ms(0));
    assert_eq!(transport.next(ms(0)), None);
}

#[test]
fn the_place_goes_on_between_two_answers_and_no_further_than_half_a_second() {
    let (mut transport, mut source) = playing();
    assert_eq!(place(&transport, 1_000), ms(100));
    assert_eq!(place(&transport, 1_070), ms(170));
    assert_eq!(place(&transport, 9_000), ms(100) + GOES_ON);
    transport.heard(0, 180, ms(1_080));
    go(&mut transport, &mut source, ms(1_080));
    assert_eq!(place(&transport, 1_090), ms(190));
    // An output that takes nothing more stands, and so does the place.
    transport.heard(0, 180, ms(1_180));
    assert_eq!(place(&transport, 1_400), ms(180));
}

/// A fault would else leave the place wherever the clock was as it came.
#[test]
fn the_place_stands_where_nothing_more_was_given() {
    let (mut transport, _) = playing();
    transport.heard(0, 1_180, ms(1_200));
    assert_eq!(place(&transport, 1_210), ms(1_190));
    assert_eq!(place(&transport, 1_300), ms(1_200));
    transport.failed(Fault::Damaged, ms(1_300));
    assert_eq!(place(&transport, 1_300), ms(1_200));
}

#[test]
fn an_answer_that_counts_back_or_past_what_was_given_moves_nothing_wrong() {
    let (mut transport, _) = playing();
    transport.heard(0, 60, ms(1_100));
    assert_eq!(place(&transport, 1_100), ms(100));
    transport.heard(0, u64::MAX, ms(1_200));
    assert_eq!(place(&transport, 1_200), ms(1_200), "no more was given");
}

#[test]
fn a_pause_stops_the_output_and_the_place_and_asks_once_where_that_was() {
    let (mut transport, mut source) = playing();
    transport.pause(ms(1_050));
    assert_eq!(
        (transport.state(), place(&transport, 5_000)),
        (State::Paused, ms(150))
    );
    assert_eq!(
        go(&mut transport, &mut source, ms(1_050)),
        [Do::Run(false), Do::Ask]
    );
    transport.heard(0, 153, ms(1_051));
    assert_eq!(place(&transport, 5_000), ms(153));
    assert_eq!(go(&mut transport, &mut source, ms(1_052)), []);
    assert_eq!(transport.due(), None, "a paused sound wakes nobody");
    transport.play();
    assert_eq!(
        go(&mut transport, &mut source, ms(9_000)),
        [Do::Run(true), Do::Ask]
    );
    assert_eq!(place(&transport, 9_000), ms(153));
}

#[test]
fn a_seek_stops_empties_and_fills_the_output_before_it_runs_again() {
    let (mut transport, mut source) = playing();
    transport.seek(ms(7_000));
    assert_eq!(
        (transport.state(), place(&transport, 1_000)),
        (State::Playing, ms(7_000))
    );
    let done = go(&mut transport, &mut source, ms(1_000));
    let seek = Do::Seek {
        number: 1,
        to: 7_000,
    };
    assert_eq!(done[..3], [Do::Run(false), Do::Flush(1), seek]);
    // What was asked of the output before, and is not answered by sound yet, says nothing of the new place.
    transport.heard(0, 900, ms(1_010));
    assert_eq!(place(&transport, 1_010), ms(7_000));
    transport.wants(200);
    let done = go(&mut transport, &mut source, ms(1_020));
    assert_eq!(done[..2], [Do::Read, Do::Write(50)]);
    transport.heard(1, 30, ms(1_100));
    assert_eq!(place(&transport, 1_110), ms(7_040));
}

#[test]
fn a_late_piece_and_a_late_end_of_an_earlier_seek_are_dropped() {
    let (mut transport, _) = playing();
    transport.seek(ms(3_000));
    // Before the source even hears of the seek, and after.
    assert!(!transport.piece(0, 1_100, 50));
    transport.ended(0, Some(1_150));
    while let Some(next) = transport.next(ms(1_000)) {
        if matches!(next, Do::Seek { .. }) {
            break;
        }
    }
    assert!(!transport.piece(0, 1_100, 50));
    transport.ended(0, Some(1_150));
    assert_eq!(transport.length(), Some(ms(10_000)));
    assert!(transport.piece(1, 3_000, 50));
}

#[test]
fn it_ends_when_the_last_of_it_was_heard_and_plays_from_the_beginning_after() {
    let (mut transport, mut source) = playing();
    transport.seek(ms(9_900));
    transport.wants(1_000);
    let done = go(&mut transport, &mut source, ms(1_000));
    assert!(done.contains(&Do::Finish));
    // That an earlier run was heard whole says nothing of this one.
    transport.drained(0);
    assert_eq!(
        (transport.state(), transport.events()),
        (State::Playing, vec![])
    );
    transport.drained(1);
    assert_eq!(
        (transport.state(), transport.events()),
        (State::Ended, vec![Event::Ended])
    );
    assert_eq!(place(&transport, 1_500), ms(10_000));
    // Told twice, it ended once.
    transport.drained(1);
    transport.heard(1, 100, ms(1_600));
    assert_eq!(transport.events(), []);
    assert_eq!(go(&mut transport, &mut source, ms(1_600)), [Do::Run(false)]);

    transport.play();
    assert_eq!(
        (transport.state(), place(&transport, 1_700)),
        (State::Playing, ms(0))
    );
    assert!(go(&mut transport, &mut source, ms(1_700)).contains(&Do::Seek { number: 2, to: 0 }));
}

#[test]
fn an_output_that_never_says_it_is_drained_ends_by_its_count() {
    let (mut transport, mut source) = playing();
    transport.seek(ms(9_900));
    transport.wants(1_000);
    go(&mut transport, &mut source, ms(1_000));
    transport.heard(1, 99, ms(1_100));
    assert_eq!(transport.state(), State::Playing);
    transport.heard(1, 100, ms(1_101));
    assert_eq!(transport.state(), State::Ended);
}

#[test]
fn the_true_end_corrects_a_length_that_was_told_wrong() {
    let (mut transport, mut source) = playing();
    source.end = 600;
    transport.seek(ms(8_000));
    source.at = 8_000;
    transport.wants(100);
    go(&mut transport, &mut source, ms(1_000));
    assert_eq!(
        (transport.length(), place(&transport, 1_000)),
        (Some(ms(600)), ms(600))
    );
    transport.heard(1, 0, ms(1_010));
    assert_eq!(transport.state(), State::Ended);
}

#[test]
fn a_seek_after_the_end_waits_there_and_a_seek_past_the_end_is_the_end() {
    let (mut transport, mut source) = playing();
    transport.seek(ms(99_000));
    assert_eq!(place(&transport, 1_000), ms(10_000));
    transport.wants(100);
    let done = go(&mut transport, &mut source, ms(1_000));
    let number = 1;
    assert!(done.contains(&Do::Seek { number, to: 10_000 }), "{done:?}");
    transport.drained(1);
    assert_eq!(transport.state(), State::Ended);
    transport.seek(ms(4_000));
    assert_eq!(
        (transport.state(), place(&transport, 2_000)),
        (State::Paused, ms(4_000))
    );
    transport.play();
    assert_eq!(
        (transport.state(), place(&transport, 2_000)),
        (State::Playing, ms(4_000))
    );
}

#[test]
fn an_output_that_goes_away_keeps_the_place_and_play_opens_another_there() {
    let (mut transport, mut source) = playing();
    transport.failed(Fault::ServerGone, ms(1_040));
    let state = State::Failed(Fault::ServerGone);
    assert_eq!(
        (transport.state(), place(&transport, 1_500)),
        (state, ms(140))
    );
    transport.failed(Fault::ServerGone, ms(1_041));
    assert_eq!(transport.events(), [Event::Failed(Fault::ServerGone)]);
    // What the old one still tells is of no more account.
    transport.heard(0, 700, ms(1_050));
    transport.drained(0);
    assert_eq!(
        (transport.state(), place(&transport, 1_050)),
        (state, ms(140))
    );
    // Even where play comes before the old one is closed.
    transport.play();
    let done = go(&mut transport, &mut source, ms(2_000));
    assert_eq!(
        done[..3],
        [Do::Close, Do::Seek { number: 1, to: 140 }, Do::Open]
    );
    assert_eq!(transport.state(), State::Playing);
}

#[test]
fn a_damaged_file_stays_so_whatever_is_asked() {
    let (mut transport, mut source) = playing();
    transport.failed(Fault::Damaged, ms(1_000));
    assert_eq!(go(&mut transport, &mut source, ms(1_000)), [Do::Close]);
    transport.play();
    transport.seek(ms(10));
    transport.pause(ms(1_000));
    transport.play();
    assert_eq!(go(&mut transport, &mut source, ms(1_001)), []);
    assert_eq!(transport.state(), State::Failed(Fault::Damaged));
}

#[test]
fn an_output_that_stays_silent_when_asked_is_gone_but_a_program_that_slept_waits_on() {
    let (mut transport, _) = playing();
    // It was asked at 1 s. Then the machine slept for an hour: that is one look, and no silence of the output's.
    let mut now = ms(3_600_000);
    assert_eq!(transport.next(now), None);
    assert_eq!(transport.state(), State::Playing);
    let begin = now;
    while transport.state() == State::Playing {
        let due = transport.due().unwrap();
        assert!(due > now && now - begin < SILENT * 2);
        now = due;
        transport.next(now);
    }
    assert_eq!(transport.state(), State::Failed(Fault::ServerGone));
    assert!(now - begin >= SILENT - ASKED_EVERY * 2);
}

#[test]
fn a_source_with_nothing_yet_is_asked_again_once_it_has_and_nothing_is_heard_of_half_a_beginning() {
    let mut transport = transport();
    transport.play();
    assert_eq!(transport.next(ms(0)), Some(Do::Open));
    transport.opened(ms(0));
    transport.wants(200);
    assert_eq!(transport.next(ms(0)), Some(Do::Read));
    transport.later(ms(0));
    assert_eq!(transport.next(ms(1)), None);
    transport.fed();
    assert_eq!(transport.next(ms(1)), Some(Do::Read));
    assert!(transport.piece(0, 0, 50));
    assert_eq!(transport.next(ms(1)), Some(Do::Write(50)));
    assert_eq!(transport.next(ms(1)), Some(Do::Read));
    transport.later(ms(1));
    // It holds 50 of 200, and doesn't begin.
    assert_eq!(transport.next(ms(2)), None);
    // One that never says that it has something is asked all the same.
    assert_eq!(transport.due(), Some(ms(1) + LATER));
    assert_eq!(transport.next(ms(1) + LATER), Some(Do::Read));
    transport.ended(0, Some(50));
    let done = [(); 2].map(|()| transport.next(ms(200)));
    assert_eq!(done, [Some(Do::Finish), Some(Do::Run(true))]);
}

#[test]
fn a_place_that_jumps_is_heard_as_what_it_is() {
    let mut transport = transport();
    transport.play();
    transport.next(ms(0));
    transport.opened(ms(0));
    transport.wants(100);
    for at in [0, 500] {
        assert_eq!(transport.next(ms(0)), Some(Do::Read));
        assert!(transport.piece(0, at, 50));
        assert_eq!(transport.next(ms(0)), Some(Do::Write(50)));
    }
    transport.heard(0, 49, ms(10));
    assert_eq!(place(&transport, 10), ms(49));
    transport.heard(0, 60, ms(20));
    assert_eq!(place(&transport, 20), ms(510));
}

#[test]
fn an_output_that_asks_for_everything_gets_a_second_at_a_time() {
    let mut transport = transport();
    let mut source = source();
    transport.play();
    go(&mut transport, &mut source, ms(0));
    transport.wants(u64::MAX);
    transport.wants(u64::MAX);
    let done = go(&mut transport, &mut source, ms(1));
    let given: usize = done
        .iter()
        .map(|done| {
            if let Do::Write(frames) = done {
                *frames
            } else {
                0
            }
        })
        .sum();
    assert_eq!(given, RATE);
}

/// Every order of what a person, the source and the output may do, six long, and what must hold after each.
#[test]
fn no_order_of_events_breaks_it() {
    const KINDS: usize = 9;
    for order in 0..KINDS.pow(6) {
        let mut transport = transport();
        let mut now = ms(0);
        let mut order = order;
        let mut last = ms(0);
        let (mut is_open, mut writes, mut runs) = (false, 0_usize, false);
        let (mut number, mut held) = (0, 0_usize);
        for _ in 0..6 {
            now += ms(20);
            match order % KINDS {
                0 => transport.play(),
                1 => transport.pause(now),
                2 => transport.seek(ms(3_000)),
                3 => transport.wants(100),
                4 => transport.heard(number, 40, now),
                5 => transport.drained(number),
                6 => transport.failed(Fault::ServerGone, now),
                7 => transport.ended(number, Some(60)),
                _ => transport.later(now),
            }
            order /= KINDS;
            for step in 0.. {
                assert!(step < 100, "it never rests");
                let Some(next) = transport.next(now) else {
                    break;
                };
                match next {
                    Do::Open => {
                        assert!(!is_open);
                        (is_open, writes, runs) = (true, 0, false);
                        transport.opened(now);
                        transport.wants(100);
                    }
                    Do::Close => {
                        assert!(is_open);
                        is_open = false;
                    }
                    Do::Seek { number: next, .. } => (number, held) = (next, 0),
                    Do::Read => {
                        assert!(is_open && transport.piece(number, 0, 30));
                        held = 30;
                    }
                    Do::Write(frames) => {
                        assert!(is_open && frames > 0);
                        assert!(frames <= held, "of what was read before a seek");
                        held -= frames;
                        writes += frames;
                    }
                    Do::Run(next) => {
                        assert!(is_open && runs != next);
                        runs = next;
                    }
                    Do::Flush(_) => {
                        assert!(is_open && !runs, "it is emptied while it runs");
                        writes = 0;
                    }
                    Do::Finish | Do::Ask => assert!(is_open),
                }
            }
            assert!(writes <= 1_000);
            let is_still = !matches!(transport.state(), State::Playing);
            assert!(
                !is_still || !runs || !is_open,
                "{:?} and it runs",
                transport.state()
            );
            let place = transport.moving(now).0;
            assert!(transport.length().is_none_or(|length| place <= length));
            assert!(transport.moving(now + ms(3_000)).0 <= place + GOES_ON);
            last = last.max(place);
        }
    }
}
