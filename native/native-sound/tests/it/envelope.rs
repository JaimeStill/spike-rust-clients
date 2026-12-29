//! An [`Envelope`]: what it says of a sound that is known, while it is read and after. What a file does that was made to do
//! harm is in `hostile.rs`.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use native_sound::{Decoder, Envelope, Fault, Known, MOST_STUCK, Piece, Progress, Read};

#[cfg(target_os = "linux")]
use crate::support::PATIENCE;
use crate::support::{Told, eventually, wav_head, written};

const HUNDREDTH: Duration = Duration::from_millis(10);

/// It, once no more comes.
pub fn over(envelope: &Envelope) -> Known {
    eventually("it is over", || {
        envelope.known().progress != Progress::Reading
    });
    envelope.known()
}

fn is_near(told: Option<f32>, height: f32) -> bool {
    told.is_some_and(|told| (told - height).abs() <= 0.005)
}

/// Two channels, the right one the louder, at a rate whose hundredths are no whole number of frames.
#[test]
fn a_file_is_as_loud_as_its_louder_channel_and_its_silence_is_none() {
    // Seconds of a loud tone, a hundredth of it, silence, and the loudest that there is.
    let parts: [i16; 4] = [16_384, 164, 0, -32_768];
    let mut bytes = wav_head(22_050, 2, 4 * 4 * 22_050);
    for part in parts {
        for _ in 0..22_050 {
            bytes.extend((part / 4).to_le_bytes());
            bytes.extend(part.to_le_bytes());
        }
    }
    let file = written("envelope.wav", &bytes);
    let path = file.to_path_buf();
    let envelope = Envelope::read(move || Decoder::at(&path));
    let known = over(&envelope);
    assert_eq!(
        known,
        Known {
            until: Duration::from_secs(4),
            progress: Progress::Whole
        }
    );
    let all = envelope.loudest(Duration::ZERO, HUNDREDTH, 401);
    for (at, (told, height)) in all
        .iter()
        .zip([0.5, 0.005, 0.0, 1.0].iter().flat_map(|it| [it; 100]))
        .enumerate()
    {
        assert!(is_near(*told, *height), "{at}: {told:?} for {height}");
    }
    assert_eq!(
        all[250],
        Some(0.0),
        "silence is told apart from what is quiet"
    );
    assert!(all[150] > Some(0.0));
    assert_eq!(all[400], None, "nothing is past the end");
    // A stretch over the edge has what is loud of it, and one shorter than a hundredth what it lies in.
    let edge = envelope.loudest(Duration::from_millis(1_985), Duration::from_millis(35), 2);
    assert!(is_near(edge[0], 0.005) && edge[1] == Some(0.0), "{edge:?}");
    let within = envelope.loudest(Duration::from_millis(992), Duration::from_millis(2), 3);
    assert!(within.iter().all(|told| is_near(*told, 0.5)), "{within:?}");
}

/// Long stretches are looked up in coarser ones.
#[test]
fn a_stretch_is_as_loud_as_the_loudest_hundredth_that_begins_in_it() {
    let mut seed = 1_u64;
    let mut below = move |most: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % most
    };
    // The loud ones stand where one coarser one ends and the next begins, each 64 long, and no two are alike, so that one that is
    // missed there shows.
    #[expect(clippy::cast_precision_loss, reason = "it is small")]
    let heights: Vec<f32> = (0..1_000)
        .map(|at| (at, below(1_000) as f32 / 2_000.0))
        .map(|(at, low)| {
            if matches!(at % 64, 0 | 63) {
                0.5 + low
            } else {
                low
            }
        })
        .collect();
    let samples: Vec<f32> = heights.iter().flat_map(|height| [*height; 10]).collect();
    let mut at = 0_usize;
    let source = Told::new(move |number| {
        let end = (at + 333).min(samples.len());
        let piece = Piece {
            number,
            at: u64::try_from(at).unwrap(),
            samples: samples[at..end].to_vec(),
        };
        let done = at == end;
        at = end;
        Ok(if done {
            Read::End { number, at: None }
        } else {
            Read::Piece(piece)
        })
    });
    let envelope = Envelope::read(move || Ok(source));
    assert_eq!(over(&envelope).progress, Progress::Whole);
    for turn in 0..2_000 {
        let from = below(10_000);
        let each = 1 + below(if turn % 2 == 0 { 100 } else { 4_000 });
        let told = envelope.loudest(Duration::from_millis(from), Duration::from_millis(each), 3);
        for (stretch, told) in (0..).zip(told) {
            let (start, end) = (from + stretch * each, from + (stretch + 1) * each);
            let begin_in = (0_u64..).zip(&heights).filter(|(at, _)| {
                let begins = (start..end).contains(&(at * 10));
                let none_does = start.div_ceil(10) == end.div_ceil(10);
                begins || (none_does && *at == start / 10)
            });
            let loudest = begin_in.map(|(_, height)| *height).reduce(f32::max);
            assert!(
                told.is_none() == loudest.is_none()
                    && told
                        .zip(loudest)
                        .is_none_or(|(told, own)| (told - own).abs() <= 0.005),
                "{start} to {end}: {told:?}, not {loudest:?}"
            );
        }
    }
}

