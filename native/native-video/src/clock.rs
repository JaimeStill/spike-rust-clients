//! [`Clock`]: the place in a video that has no sound to follow, by the system's clock. It reads none itself.

use std::time::{Duration, Instant};

use native_sound::transport::WAITING;

/// Where it is, and since when it runs.
#[derive(Debug, Clone)]
pub struct Clock {
    place: Duration,
    /// Since when it runs. `None` while it stands.
    since: Option<Instant>,
    is_playing: bool,
    /// Whether the picture of its place is there. It stands until it is.
    is_ready: bool,
    /// Since when it stands for want of it.
    lacks: Instant,
    /// Where the video ends, once that is known.
    end: Option<Duration>,
}

impl Clock {
    /// One that stands at this place until its picture is there.
    pub fn new(place: Duration, is_playing: bool, now: Instant) -> Self {
        Self {
            place,
            since: None,
            is_playing,
            is_ready: false,
            lacks: now,
            end: None,
        }
    }

    /// The place now. It never passes the end.
    pub fn place(&self, now: Instant) -> Duration {
        let ran = self.since.map(|it| now.saturating_duration_since(it));
        let place = self.place.saturating_add(ran.unwrap_or_default());
        place.min(self.end.unwrap_or(Duration::MAX))
    }

    /// Whether a person wants it to run.
    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    /// Whether it plays no more, being at the end.
    pub fn is_ended(&self, now: Instant) -> bool {
        self.end.is_some_and(|end| self.place(now) >= end)
    }

    /// Goes on from its place, or stands there.
    pub fn play(&mut self, is_playing: bool, now: Instant) {
        self.is_playing = is_playing;
        self.mark(now);
    }

    /// Stands at that place until its picture is there.
    pub fn seek(&mut self, to: Duration, now: Instant) {
        self.place = to;
        self.since = None;
        self.is_ready = false;
        self.lacks = now;
        self.end = None;
    }

    /// The picture of its place is there.
    pub fn ready(&mut self, now: Instant) {
        if !self.is_ready {
            self.is_ready = true;
            self.mark(now);
        }
    }

    /// The picture of its place isn't there, though more are to come: it stands here until it is.
    pub fn hold(&mut self, now: Instant) {
        if self.is_ready {
            self.is_ready = false;
            self.lacks = now;
            self.mark(now);
        }
    }

    /// Whether it plays in name alone, for as long as a sound that is said to wait.
    pub fn is_waiting(&self, now: Instant) -> bool {
        let lacks = now.saturating_duration_since(self.lacks);
        self.is_playing && !self.is_ready && lacks >= WAITING
    }

    /// Nothing comes after this place.
    pub fn end(&mut self, at: Duration) {
        self.end = Some(at);
    }

    fn mark(&mut self, now: Instant) {
        self.place = self.place(now);
        self.since = (self.is_playing && self.is_ready).then_some(now);
    }
}
