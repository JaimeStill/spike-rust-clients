//! The files, each made by FFmpeg. In `steps.*` and `silent.mp4` the picture's brightness says its number: 16, and 4 more
//! for each.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::File;
use std::io::{Seek as _, Write as _};
use std::path::{Path, PathBuf};

use native_sound::Speaker;
use native_video::{Frame, Helper, Trouble};

use crate::support::{Bench, said};

pub fn helper() -> Helper {
    Helper::at(env!("CARGO_BIN_EXE_native-video-helper"))
}

fn path(name: &str) -> PathBuf {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    own.join("tests/files").join(name)
}

pub fn read(name: &str) -> Vec<u8> {
    std::fs::read(path(name)).unwrap()
}

pub fn open(name: &str, speaker: impl Speaker + 'static) -> Result<Bench, Trouble> {
    Bench::of(&helper(), File::open(path(name)).unwrap(), speaker)
}

/// A file with these bytes, which has no name any more.
pub fn of(bytes: &[u8], speaker: impl Speaker + 'static) -> Result<Bench, Trouble> {
    let mut file = said("");
    file.write_all(bytes).unwrap();
    file.rewind().unwrap();
    Bench::of(&helper(), file, speaker)
}

/// The picture's number, by the brightness in its middle.
pub fn step(frame: &Frame) -> u64 {
    let [light, ..] = frame.planes();
    let (wide, high) = (frame.size.0 as usize, frame.size.1 as usize);
    let middle = f64::from(light[wide * (high / 2) + wide / 2]);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "at the most 60"
    )]
    let step = ((middle - 16.0) / 4.0).round().max(0.0) as u64;
    step
}