/// Each beside its own loud places, and no single loud one: a click in a quiet recording doesn't flatten the rest.
#[test]
fn a_quiet_sound_is_lifted_by_its_own_loud_places_and_silence_isn_t() {
    let near = |scale: f32, own: f32| (scale / own - 1.0).abs() < 0.03;
    // How loud most of it is and how many hundredths are heard, how many are silent, and what is louder: how loud, and for how many.
    for (case, (quiet, heard), silent, (loud, times), scale) in [
        ("as loud as can be", (1.0, 1_000), 0, (1.0, 0), 1.0),
        ("quiet", (0.25, 1_000), 0, (1.0, 0), 4.0),
        (
            "quiet, with a click of 90 ms",
            (0.25, 1_000),
            0,
            (1.0, 9),
            4.0,
        ),
        (
            "quiet, with as much that is loud as isn't rare",
            (0.25, 1_000),
            0,
            (1.0, 11),
            1.0,
        ),
        (
            "quiet for a tenth of it, and else silent",
            (0.25, 1_000),
            9_000,
            (1.0, 9),
            4.0,
        ),
        (
            "the same, with more that is loud",
            (0.25, 1_000),
            9_000,
            (1.0, 20),
            1.0,
        ),
        (
            "calls over a constant hiss",
            (0.1, 1_000),
            0,
            (0.5, 80),
            2.0,
        ),
        ("nothing but noise", (0.001, 1_000), 0, (1.0, 9), 8.0),
        ("nothing at all", (0.0, 1_000), 0, (1.0, 0), 1.0),
        ("half a second, with a click", (0.25, 50), 0, (1.0, 1), 4.0),
    ] {
        let parts = [(silent, 0.0), (heard - times, quiet), (times, loud)];
        let heights = parts
            .iter()
            .flat_map(|&(count, height)| vec![height; count * 10]);
        let mut samples: Option<Vec<f32>> = Some(heights.collect());
        let (lets_go, goes_on) = mpsc::channel::<()>();
        let source = Told::new(move |number| match samples.take() {
            Some(samples) => Ok(Read::Piece(Piece {
                number,
                at: 0,
                samples,
            })),
            None if goes_on.try_recv() == Err(mpsc::TryRecvError::Empty) => Ok(Read::Later),
            None => Ok(Read::End { number, at: None }),
        });
        let envelope = Envelope::read(move || Ok(source));
        eventually("it is read", || envelope.known().until > Duration::ZERO);
        assert_eq!(envelope.scale(), None, "{case}: more may come");
        drop(lets_go);
        over(&envelope);
        let found = envelope.scale().unwrap_or_default();
        assert!(near(found, scale), "{case}: {found}");
    }
}

