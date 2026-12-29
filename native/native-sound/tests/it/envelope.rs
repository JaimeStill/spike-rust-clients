//! An [`Envelope`]: what it says of a sound that is known, while it is read and after. What a file does that was made to do
//! harm is in `hostile.rs`.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use native_sound::{Decoder, Envelope, Fault, Known, Piece, Progress, Read};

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
fn a_source_that_never_returns_ends_the_envelope_and_what_it_gave_stays() {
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
    let envelope = Envelope::within(Duration::from_millis(300), move || Ok(source));
    assert_eq!(over(&envelope).progress, Progress::Stopped(Fault::TooSlow));
    assert!(is_near(
        envelope.loudest(Duration::ZERO, HUNDREDTH, 1)[0],
        0.25
    ));
    drop(lets_go);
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
    /// rest and more.
    #[test]
    fn a_sound_has_no_gap_on_a_slow_machine_while_its_envelope_is_read() {
        // Those that are begun from here on are held to it too.
        let mut core = rustix::thread::CpuSet::new();
        let own = rustix::thread::sched_getaffinity(None).unwrap();
        core.set((0..1_024).find(|&at| own.is_set(at)).unwrap());
        rustix::thread::sched_setaffinity(None, &core).unwrap();

        let source = |cost: Duration| {
            let mut at = 0;
            Told::new(move |number| {
                work(cost);
                at += 100;
                Ok(Read::Piece(Piece {
                    number,
                    at: at - 100,
                    samples: vec![0.1; 100],
                }))
            })
        };
        let server = Server::default();
        let mut sound = source(Duration::from_millis(60));
        sound.length = None;
        let player = Player::new(sound, server.clone(), |_| {}).unwrap();
        let mut file = source(Duration::from_millis(5));
        file.length = None;
        let envelope = Envelope::read(move || Ok(file));
        player.play();
        thread::sleep(Duration::from_secs(10));
        let heard = server.heard.load(Ordering::Relaxed);
        let lacked = server.lacked.load(Ordering::Relaxed);
        let read = envelope.known().until;
        println!("{heard} ms heard, {lacked} ms of gaps, {read:?} of the envelope read");
        assert!(heard > 8_000, "{heard}");
        assert!(read > Duration::from_secs(10), "it was at work: {read:?}");
        assert_eq!(lacked, 0);
    }
}
