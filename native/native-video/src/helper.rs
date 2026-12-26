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

impl Helper {
    /// Whether video plays here and which kinds, without a file: the helper is confined and looks for its decoders as it does
    /// for a video, and ends.
    ///
    /// **It blocks, for up to 20 seconds, so a worker calls it** and never the thread that draws: mostly for some 80
    /// milliseconds, and for [`SLOWEST`] at the most for each of the helper's two words. On macOS and Windows it answers at
    /// once.
    pub fn asks(&self) -> crate::Answer {
        #[cfg(target_os = "linux")]
        return crate::link::kinds(self).into();
        #[cfg(not(target_os = "linux"))]
        return Err(crate::Trouble::NotHere).into();
    }
}