/// It isn't drawn before ten minutes are read, and not anew by each that comes after them.
#[test]
fn a_long_sound_has_its_scale_after_ten_minutes_and_once_more_at_its_end() {
    let (goes_on, may) = mpsc::channel::<()>();
    let mut minutes = 0;
    let source = Told::new(move |number| {
        // It waits before the tenth minute and before the end, to be looked at there.
        if (minutes == 9 || minutes == 20) && may.try_recv().is_err() {
            return Ok(Read::Later);
        }
        minutes += 1;
        if minutes > 20 {
            return Ok(Read::End { number, at: None });
        }
        let loud = if minutes <= 10 { 0.25 } else { 0.5 };
        Ok(Read::Piece(Piece {
            number,
            at: (minutes - 1) * 60_000,
            samples: vec![loud; 60_000],
        }))
    });
    let envelope = Envelope::read(move || Ok(source));
    let after = |minutes: u64| {
        // The last hundredth may still rise.
        let until = Duration::from_secs(minutes * 60) - Duration::from_millis(10);
        eventually("it is read so far", || envelope.known().until >= until);
        envelope.scale().map(f32::round)
    };
    assert_eq!(after(9), None);
    goes_on.send(()).unwrap();
    assert_eq!(after(20), Some(4.0), "by its first ten");
    assert_eq!(envelope.known().progress, Progress::Reading);
    goes_on.send(()).unwrap();
    over(&envelope);
    assert_eq!(after(20), Some(2.0), "by all of it");
}

#[test]
fn what_shows_while_it_fills_in_stays_as_it_is() {
    let (give, given) = mpsc::channel::<Vec<f32>>();
    let mut at = 0_u64;
    let source = Told::new(move |number| match given.try_recv() {
        Ok(samples) => {
            let place = at;
            at += u64::try_from(samples.len()).unwrap();
            Ok(Read::Piece(Piece {
                number,
                at: place,
                samples,
            }))
        }
        Err(mpsc::TryRecvError::Empty) => Ok(Read::Later),
        Err(mpsc::TryRecvError::Disconnected) => Ok(Read::End { number, at: None }),
    });
    let envelope = Envelope::read(move || Ok(source));
    assert_eq!(envelope.known().until, Duration::ZERO);
    assert_eq!(envelope.loudest(Duration::ZERO, HUNDREDTH, 2), [None, None]);

    // The third hundredth is known by half, and gets louder.
    give.send(vec![0.25; 25]).unwrap();
    let until = |place: u64| {
        eventually("that much is known", || {
            envelope.known().until == Duration::from_millis(place)
        });
        assert_eq!(envelope.known().progress, Progress::Reading);
    };
    until(20);
    let before = envelope.loudest(Duration::ZERO, HUNDREDTH, 4);
    assert!(
        is_near(before[1], 0.25) && before[2..] == [None, None],
        "{before:?}"
    );
    let wide = envelope.loudest(Duration::ZERO, HUNDREDTH * 3, 1);
    assert_eq!(
        wide,
        [None],
        "a stretch isn't told before all of it is known"
    );
    give.send(vec![1.0; 10]).unwrap();
    until(30);
    let after = envelope.loudest(Duration::ZERO, HUNDREDTH, 4);
    assert_eq!(after[..2], before[..2]);
    assert!(is_near(after[2], 1.0) && after[3].is_none(), "{after:?}");
    // At the end what is left counts, though it is less than a hundredth.
    drop(give);
    assert_eq!(over(&envelope).until, Duration::from_millis(40));
    assert!(is_near(
        envelope.loudest(Duration::ZERO, HUNDREDTH, 4)[3],
        1.0
    ));
}

#[test]
fn a_dropped_envelope_leaves_nothing_whatever_it_was_doing() {
    // One that always has more, and one that never has any.
    let piece = |number| {
        Read::Piece(Piece {
            number,
            at: 0,
            samples: vec![0.0; 1],
        })
    };
    for answer in [piece as fn(u32) -> Read, |_| Read::Later] {
        let source = Told::new(move |number| Ok(answer(number)));
        let (asks, is_gone) = (source.asks.clone(), source.is_gone.clone());
        let envelope = Envelope::read(move || Ok(source));
        eventually("it reads", || asks.load(Ordering::Relaxed) > 3);
        assert!(!is_gone.load(Ordering::Acquire));
        drop(envelope);
        eventually("its file is closed", || is_gone.load(Ordering::Acquire));
    }
}

