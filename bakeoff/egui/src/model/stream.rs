//! An answer that arrives a few characters at a time.

use super::markdown::{self, Block};

const STEP_CHARACTERS: usize = 12;
const STEP_SECONDS: f64 = 0.016;

/// The answer, how much of it has arrived, and that part parsed.
#[derive(Debug, Default)]
pub struct Stream {
    text: String,
    arrived: usize,
    count: usize,
    started: Option<f64>,
    hold: Option<usize>,
    blocks: Vec<Block>,
}

impl Stream {
    /// An answer that has arrived as far as the given number of characters, and stopped.
    pub fn stopped(text: &str, characters: usize) -> Self {
        let mut stream = Self {
            text: text.to_owned(),
            ..Self::default()
        };
        stream.advance(characters);
        stream
    }

    /// An answer that begins to arrive at the given time.
    pub fn live(text: String, now: f64) -> Self {
        Self {
            text,
            started: Some(now),
            ..Self::default()
        }
    }

    /// Stops the arrival at the given number of characters, until [`Self::resume`].
    pub fn hold(&mut self, characters: usize) {
        self.hold = Some(characters);
    }

    /// Whether the arrival has stopped at its hold.
    pub fn is_held(&self) -> bool {
        self.is_live() && self.hold.is_some_and(|hold| self.count >= hold)
    }

    /// Lets a held arrival go on from the given time.
    pub fn resume(&mut self, now: f64) {
        if self.is_held() {
            self.hold = None;
            let steps = self.count / STEP_CHARACTERS;
            self.started = Some(now - steps as f64 * STEP_SECONDS);
        }
    }

    /// Whether more is on its way.
    pub fn is_live(&self) -> bool {
        self.started.is_some()
    }

    /// What has arrived, parsed.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Takes in what has arrived by now.
    pub fn poll(&mut self, now: f64) {
        if let Some(started) = self.started {
            let steps = ((now - started) / STEP_SECONDS).max(0.0) as usize;
            let characters = steps * STEP_CHARACTERS;
            self.advance(self.hold.map_or(characters, |hold| hold.min(characters)));
            if self.arrived == self.text.len() {
                self.started = None;
            }
        }
    }

    fn advance(&mut self, characters: usize) {
        let arrived = self
            .text
            .char_indices()
            .nth(characters)
            .map_or(self.text.len(), |(index, _)| index);
        self.count = characters;
        if arrived != self.arrived {
            self.arrived = arrived;
            self.blocks = markdown::parse(&self.text[..arrived]);
        }
    }
}
