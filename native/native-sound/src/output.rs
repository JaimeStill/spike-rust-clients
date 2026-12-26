//! [`Speaker`] and [`Output`]: where samples go, and what comes back by an [`Ear`](crate::Ear).

use crate::{Ear, Fault, Shape};

/// What can open a way for sound to be heard: [`System`](crate::System), or a test's.
pub trait Speaker: Send {
    /// Opens it, paused and empty, for sound of this shape. It returns within seconds, whatever the server does.
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault>;
}

/// A way for sound to be heard, open until it is dropped. It is called from one thread, which none of these may hold for
/// longer than seconds.
pub trait Output {
    /// Takes these samples, whole frames, and never more than it told [`Ear::wants`] of.
    fn write(&mut self, samples: &[f32]) -> Result<(), Fault>;

    /// Goes on, or stops where it is and keeps what it holds.
    fn run(&mut self, runs: bool) -> Result<(), Fault>;

    /// Drops what it holds, and counts what is heard from zero again, under this number.
    fn flush(&mut self, run: u32) -> Result<(), Fault>;

    /// No more comes: [`Ear::drained`] is to be told once all of it was heard.
    fn finish(&mut self) -> Result<(), Fault>;

    /// Asks how much was heard, which [`Ear::heard`] answers. It doesn't wait for the answer.
    fn ask(&mut self) -> Result<(), Fault>;
}