#[test]
fn what_never_returns_ends_the_envelope_and_counts_as_stuck() {
    let slowest = Duration::from_millis(300);
    let (lets_go, goes_on) = mpsc::channel::<()>();
    let mut turn = 0;
    let source = Told::new(move |number| {
        turn += 1;
        if turn > 1 {
            let _ = goes_on.recv();
        }
        Ok(Read::Piece(Piece {
            number,
            at: 0,
            samples: vec![0.25; 100],
        }))
    });
    let envelope = Envelope::within(slowest, move || Ok(source));
    assert_eq!(over(&envelope).progress, Progress::Stopped(Fault::TooSlow));
    let gave = envelope.loudest(Duration::ZERO, HUNDREDTH, 1);
    assert!(is_near(gave[0], 0.25), "what it gave stays: {gave:?}");

    // An opening has no limit of its own here, as a decoder's has.
    let mut held = vec![lets_go];
    for _ in 1..MOST_STUCK {
        let (lets_go, goes_on) = mpsc::channel::<()>();
        let never = move || goes_on.recv().map_err(|_| Fault::Broken);
        let envelope = Envelope::within(slowest, move || {
            never().map(|()| Told::new(|_| Ok(Read::Later)))
        });
        assert_eq!(over(&envelope).progress, Progress::Stopped(Fault::TooSlow));
        held.push(lets_go);
    }
    let ready = || Ok(Told::new(|_| Ok(Read::Later)));
    let refused = Envelope::within(slowest, ready);
    assert_eq!(over(&refused).progress, Progress::Stopped(Fault::Stuck));
}

/// A part of the sound may be left out by the file, and a piece may be longer than what is put in at once.
#[test]
fn what_a_file_skips_is_silent_and_what_follows_stands_in_its_place() {
    // Frames of a millisecond: a second at 0, and two minutes from the hundredth second on.
    let mut pieces = [(0, vec![0.5; 1_000]), (100_000, vec![0.25; 120_000])].into_iter();
    let source = Told::new(move |number| {
        Ok(match pieces.next() {
            Some((at, samples)) => Read::Piece(Piece {
                number,
                at,
                samples,
            }),
            None => Read::End { number, at: None },
        })
    });
    let envelope = Envelope::read(move || Ok(source));
    assert_eq!(over(&envelope).until, Duration::from_secs(220));
    let seconds = envelope.loudest(Duration::ZERO, Duration::from_secs(1), 221);
    for (at, told) in seconds.iter().enumerate() {
        let is_right = match at {
            0 => is_near(*told, 0.5),
            1..100 => *told == Some(0.0),
            100..220 => is_near(*told, 0.25),
            _ => told.is_none(),
        };
        assert!(is_right, "{at}: {told:?}");
    }
}

/// The ear comes first: what reads for the eye runs where nothing else wants to.
#[cfg(target_os = "linux")]
#[test]
fn it_is_read_on_a_thread_that_gives_way_to_all_others() {
    let own = || rustix::process::getpriority_process(None).unwrap();
    let (tell, told) = mpsc::channel();
    let source = Told::new(move |number| {
        let _ = tell.send(own());
        Ok(Read::End { number, at: None })
    });
    let _envelope = Envelope::read(move || Ok(source));
    assert_eq!(told.recv_timeout(PATIENCE), Ok(19));
    assert!(own() < 19, "the thread that asked for it is as it was");
}

#[cfg(target_os = "linux")]
mod stress {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use native_sound::{Ear, Envelope, Fault, Output, Piece, Player, Read, Shape, Speaker};
    use rustix::time::{ClockId, clock_gettime};

    use crate::support::Told;

    /// Takes so much of the processor.
    fn work(time: Duration) {
        let now = || Duration::try_from(clock_gettime(ClockId::ThreadCPUTime)).unwrap();
        let begun = now();
        while now() - begun < time {}
    }

    /// What a sound server is to a player: it hears a frame each millisecond, holds 200, and counts those that it lacked.
    #[derive(Clone, Default)]
    struct Server {
        held: Arc<Mutex<u64>>,
        runs: Arc<AtomicBool>,
        heard: Arc<AtomicU64>,
        lacked: Arc<AtomicU64>,
    }

