//! An answer that arrives a few characters at a time.

use super::markdown::{self, Block};

const STEP_CHARACTERS: usize = 12;
const STEP_SECONDS: f64 = 0.016;

/// The answer, how much of it has arrived, and that part parsed.
#[derive(Debug, Default)]
pub struct Stream {
    text: String,
    arrived: usize,
    started: Option<f64>,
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
            self.advance(steps * STEP_CHARACTERS);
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
        if arrived != self.arrived {
            self.arrived = arrived;
            self.blocks = markdown::parse(&self.text[..arrived]);
        }
    }
}
