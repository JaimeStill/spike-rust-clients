//! A [`Player`] as a screen has it, over an output and a source of the test's: nothing here makes a sound.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use native_sound::{
    Decoder, Ear, Event, Fault, Output, Piece, Player, Read, Shape, Source, Speaker, State,
};

use crate::support::{file, wav, written};

/// What an output was told.
#[derive(Debug, Clone, PartialEq)]
enum Heard {
    Open(Shape),
    Write(Vec<f32>),
    Run(bool),
    Flush(u32),
    Finish,
    Ask,
    Dropped,
}

/// An output that writes down what it is told, and answers only as the test does with its [`Ear`].
struct Fake {
    told: Sender<Heard>,
    ears: Sender<Ear>,
    refuses: Arc<Mutex<Option<Fault>>>,
    room: Arc<AtomicU64>,
}

/// One that is open. It takes as much again once it is emptied.
struct Open {
    told: Sender<Heard>,
    ear: Ear,
    room: u64,
}

impl Speaker for Fake {
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
        let _ = self.told.send(Heard::Open(shape));
        if let Some(fault) = *self.refuses.lock().unwrap() {
            return Err(fault);
        }
        let room = self.room.load(Ordering::Relaxed);
        ear.wants(room);
        let _ = self.ears.send(ear.clone());
        Ok(Box::new(Open {
            told: self.told.clone(),
            ear,
            room,
        }))
    }
}

impl Open {
    fn tell(&self, heard: Heard) -> Result<(), Fault> {
        let _ = self.told.send(heard);
        Ok(())
    }
}

impl Output for Open {
    fn write(&mut self, samples: &[f32]) -> Result<(), Fault> {
        self.tell(Heard::Write(samples.to_vec()))
    }
    fn run(&mut self, runs: bool) -> Result<(), Fault> {
        self.tell(Heard::Run(runs))
    }
    fn flush(&mut self, run: u32) -> Result<(), Fault> {
        self.ear.wants(self.room);
        self.tell(Heard::Flush(run))
    }
    fn finish(&mut self) -> Result<(), Fault> {
        self.tell(Heard::Finish)
    }
    fn ask(&mut self) -> Result<(), Fault> {
        self.tell(Heard::Ask)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = self.tell(Heard::Dropped);
    }
}

/// A player, and both ends of what it is given.
struct Bench {
    player: Player,
    told: Receiver<Heard>,
    ears: Receiver<Ear>,
    events: Receiver<Event>,
    refuses: Arc<Mutex<Option<Fault>>>,
    room: Arc<AtomicU64>,
}

/// Far longer than anything here takes.
const PATIENCE: Duration = Duration::from_secs(20);

fn bench(source: impl Source + 'static) -> Bench {
    let (told, heard) = mpsc::channel();
    let (ears, ear) = mpsc::channel();
    let (tell, events) = mpsc::channel();
    let refuses = Arc::new(Mutex::new(None));
    let room = Arc::new(AtomicU64::new(0));
    let fake = Fake {
        told,
        ears,
        refuses: Arc::clone(&refuses),
        room: Arc::clone(&room),
    };
    let player = Player::new(source, fake, move |event| {
        let _ = tell.send(event);
    });
    Bench {
        player: player.unwrap(),
        told: heard,
        ears: ear,
        events,
        refuses,
        room,
    }
}

impl Bench {
    /// So much the next output takes as it is opened, as a sound server does.
    fn has_room(&self, frames: u64) {
        self.room.store(frames, Ordering::Relaxed);
    }

    fn next(&self) -> Heard {
        self.told.recv_timeout(PATIENCE).unwrap()
    }

    /// What is told until this comes, that among it.
    fn until(&self, last: &Heard) -> Vec<Heard> {
        let mut all = Vec::new();
        while all.last() != Some(last) {
            all.push(self.next());
        }
        all
    }

    fn event(&self) -> Event {
        self.events.recv_timeout(PATIENCE).unwrap()
    }
}