    impl Speaker for Server {
        fn open(&mut self, _: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
            ear.wants(200);
            let server = self.clone();
            thread::spawn(move || {
                let mut last = Instant::now();
                loop {
                    thread::sleep(Duration::from_millis(5));
                    let due = u64::try_from(last.elapsed().as_millis()).unwrap();
                    last += Duration::from_millis(due);
                    if !server.runs.load(Ordering::Relaxed) {
                        continue;
                    }
                    let mut held = server.held.lock().unwrap();
                    let count = due.min(*held);
                    *held -= count;
                    drop(held);
                    server.lacked.fetch_add(due - count, Ordering::Relaxed);
                    let heard = server.heard.fetch_add(count, Ordering::Relaxed) + count;
                    ear.wants(count);
                    ear.heard(0, heard, Instant::now());
                }
            });
            Ok(Box::new(self.clone()))
        }
    }

    impl Output for Server {
        fn write(&mut self, samples: &[f32]) -> Result<(), Fault> {
            *self.held.lock().unwrap() += u64::try_from(samples.len()).unwrap();
            Ok(())
        }
        fn run(&mut self, runs: bool) -> Result<(), Fault> {
            self.runs.store(runs, Ordering::Relaxed);
            Ok(())
        }
        fn flush(&mut self, _: u32) -> Result<(), Fault> {
            Ok(())
        }
        fn finish(&mut self) -> Result<(), Fault> {
            Ok(())
        }
        fn ask(&mut self) -> Result<(), Fault> {
            Ok(())
        }
    }

    /// One core for all, so slow that the sound alone takes 60 of each 100 ms of it, and an envelope that would take the
    /// rest and more. Whoever draws asks it all the while, and doesn't wait for its thread, which seldom gets a turn.
    #[test]
    fn a_sound_has_no_gap_and_no_frame_waits_on_a_slow_machine_while_its_envelope_is_read() {
        // Those that are begun from here on are held to it too.
        let mut core = rustix::thread::CpuSet::new();
        let own = rustix::thread::sched_getaffinity(None).unwrap();
        core.set((0..1_024).find(|&at| own.is_set(at)).unwrap());
        rustix::thread::sched_setaffinity(None, &core).unwrap();

        let source = |cost: Duration, shape: Shape, frames: u16| {
            let mut at = 0;
            let samples = vec![0.1; usize::from(frames) * shape.channels()];
            let mut source = Told::new(move |number| {
                work(cost);
                at += u64::from(frames);
                Ok(Read::Piece(Piece {
                    number,
                    at: at - u64::from(frames),
                    samples: samples.clone(),
                }))
            });
            (source.shape, source.length) = (shape, None);
            source
        };
        let server = Server::default();
        let slow = Shape::new(1_000, 1).unwrap();
        let sound = source(Duration::from_millis(60), slow, 100);
        let player = Player::new(sound, server.clone(), |_| {}).unwrap();
        // So many samples that working them out is most of what its thread does, and so little else that a piece is there
        // thousands of times a second, as a file's are.
        let fast = Shape::new(384_000, 2).unwrap();
        let file = source(Duration::from_micros(10), fast, u16::MAX);
        let asks = file.asks.clone();
        let envelope = Envelope::read(move || Ok(file));
        player.play();
        let begun = Instant::now();
        let mut answers = Vec::new();
        while begun.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(5));
            let asked = Instant::now();
            let known = envelope.known().until;
            let each = Duration::from_millis(35);
            let _ = envelope.loudest(known.saturating_sub(each * 215), each, 215);
            answers.push(asked.elapsed());
        }
        let heard = server.heard.load(Ordering::Relaxed);
        let lacked = server.lacked.load(Ordering::Relaxed);
        let read = envelope.known().until;
        let asks = asks.load(Ordering::Relaxed);
        let late = Duration::from_millis(20);
        let late = answers.iter().filter(|&&it| it > late).count();
        println!(
            "{heard} ms heard, {lacked} ms of gaps, {asks} pieces of the envelope read, {late} of {} answers late, the slowest in {:?}",
            answers.len(),
            answers.iter().max()
        );
        assert!(heard > 8_000, "{heard}");
        assert!(read > Duration::from_secs(10), "it was at work: {read:?}");
        // Two threads that wake each other for each take the core from the sound. With few and dear ones that isn't seen.
        assert!(asks > 10_000, "its pieces are cheap: {asks}");
        assert_eq!(lacked, 0);
        // The sound works for 60 ms at a time. Its turn may begin just as the envelope's thread puts a piece in, and one answer
        // waits for that. Where each piece is worked out so, many do.
        assert!(late <= 5, "{late} of {}", answers.len());
    }
}
