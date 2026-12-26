//! What the tests share, `native-video-helper`'s among them: a video that is looked at as a screen looks, and a way out for
//! its sound that nobody hears, at the speed of a clock.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]
#![allow(dead_code, reason = "each of the two suites uses a part of it")]

use std::fs::File;
use std::io::{Seek as _, Write as _};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use native_sound::{Ear, Fault, Output, Shape, Speaker};
use native_video::{Helper, Now, State, Trouble, Video};

/// Far longer than anything here takes.
pub const PATIENCE: Duration = Duration::from_secs(20);

/// What a way out holds, and what became of it.
#[derive(Default)]
struct Pipe {
    ear: Option<Ear>,
    held: Vec<f32>,
    heard: Vec<f32>,
    /// Frames since it was emptied under this number.
    count: u64,
    run: u32,
    runs: bool,
    is_finished: bool,
    is_away: bool,
}

/// A way out that takes 200 ms ahead. Its sound is written down as it would be heard.
#[derive(Clone, Default)]
pub struct Room(Arc<Mutex<Pipe>>);

const AHEAD: u64 = 9_600;

impl Room {
    /// What was heard so far.
    pub fn heard(&self) -> Vec<f32> {
        self.0.lock().unwrap().heard.clone()
    }

    /// The server goes away.
    pub fn leaves(&self) {
        self.0
            .lock()
            .unwrap()
            .ear
            .take()
            .unwrap()
            .gone(Fault::ServerGone);
    }

    /// The server may be asked for, or not.
    pub fn is_away(&self, is_away: bool) {
        self.0.lock().unwrap().is_away = is_away;
    }

    fn beat(&self, frames: u64) {
        let mut pipe = self.0.lock().unwrap();
        let Some(ear) = pipe.ear.clone().filter(|_| pipe.runs) else {
            return;
        };
        let count = pipe.held.len().min(usize::try_from(frames).unwrap() * 2);
        let heard: Vec<f32> = pipe.held.drain(..count).collect();
        pipe.heard.extend(heard);
        let count = u64::try_from(count / 2).unwrap();
        pipe.count += count;
        ear.wants(count);
        if pipe.is_finished && pipe.held.is_empty() {
            ear.drained(pipe.run);
        }
    }
}

impl Speaker for Room {
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
        assert_eq!((shape.rate(), shape.channels()), (48_000, 2));
        let mut pipe = self.0.lock().unwrap();
        if pipe.is_away {
            return Err(Fault::NoServer);
        }
        // Each opening is of its own.
        *pipe = Pipe {
            heard: std::mem::take(&mut pipe.heard),
            ..Pipe::default()
        };
        ear.wants(AHEAD);
        pipe.ear = Some(ear);
        drop(pipe);
        let room = self.clone();
        thread::spawn(move || {
            let mut last = Instant::now();
            while Arc::strong_count(&room.0) > 1 {
                thread::sleep(Duration::from_millis(2));
                let ran = last.elapsed();
                last += ran;
                room.beat(u64::try_from(ran.as_micros()).unwrap() * 48 / 1_000);
            }
        });
        Ok(Box::new(self.clone()))
    }
}

impl Output for Room {
    fn write(&mut self, samples: &[f32]) -> Result<(), Fault> {
        self.0.lock().unwrap().held.extend(samples);
        Ok(())
    }

    fn run(&mut self, runs: bool) -> Result<(), Fault> {
        self.0.lock().unwrap().runs = runs;
        Ok(())
    }

    fn flush(&mut self, run: u32) -> Result<(), Fault> {
        let mut pipe = self.0.lock().unwrap();
        let dropped = u64::try_from(pipe.held.len() / 2).unwrap();
        pipe.held.clear();
        (pipe.count, pipe.run, pipe.is_finished) = (0, run, false);
        if let Some(ear) = &pipe.ear {
            ear.wants(dropped);
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), Fault> {
        self.0.lock().unwrap().is_finished = true;
        Ok(())
    }

    fn ask(&mut self) -> Result<(), Fault> {
        let pipe = self.0.lock().unwrap();
        if let Some(ear) = &pipe.ear {
            ear.heard(pipe.run, pipe.count, Instant::now());
        }
        Ok(())
    }
}

/// Nothing plays any sound.
pub struct Nowhere;

impl Speaker for Nowhere {
    fn open(&mut self, _: Shape, _: Ear) -> Result<Box<dyn Output>, Fault> {
        Err(Fault::NoServer)
    }
}

/// An open file with these words, which nobody else finds.
pub fn said(words: &str) -> File {
    let name = format!("{}-{:?}", std::process::id(), thread::current().id());
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let mut options = File::options();
    let options = options.read(true).write(true).create(true).truncate(true);
    let mut file = options.open(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    file.write_all(words.as_bytes()).unwrap();
    file.rewind().unwrap();
    file
}

/// A video, and each time that it called.
pub struct Bench {
    pub video: Video,
    pub calls: Receiver<()>,
}

impl Bench {
    /// Opens this by that helper.
    pub fn of(
        helper: &Helper,
        file: File,
        speaker: impl Speaker + 'static,
    ) -> Result<Self, Trouble> {
        let (call, calls) = channel();
        let video = Video::open(helper, file, speaker, move || {
            let _ = call.send(());
        })?;
        Ok(Self { video, calls })
    }

    /// Does as a screen does: looks when a picture is due and when it is called, until this holds. Gives each look.
    pub fn until(&mut self, what: &str, holds: impl Fn(&Now) -> bool) -> Vec<Now> {
        let begin = Instant::now();
        let mut looks = Vec::new();
        loop {
            let now = self.video.now();
            let next = now.next;
            let is_over = holds(&now);
            looks.push(now);
            if is_over {
                return looks;
            }
            assert!(
                begin.elapsed() < PATIENCE,
                "never: {what}; {:?}",
                looks.last()
            );
            // Not a moment sooner than it is told to: what is missed so is missed by a screen.
            let _ = self.calls.recv_timeout(next.unwrap_or(PATIENCE));
        }
    }

    /// The first picture of the last seek.
    pub fn begins(&mut self) -> Now {
        self.until("a picture", |now| now.frame.is_some())
            .pop()
            .unwrap()
    }

    pub fn ends(&mut self) -> Vec<Now> {
        self.until("the end", |now| now.state == State::Ended)
    }
}

pub fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}
