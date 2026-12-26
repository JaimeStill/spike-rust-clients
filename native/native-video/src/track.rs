//! [`Track`]: the helper's sound as a player takes it.

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use native_sound::{Fault, Read, Shape, Source};

use crate::video::Shared;

/// How long the next piece is waited for. A seek waits for this to be over.
const MOMENT: Duration = Duration::from_millis(50);

pub struct Track {
    pub shared: Arc<Shared>,
    pub shape: Shape,
    pub length: Option<Duration>,
    /// What the player calls its last seek. Each has another number for the helper, which is also sent elsewhere while the
    /// player rests.
    pub asked: u32,
}

impl Source for Track {
    fn shape(&self) -> Shape {
        self.shape
    }

    fn length(&self) -> Option<Duration> {
        self.length
    }

    fn seek(&mut self, number: u32, to: Duration) -> Result<(), Fault> {
        let mut inner = self.shared.lock();
        if !inner.is_left {
            self.asked = number;
            let number = inner.held.number().wrapping_add(1);
            let asked = inner.held.seek(number, to);
            self.shared.ask(&mut inner, asked);
        }
        Ok(())
    }

    fn read(&mut self) -> Result<Read, Fault> {
        let mut inner = self.shared.lock();
        let mut read = Read::Later;
        for is_last in [false, true] {
            if inner.is_left {
                return Ok(Read::Later);
            }
            if inner.trouble.is_some() {
                return Err(Fault::Broken);
            }
            read = inner.held.read();
            if read != Read::Later || is_last {
                break;
            }
            let waited = self.shared.bell.wait_timeout(inner, MOMENT);
            inner = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        self.shared.pay(&mut inner);
        match &mut read {
            Read::Piece(piece) => piece.number = self.asked,
            Read::End { number, .. } => *number = self.asked,
            Read::Later => {}
        }
        Ok(read)
    }
}
