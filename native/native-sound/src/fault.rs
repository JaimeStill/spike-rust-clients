//! [`Fault`]: why a sound can't be played, in a word that a screen can say in its own.

use std::fmt;
use std::io::ErrorKind;

/// Why a sound can't be opened, or stopped playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The file can't be read.
    Unreadable(ErrorKind),
    /// The file is longer than [`LONGEST`](crate::LONGEST); of an [`Envelope`](crate::Envelope) also, the sound is longer than
    /// [`LONGEST_DRAWN`](crate::LONGEST_DRAWN), though it plays.
    TooLong,
    /// The file is of no kind that is known here.
    UnknownKind,
    /// The file is known, and has no sound in it.
    NoSound,
    /// Its sound is in a codec that isn't played, by its name where it is known: `AAC`, before all.
    Codec(Option<&'static str>),
    /// Its rate or its channels are past what is played.
    Shape,
    /// The file is damaged, or was made to do harm.
    Damaged,
    /// The file took longer than [`SLOWEST`](crate::SLOWEST) over one piece of work. Whether it is the file's fault, or a
    /// disk's, isn't known.
    TooSlow,
    /// [`MOST_STUCK`](crate::MOST_STUCK) files are at such work still, and nothing can stop them but the program's end.
    Stuck,
    /// No sound server answers. On macOS and Windows, there is no device to play on.
    NoServer,
    /// The sound server went away, or stopped answering, or ended this sound.
    ServerGone,
    /// The sound server is there and refused.
    Refused,
    /// This crate failed, or a source that isn't its own did.
    Broken,
}

impl Fault {
    /// Its sound is in AAC, which isn't played here and may be by something else that a system has.
    pub const AAC: Self = Self::Codec(Some("AAC"));

    /// Whether it is that.
    pub fn is_aac(self) -> bool {
        self == Self::AAC
    }

    /// Whether [`play`](crate::Player::play) may do better now: it is the sound server's, and not the file's.
    pub fn is_passing(self) -> bool {
        matches!(self, Self::NoServer | Self::ServerGone | Self::Refused)
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(kind) => write!(f, "the file can't be read: {kind}"),
            Self::TooLong => f.write_str("the file is too large"),
            Self::UnknownKind => f.write_str("the file is of no known kind"),
            Self::NoSound => f.write_str("the file has no sound"),
            Self::Codec(Some(name)) => write!(f, "{name} isn't played"),
            Self::Codec(None) => f.write_str("the sound's codec isn't played"),
            Self::Shape => f.write_str("the sound's rate or channels aren't played"),
            Self::Damaged => f.write_str("the file is damaged"),
            Self::TooSlow => f.write_str("the file took too long"),
            Self::Stuck => f.write_str("too many files are stuck"),
            Self::NoServer => f.write_str("there is no sound server"),
            Self::ServerGone => f.write_str("the sound server went away"),
            Self::Refused => f.write_str("the sound server refused"),
            Self::Broken => f.write_str("playing failed"),
        }
    }
}

impl std::error::Error for Fault {}