/// Waits for what the player's own thread brings about.
fn eventually(what: &str, mut holds: impl FnMut() -> bool) {
    let begin = Instant::now();
    while !holds() {
        assert!(begin.elapsed() < PATIENCE, "never: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn samples(heard: &[Heard]) -> Vec<f32> {
    let written = heard.iter().filter_map(|heard| match heard {
        Heard::Write(samples) => Some(samples.as_slice()),
        _ => None,
    });
    written.flatten().copied().collect()
}

fn sweep() -> (Decoder, Vec<f32>) {
    let (bytes, samples) = wav(48_000, 48_000);
    (
        Decoder::at(&written("playing.wav", &bytes)).unwrap(),
        samples,
    )
}

#[test]
fn a_file_is_heard_sample_for_sample_and_then_it_has_ended() {
    let (decoder, whole) = sweep();
    let bench = bench(decoder);
    let now = bench.player.now();
    assert_eq!(
        (now.state, now.place, now.length),
        (State::Paused, Duration::ZERO, Some(Duration::from_secs(1)))
    );
    bench.has_room(20_000);
    bench.player.play();
    assert_eq!(
        bench.player.now().state,
        State::Playing,
        "at once, and not when the output is open"
    );
    assert_eq!(bench.next(), Heard::Open(Shape::new(48_000, 2).unwrap()));
    let ear = bench.ears.recv_timeout(PATIENCE).unwrap();
    let first = bench.until(&Heard::Ask);
    assert_eq!(samples(&first).len(), 40_000);
    ear.heard(0, 12_000, Instant::now());
    eventually("a quarter was heard", || {
        bench.player.now().place >= Duration::from_millis(250)
    });
    ear.wants(48_000);
    let rest = bench.until(&Heard::Finish);
    assert_eq!([samples(&first), samples(&rest)].concat(), whole);
    ear.drained(0);
    assert_eq!(bench.event(), Event::Ended);
    let now = bench.player.now();
    assert_eq!(
        (now.state, now.place),
        (State::Ended, Duration::from_secs(1))
    );
}

#[test]
fn a_place_that_was_asked_for_is_seen_at_once_and_its_first_sample_is_the_one_heard() {
    let (decoder, whole) = sweep();
    let bench = bench(decoder);
    bench.has_room(1_000);
    bench.player.play();
    let ear = bench.ears.recv_timeout(PATIENCE).unwrap();
    bench.until(&Heard::Ask);
    bench.player.seek(Duration::from_millis(500));
    assert_eq!(bench.player.now().place, Duration::from_millis(500));
    // Nothing is written between the emptying and the seek, so none of the old place comes after it.
    bench.until(&Heard::Flush(1));
    let after = samples(&bench.until(&Heard::Run(true)));
    assert_eq!(after[..], whole[48_000..48_000 + after.len()]);
    assert!(!after.is_empty());
    // An answer about the old place moves nothing.
    ear.heard(0, 900, Instant::now());
    ear.heard(1, 0, Instant::now());
    bench.until(&Heard::Ask);
    assert_eq!(bench.player.now().place, Duration::from_millis(500));
}

#[test]
fn a_hundred_seeks_at_once_are_one_and_the_last() {
    let (decoder, _) = sweep();
    let bench = bench(decoder);
    bench.has_room(1_000);
    bench.player.play();
    bench.until(&Heard::Ask);
    for to in 0..100 {
        bench.player.seek(Duration::from_millis(to * 5));
    }
    let mut flushes = 0;
    while bench.player.now().place != Duration::from_millis(495) || flushes == 0 {
        if let Heard::Flush(_) = bench.next() {
            flushes += 1;
        }
    }
    assert!(flushes <= 100);
    bench.player.pause();
    eventually("it stands", || bench.player.now().state == State::Paused);
    assert_eq!(bench.player.now().place, Duration::from_millis(495));
}

#[test]
fn the_volume_moves_without_a_step_and_no_file_is_louder_than_the_loudest() {
    struct Loud(u64);
    impl Source for Loud {
        fn shape(&self) -> Shape {
            Shape::new(1_000, 1).unwrap()
        }
        fn length(&self) -> Option<Duration> {
            None
        }
        fn seek(&mut self, _: u32, _: Duration) -> Result<(), Fault> {
            Ok(())
        }
        fn read(&mut self) -> Result<Read, Fault> {
            let at = self.0;
            self.0 += 4;
            let samples = vec![9.0, f32::NAN, f32::NEG_INFINITY, 1.0];
            Ok(Read::Piece(Piece {
                number: 0,
                at,
                samples,
            }))
        }
    }
    let bench = bench(Loud(0));
    bench.has_room(4);
    bench.player.play();
    let ear = bench.ears.recv_timeout(PATIENCE).unwrap();
    assert_eq!(samples(&bench.until(&Heard::Ask)), [1.0, 0.0, 0.0, 1.0]);
    bench.player.volume(f32::NAN);
    assert_eq!(bench.player.now().volume, 1.0);
    bench.player.volume(-3.0);
    assert_eq!(bench.player.now().volume, 0.0);
    // A hundredth of a second is ten frames here.
    ear.wants(16);
    let mut quieter = Vec::new();
    while quieter.len() < 16 {
        quieter.extend(samples(&[bench.next()]));
    }
    let loud: Vec<f32> = quieter
        .iter()
        .copied()
        .enumerate()
        .filter(|(at, _)| at % 4 == 0 || at % 4 == 3)
        .map(|(_, x)| x)
        .collect();
    assert!(
        (loud[0] - 0.9).abs() < 1e-5 && (loud[1] - 0.6).abs() < 1e-5,
        "{loud:?}"
    );
    assert!(loud[5..].iter().all(|x| x.abs() < 1e-5), "{loud:?}");
}

#[test]
fn without_a_sound_server_it_says_so_and_play_tries_again() {
    let (decoder, whole) = sweep();
    let bench = bench(decoder);
    *bench.refuses.lock().unwrap() = Some(Fault::NoServer);
    bench.player.seek(Duration::from_millis(250));
    bench.player.play();
    assert_eq!(bench.event(), Event::Failed(Fault::NoServer));
    let now = bench.player.now();
    assert_eq!(
        (now.state, now.place),
        (State::Failed(Fault::NoServer), Duration::from_millis(250))
    );
    *bench.refuses.lock().unwrap() = None;
    bench.has_room(100);
    bench.player.play();
    let heard = samples(&bench.until(&Heard::Run(true)));
    assert_eq!(heard[..], whole[24_000..24_000 + 200]);
}

#[test]
fn a_server_that_goes_away_is_told_once_and_the_next_one_hears_nothing_of_it() {
    let (decoder, _) = sweep();
    let bench = bench(decoder);
    bench.has_room(10_000);
    bench.player.play();
    let old = bench.ears.recv_timeout(PATIENCE).unwrap();
    bench.until(&Heard::Ask);
    old.gone(Fault::ServerGone);
    old.gone(Fault::Refused);
    assert_eq!(bench.event(), Event::Failed(Fault::ServerGone));
    bench.until(&Heard::Dropped);
    bench.has_room(100);
    bench.player.play();
    let new = bench.ears.recv_timeout(PATIENCE).unwrap();
    assert_eq!(samples(&bench.until(&Heard::Ask)).len(), 200);
    old.wants(10_000);
    old.drained(0);
    old.gone(Fault::ServerGone);
    new.wants(50);
    new.heard(0, 1, Instant::now());
    let more = samples(&bench.until(&Heard::Ask));
    assert_eq!(
        more.len(),
        100,
        "what the old one asks for isn't given to the new one"
    );
    assert_eq!(bench.player.now().state, State::Playing);
    assert!(bench.events.try_recv().is_err());
}

/// A source that is told what to answer, and says when it was dropped.
struct Told {
    asks: Arc<AtomicU32>,
    is_gone: Arc<AtomicBool>,
    answer: Box<dyn FnMut(u32) -> Result<Read, Fault> + Send>,
    number: u32,
}

impl Told {
    fn new(answer: impl FnMut(u32) -> Result<Read, Fault> + Send + 'static) -> Self {
        Self {
            asks: Arc::default(),
            is_gone: Arc::default(),
            answer: Box::new(answer),
            number: 0,
        }
    }
}

impl Source for Told {
    fn shape(&self) -> Shape {
        Shape::new(1_000, 1).unwrap()
    }
    fn length(&self) -> Option<Duration> {
        Some(Duration::from_secs(10))
    }
    fn seek(&mut self, number: u32, _: Duration) -> Result<(), Fault> {
        self.number = number;
        Ok(())
    }
    fn read(&mut self) -> Result<Read, Fault> {
        self.asks.fetch_add(1, Ordering::Relaxed);
        (self.answer)(self.number)
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        self.is_gone.store(true, Ordering::Release);
    }
}

#[test]
fn what_a_late_source_still_sends_of_an_earlier_place_is_not_heard() {
    // As a helper in another process would: after the seek two pieces of the old place come, and its end.
    let mut late = 0;
    let source = Told::new(move |number| {
        if number == 0 {
            return Ok(Read::Piece(Piece {
                number: 0,
                at: 0,
                samples: vec![0.25; 10],
            }));
        }
        late += 1;
        Ok(match late {
            1 | 2 => Read::Piece(Piece {
                number: number - 1,
                at: 10,
                samples: vec![0.25; 10],
            }),
            3 => Read::End {
                number: number - 1,
                at: Some(20),
            },
            4 => Read::Later,
            _ => Read::Piece(Piece {
                number,
                at: 5_000,
                samples: vec![0.75; 10],
            }),
        })
    });
    let bench = bench(source);
    bench.has_room(50);
    bench.player.play();
    assert!(
        samples(&bench.until(&Heard::Ask))
            .iter()
            .all(|&x| x == 0.25)
    );
    bench.player.seek(Duration::from_secs(5));
    bench.until(&Heard::Flush(1));
    let after = samples(&bench.until(&Heard::Run(true)));
    assert!(
        !after.is_empty() && after.iter().all(|&x| x == 0.75),
        "{after:?}"
    );
    assert_eq!(bench.player.now().length, Some(Duration::from_secs(10)));
}

#[test]
fn a_dropped_player_leaves_nothing_whatever_it_was_doing() {
    // Paused and never opened, waiting for a source, playing, paused after playing, and failed.
    for doing in 0..5 {
        let source = Told::new(move |number| {
            Ok(match doing {
                1 => Read::Later,
                _ => Read::Piece(Piece {
                    number,
                    at: 0,
                    samples: vec![0.0; 10],
                }),
            })
        });
        let is_gone = Arc::clone(&source.is_gone);
        let bench = bench(source);
        let mut ear = None;
        if doing > 0 {
            bench.has_room(100);
            bench.player.play();
            let opened = bench.ears.recv_timeout(PATIENCE).unwrap();
            if doing > 1 {
                bench.until(&Heard::Ask);
            }
            ear = Some(opened);
        }
        if doing == 3 {
            bench.player.pause();
            bench.until(&Heard::Run(false));
        }
        if doing == 4 {
            ear.as_ref().unwrap().gone(Fault::ServerGone);
            bench.event();
        }
        drop(bench.player);
        eventually("the source is gone", || is_gone.load(Ordering::Acquire));
        if doing > 0 {
            let all: Vec<Heard> = bench.told.iter().collect();
            assert_eq!(
                all.iter().filter(|heard| **heard == Heard::Dropped).count(),
                1,
                "{doing}"
            );
        }
        // What is left of the server's side may still speak.
        if let Some(ear) = ear {
            ear.wants(10);
            ear.gone(Fault::ServerGone);
        }
    }
}

#[test]
fn a_paused_player_asks_for_nothing() {
    let source = Told::new(|number| {
        Ok(Read::Piece(Piece {
            number,
            at: 0,
            samples: vec![0.0; 10],
        }))
    });
    let asks = Arc::clone(&source.asks);
    let bench = bench(source);
    bench.has_room(100);
    bench.player.play();
    let ear = bench.ears.recv_timeout(PATIENCE).unwrap();
    bench.until(&Heard::Ask);
    bench.player.pause();
    bench.until(&Heard::Ask);
    let before = asks.load(Ordering::Relaxed);
    // The server's wishes are kept for later, and wake nothing but a look.
    ear.wants(1_000);
    // It shows what it heard before it does anything about it, so by each look it has done what followed the last.
    for place in 5..10 {
        ear.heard(0, place, Instant::now());
        eventually("it heard", || {
            bench.player.now().place >= Duration::from_millis(place)
        });
    }
    // One piece is read ahead, and may have been on its way.
    let more = asks.load(Ordering::Relaxed) - before;
    assert!(more <= 1, "{more} more were asked for");
    assert!(bench.told.try_recv().is_err());
}

#[test]
fn a_file_that_makes_the_decoder_panic_is_a_failed_sound_and_the_player_still_answers() {
    a_panic_is_a_failed_sound();
}

mod stress {
    /// In release, which is what a person has, since all of it rests on how a panic is built there.
    #[test]
    fn a_file_that_makes_the_decoder_panic_is_a_failed_sound_in_release_too() {
        super::a_panic_is_a_failed_sound();
    }
}

fn a_panic_is_a_failed_sound() {
    static WORDS: AtomicUsize = AtomicUsize::new(0);
    std::panic::set_hook(Box::new(|_| {
        WORDS.fetch_add(1, Ordering::Relaxed);
    }));
    let bench = bench(Decoder::at(&crate::hostile::that_panics()).unwrap());
    bench.has_room(1 << 20);
    bench.player.play();
    assert_eq!(bench.event(), Event::Failed(Fault::Damaged));
    assert_eq!(WORDS.load(Ordering::Relaxed), 1);
    // A person is told in the screen's words, and here in ours: nothing of the panic's comes along.
    assert_eq!(Fault::Damaged.to_string(), "the file is damaged");
    still_answers(&bench.player, Fault::Damaged);
}

#[test]
fn a_source_or_a_listener_that_panics_ends_the_sound_alone() {
    std::panic::set_hook(Box::new(|_| {}));
    let bench = bench(Told::new(|_| panic!("a source of somebody else's")));
    bench.player.play();
    bench.ears.recv_timeout(PATIENCE).unwrap().wants(10);
    assert_eq!(bench.event(), Event::Failed(Fault::Broken));
    bench.until(&Heard::Dropped);
    still_answers(&bench.player, Fault::Broken);

    let (told, _heard) = mpsc::channel();
    let (ears, _ears) = mpsc::channel();
    let refuses = Arc::new(Mutex::new(Some(Fault::NoServer)));
    let source = Told::new(|_| Ok(Read::Later));
    let player = Player::new(
        source,
        Fake {
            told,
            ears,
            refuses,
            room: Arc::default(),
        },
        |_| panic!("a screen that is gone"),
    );
    let player = player.unwrap();
    player.play();
    let state = State::Failed(Fault::Broken);
    eventually("it failed", || player.now().state == state);
}

/// No lock is left that can't be taken, and nothing that is asked brings a failed sound back.
fn still_answers(player: &Player, fault: Fault) {
    let place = player.now().place;
    player.volume(0.5);
    player.seek(Duration::from_secs(1));
    player.play();
    player.pause();
    player.play();
    let now = player.now();
    assert_eq!(
        (now.state, now.place, now.volume),
        (State::Failed(fault), place, 0.5)
    );
}

/// A source that has nothing until it is let go.
struct Dry(Receiver<()>);

impl Source for Dry {
    fn shape(&self) -> Shape {
        Shape::new(1_000, 1).unwrap()
    }
    fn length(&self) -> Option<Duration> {
        None
    }
    fn seek(&mut self, _: u32, _: Duration) -> Result<(), Fault> {
        Ok(())
    }
    fn read(&mut self) -> Result<Read, Fault> {
        Ok(match self.0.try_recv() {
            Ok(()) => Read::Piece(Piece {
                number: 0,
                at: 0,
                samples: vec![0.0; 100],
            }),
            Err(_) => Read::Later,
        })
    }
}

/// A speaker that answers once it is let go.
struct Slow(mpsc::Receiver<()>);

impl Speaker for Slow {
    fn open(&mut self, _: Shape, _: Ear) -> Result<Box<dyn Output>, Fault> {
        let _ = self.0.recv();
        Err(Fault::NoServer)
    }
}

/// Its thread is with the sound server meanwhile, and can say nothing.
#[test]
fn a_sound_that_waits_for_the_sound_server_says_so_until_it_answers() {
    let (lets_go, slow) = mpsc::channel();
    let (_gives, given) = mpsc::channel();
    let player = Player::new(Dry(given), Slow(slow), |_| {}).unwrap();
    let begin = Instant::now();
    player.play();
    assert!(!player.now().is_waiting);
    eventually("it waits", || player.now().is_waiting);
    assert!(begin.elapsed() >= Duration::from_secs(1));
    assert_eq!(player.now().state, State::Playing);
    lets_go.send(()).unwrap();
    eventually("it answered", || {
        player.now().state == State::Failed(Fault::NoServer)
    });
    assert!(!player.now().is_waiting);
}

#[test]
fn a_sound_that_waits_for_its_file_says_so_until_there_is_more() {
    let (gives, given) = mpsc::channel();
    let bench = bench(Dry(given));
    bench.has_room(50);
    let begin = Instant::now();
    bench.player.play();
    assert!(!bench.player.now().is_waiting);
    eventually("it waits", || bench.player.now().is_waiting);
    assert!(begin.elapsed() >= Duration::from_secs(1));
    assert_eq!(bench.player.now().state, State::Playing);
    bench.player.pause();
    assert!(
        !bench.player.now().is_waiting,
        "it stands since it was asked to"
    );
    bench.player.play();
    gives.send(()).unwrap();
    bench.until(&Heard::Run(true));
    // It is shown a moment after it is done, and holds.
    std::thread::sleep(Duration::from_millis(100));
    assert!(!bench.player.now().is_waiting, "there is more");
}

#[test]
fn a_sound_that_is_shorter_than_the_output_holds_is_heard_whole() {
    let (bytes, whole) = wav(48_000, 2_400);
    let bench = bench(Decoder::at(&written("short.wav", &bytes)).unwrap());
    bench.has_room(9_600);
    bench.player.play();
    let told = bench.until(&Heard::Run(true));
    assert_eq!(samples(&told), whole);
    assert!(
        told.contains(&Heard::Finish),
        "it is told that no more comes"
    );
    bench.ears.recv_timeout(PATIENCE).unwrap().drained(0);
    assert_eq!(bench.event(), Event::Ended);
    assert_eq!(bench.player.now().place, Duration::from_millis(50));
}

/// A source that works until it is let go, at a seek or at its samples.
struct Endless {
    seeks: bool,
    goes_on: Receiver<()>,
}

impl Source for Endless {
    fn shape(&self) -> Shape {
        Shape::new(1_000, 1).unwrap()
    }
    fn length(&self) -> Option<Duration> {
        None
    }
    fn seek(&mut self, _: u32, _: Duration) -> Result<(), Fault> {
        if self.seeks {
            let _ = self.goes_on.recv();
        }
        Ok(())
    }
    fn read(&mut self) -> Result<Read, Fault> {
        let _ = self.goes_on.recv();
        Ok(Read::Later)
    }
}

#[test]
fn a_source_that_never_returns_is_told_of_and_a_few_of_them_are_the_most() {
    const SLOWEST: Duration = Duration::from_millis(300);
    let start = |seeks| {
        let (lets_go, goes_on) = mpsc::channel();
        let (tell, events) = mpsc::channel();
        let (told, heard) = mpsc::channel();
        let (ears, _) = mpsc::channel();
        let speaker = Fake {
            told,
            ears,
            refuses: Arc::default(),
            room: Arc::default(),
        };
        speaker.room.store(1_000, Ordering::Relaxed);
        let source = Endless { seeks, goes_on };
        let player = Player::within(SLOWEST, source, speaker, move |event| {
            let _ = tell.send(event);
        });
        (player, lets_go, events, heard)
    };
    let mut held = Vec::new();
    for turn in 0..native_sound::MOST_STUCK {
        let (player, lets_go, events, heard) = start(turn == 1);
        let player = player.unwrap();
        if turn == 1 {
            player.seek(Duration::from_secs(1));
        }
        let begin = Instant::now();
        player.play();
        // It is at work, and what a person asks for is still done.
        player.pause();
        assert!(!player.now().is_waiting, "not yet");
        eventually("it paused", || player.now().state == State::Paused);
        player.play();
        assert_eq!(
            events.recv_timeout(PATIENCE),
            Ok(Event::Failed(Fault::TooSlow))
        );
        assert!(begin.elapsed() >= SLOWEST);
        assert_eq!(player.now().state, State::Failed(Fault::TooSlow));
        still_answers(&player, Fault::TooSlow);
        // Nothing is left of the sound server.
        while heard.recv_timeout(PATIENCE).unwrap() != Heard::Dropped {}
        held.push((lets_go, player));
    }
    // Each is at it still. They count though somebody holds on to their players, and once though those go.
    let refused = || matches!(start(false).0, Err(Fault::Stuck));
    assert!(refused());
    drop(held.pop());
    eventually("one ended", || !refused());
    let (player, lets_go, events, _heard) = start(false);
    let player = player.unwrap();
    player.play();
    assert_eq!(
        events.recv_timeout(PATIENCE),
        Ok(Event::Failed(Fault::TooSlow))
    );
    held.push((lets_go, player));
    let mut held: Vec<_> = held.into_iter().map(|(lets_go, _)| lets_go).collect();
    assert!(refused());
    // One that comes to its end after all makes room.
    drop(held.pop());
    eventually("there is room", || !refused());
}

#[test]
fn a_player_and_its_parts_may_go_to_other_threads() {
    fn may<T: Send + Sync>() {}
    may::<Player>();
    may::<Ear>();
    assert!(Decoder::at(&file("sweep.flac")).is_ok());
}
