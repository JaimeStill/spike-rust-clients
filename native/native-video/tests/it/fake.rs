//! A video by the helper that decodes nothing.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_sound::Speaker;
use native_video::{Helper, Kinds, Now, Trouble};
use std::path::Path;

use crate::support::{Bench, ms, said};

/// Opens what the fake helper makes of these words.
pub fn open(words: &str, speaker: impl Speaker + 'static) -> Result<Bench, Trouble> {
    let helper = Helper::at(env!("CARGO_BIN_EXE_native-video-fake")).within(ms(1_500));
    Bench::of(&helper, said(words), speaker)
}

/// What the fake helper says of the kinds, by the name that it is started by.
pub fn kinds(does: &str) -> Result<Kinds, Trouble> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let path = folder.join(format!("{}-{does}", std::process::id()));
    _ = std::fs::remove_file(&path);
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_native-video-fake"), &path).unwrap();
    let asked = Helper::at(&path).within(ms(1_500)).asks();
    std::fs::remove_file(path).unwrap();
    asked
}

/// The number of the picture that is shown.
pub fn number(now: &Now) -> u64 {
    now.frame.as_ref().unwrap().pixels[0].into()
}
