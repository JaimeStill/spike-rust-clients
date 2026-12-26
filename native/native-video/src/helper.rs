//! [`Helper`]: the program that decodes, and where it is.

use std::path::PathBuf;
use std::time::Duration;

use crate::SLOWEST;

/// The program that is started for each video.
#[derive(Debug, Clone)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "nothing is started there")
)]
pub struct Helper {
    pub(crate) path: PathBuf,
    pub(crate) slowest: Duration,
}

impl Helper {
    /// The one that stands beside the program that runs now. Whether it does is known when it is started.
    pub fn beside() -> Self {
        let own = std::env::current_exe().unwrap_or_default();
        let name = format!("native-video-helper{}", std::env::consts::EXE_SUFFIX);
        Self::at(own.with_file_name(name))
    }

    /// The one in the file at `path`.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            slowest: SLOWEST,
        }
    }

    /// It, with less time without a word than [`SLOWEST`].
    pub fn within(self, slowest: Duration) -> Self {
        Self {
            slowest: slowest.min(SLOWEST),
            ..self
        }
    }
}

#[cfg(target_os = "linux")]
impl Helper {
    /// Which kinds this system decodes, or why it plays none, without a file: the helper is confined and looks for its
    /// decoders as it does for a video, and ends. This blocks its thread: for some 80 milliseconds, and for
    /// [`SLOWEST`] at the most for each of the helper's two words. Where no helper is there it answers at once.
    pub fn asks(&self) -> Result<crate::Kinds, crate::Trouble> {
        crate::link::kinds(self)
    }
}

#[cfg(not(target_os = "linux"))]
impl Helper {
    /// Answers [`Trouble::NotHere`](crate::Trouble::NotHere).
    pub fn asks(&self) -> Result<crate::Kinds, crate::Trouble> {
        Err(crate::Trouble::NotHere)
    }
}
