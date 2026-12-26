//! Why a video doesn't play, or a part of it: [`Trouble`], [`Missing`]. The words for a person are the screen's.

use std::fmt;

/// Why a video doesn't play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// Nothing here plays it: on macOS and Windows, or since no helper of this version stands beside the program.
    NotHere,
    /// The system has no GStreamer, or one too old.
    NoLibrary {
        /// The package that has it, where this system's are known. What else a file takes says
        /// [`packages::here`](crate::packages::here).
        package: Option<&'static str>,
    },
    /// The system has GStreamer, and its plugins are in no folder that the helper knows.
    NotFound,
    /// Neither its picture nor its sound has a decoder.
    NoDecoder(Missing),
    /// It is a kind of file that nothing here opens, such as AVI, whatever a person installs.
    NotPlayed,
    /// This system's kernel can't confine the helper, so it isn't let near the file.
    Unconfined,
    /// The file couldn't be read.
    Unreadable,
    /// It is longer than [`LONGEST`](native_sound::LONGEST).
    TooLong,
    /// Its picture is larger than [`LARGEST`](crate::LARGEST), or a side of it than [`WIDEST`](crate::WIDEST).
    TooLarge,
    /// It is no video that is known here.
    UnknownKind,
    /// It is damaged. What was shown stays.
    Damaged,
    /// The helper showed no sign for [`SLOWEST`](crate::SLOWEST).
    TooSlow,
    /// The helper ended. The file may take more memory than it is given, or a decoder failed.
    Lost,
    /// The helper said what it may not. It was ended.
    Broken,
    /// The system gave no process, thread or socket.
    NoRoom,
}

/// A decoder that this system lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    /// The kind of what it decodes, such as `video/x-h264`.
    pub kind: String,
    /// The words for it, in English: those of [`Kind::named`](crate::Kind::named), and GStreamer's own for any other.
    pub name: String,
    /// The packages to install, all of them, where they are known of this system and this kind. Before there is a file they
    /// are for all that such files mostly take and this system lacks, so that nobody installs one to read of the next. None
    /// where what opens such a file, or decodes what it mostly holds, has none.
    pub packages: Vec<&'static str>,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotHere => f.write_str("nothing here plays video"),
            Self::NoLibrary { package } => {
                write!(
                    f,
                    "GStreamer is missing: {}",
                    package.unwrap_or("no package known")
                )
            }
            Self::NotFound => f.write_str("GStreamer's plugins weren't found"),
            Self::NoDecoder(missing) => write!(f, "no decoder for {}", missing.kind),
            Self::NotPlayed => f.write_str("nothing here opens such a file"),
            Self::Unconfined => f.write_str("the helper can't be confined"),
            Self::Unreadable => f.write_str("the file can't be read"),
            Self::TooLong => f.write_str("the file is too large"),
            Self::TooLarge => f.write_str("the picture is too large"),
            Self::UnknownKind => f.write_str("the file is of no known kind"),
            Self::Damaged => f.write_str("the file is damaged"),
            Self::TooSlow => f.write_str("the helper took too long"),
            Self::Lost => f.write_str("the helper ended"),
            Self::Broken => f.write_str("the helper said what it may not"),
            Self::NoRoom => f.write_str("the system gave no process"),
        }
    }
}

impl std::error::Error for Trouble {}
