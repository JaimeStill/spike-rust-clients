//! A speaker that plays to nobody: it takes no device and asks no sound server, and says that it was heard as time goes by.
//! With it all of a player runs, and nothing is ever loud.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use native_sound::{Ear, Fault, Output, Shape, Speaker};

/// How much it takes ahead of what was heard.
const AHEAD: Duration = Duration::from_millis(500);

/// Speakers of one kind, and how many of them run.
#[derive(Debug, Clone, Default)]
pub struct Quiet {
    running: Arc<AtomicUsize>,
    speed: Option<u32>,
}

impl Quiet {
    /// So many times as fast as a person would hear it, for a test that waits for an end.
    pub fn fast(times: u32) -> Self {
        Self {
            speed: Some(times),
            ..Self::default()
        }
    }

    /// How many sounds play by it now.
    pub fn running(&self) -> usize {
        self.running.load(Ordering::SeqCst)
    }
}

impl Speaker for Quiet {
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
        let speed = self.speed.unwrap_or(1);
        let room = shape.frames(AHEAD * speed);
        ear.wants(room);
        Ok(Box::new(Played {
            running: Arc::clone(&self.running),
            shape,
            speed,
            ear,
            run: 0,
            since: None,
            before: 0,
            taken: 0,
            told: 0,
            is_whole: false,
        }))
    }
}

struct Played {
    running: Arc<AtomicUsize>,
    shape: Shape,
    speed: u32,
    ear: Ear,
    run: u32,
    /// Since when it runs, and how much was heard before that.
    since: Option<Instant>,
    before: u64,
    /// How many frames it was given, and how many of them it told as heard.
    taken: u64,
    told: u64,
    is_whole: bool,
}

impl Played {
    fn heard(&self, now: Instant) -> u64 {
        let since = self.since.map_or(Duration::ZERO, |since| now - since);
        let heard = self.shape.frames(since * self.speed);
        (self.before + heard).min(self.taken)
    }

    fn stop(&mut self) {
        self.before = self.heard(Instant::now());
        if self.since.take().is_some() {
            self.running.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

impl Output for Played {
    fn write(&mut self, samples: &[f32]) -> Result<(), Fault> {
        self.taken += (samples.len() / self.shape.channels()) as u64;
        Ok(())
    }

    fn run(&mut self, runs: bool) -> Result<(), Fault> {
        self.stop();
        if runs {
            self.since = Some(Instant::now());
            self.running.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }

    fn flush(&mut self, run: u32) -> Result<(), Fault> {
        let was_running = self.since.is_some();
        self.run(false)?;
        // What it held and didn't play makes room again.
        self.ear.wants(self.taken - self.told);
        (self.run, self.before, self.taken, self.told) = (run, 0, 0, 0);
        self.is_whole = false;
        self.run(was_running)
    }

    fn finish(&mut self) -> Result<(), Fault> {
        self.is_whole = true;
        Ok(())
    }

    fn ask(&mut self) -> Result<(), Fault> {
        let now = Instant::now();
        let heard = self.heard(now);
        self.ear.wants(heard - self.told);
        self.told = heard;
        self.ear.heard(self.run, heard, now);
        if self.is_whole && heard == self.taken {
            self.ear.drained(self.run);
        }
        Ok(())
    }
}

impl Drop for Played {
    fn drop(&mut self) {
        self.stop();
    }
}
