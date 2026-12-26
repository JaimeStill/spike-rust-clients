//! [`Answer`]: whether video plays here, asked before there is a file; [`Kinds`]: what this system's own decoders are for; and
//! [`Outlook`]: what that says of a file.

use crate::{Missing, Trouble, packages};

/// What a file is packed as, or what is packed in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// MP4 and MOV as they are packed.
    Mp4,
    /// Matroska as it is packed.
    Matroska,
    /// WebM as it is packed.
    WebM,
    /// H.264.
    H264,
    /// H.265, or HEVC.
    H265,
    /// AV1.
    Av1,
    /// VP9.
    Vp9,
    /// VP8.
    Vp8,
    /// The picture of MPEG-4's second part, which is older than H.264.
    Mpeg4,
    /// AAC.
    Aac,
}

/// How one is called. A person is told the same words whether it was asked for or was missed by a file.
#[derive(Debug, Clone, Copy)]
pub struct Named {
    /// As GStreamer has it, with what tells it from its like.
    pub caps: &'static str,
    /// For a person.
    pub words: &'static str,
}

impl Kind {
    /// All that is asked for. The helper answers by their order.
    pub const ALL: [Self; 10] = [
        Self::Mp4,
        Self::Matroska,
        Self::WebM,
        Self::H264,
        Self::H265,
        Self::Av1,
        Self::Vp9,
        Self::Vp8,
        Self::Mpeg4,
        Self::Aac,
    ];

    /// Its names.
    pub fn named(self) -> Named {
        let (caps, words) = match self {
            Self::Mp4 => ("video/quicktime", "Quicktime demuxer"),
            Self::Matroska => ("video/x-matroska", "Matroska demuxer"),
            Self::WebM => ("video/webm", "WebM demuxer"),
            Self::H264 => ("video/x-h264", "H.264 decoder"),
            Self::H265 => ("video/x-h265", "H.265 decoder"),
            Self::Av1 => ("video/x-av1", "AV1 decoder"),
            Self::Vp9 => ("video/x-vp9", "VP9 decoder"),
            Self::Vp8 => ("video/x-vp8", "VP8 decoder"),
            Self::Mpeg4 => (
                "video/mpeg, mpegversion=(int)4, systemstream=(boolean)false",
                "MPEG-4 Video decoder",
            ),
            Self::Aac => ("audio/mpeg, mpegversion=(int)4", "MPEG-4 AAC decoder"),
        };
        Named { caps, words }
    }

    fn missing(self, release: &str) -> Missing {
        let Named { caps, words } = self.named();
        let kind = caps.split(',').next().unwrap_or(caps);
        Missing {
            kind: kind.to_owned(),
            name: words.to_owned(),
            package: packages::decoder(release, kind),
        }
    }
}

/// What a file of a media type is packed as, and what most of them hold.
struct Shape {
    types: &'static [&'static str],
    packed: Kind,
    usual: Kind,
}

const SHAPES: [Shape; 5] = [
    Shape {
        types: &["video/mp4", "video/quicktime", "video/x-m4v"],
        packed: Kind::Mp4,
        usual: Kind::H264,
    },
    Shape {
        types: &["video/webm"],
        packed: Kind::WebM,
        usual: Kind::Vp9,
    },
    Shape {
        types: &["video/x-matroska", "video/matroska"],
        packed: Kind::Matroska,
        usual: Kind::H264,
    },
    // What else is in one, such as ALAC, isn't asked for: `native-sound` knows that itself.
    Shape {
        types: &["audio/mp4", "audio/x-m4a", "audio/m4a"],
        packed: Kind::Mp4,
        usual: Kind::Aac,
    },
    Shape {
        types: &["audio/aac", "audio/aacp", "audio/x-aac"],
        packed: Kind::Aac,
        usual: Kind::Aac,
    },
];

/// The media types of what the helper has no reader for, whatever a system has.
const UNREAD: [&str; 2] = ["video/x-msvideo", "video/avi"];

/// Whether video plays here at all, as [`Helper::asks`](crate::Helper::asks) found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// It does, but for the kinds that these lack.
    Plays(Kinds),
    /// It doesn't, and trying again changes nothing until something is installed: the one to tell a person before a file is
    /// fetched.
    Never(Trouble),
    /// Nobody knows, for this went wrong as it was asked. It says nothing of any file, so it takes nothing away from a person:
    /// [`Video::open`](crate::Video::open) will tell.
    Unsaid(Trouble),
}

impl From<Result<Kinds, Trouble>> for Answer {
    fn from(said: Result<Kinds, Trouble>) -> Self {
        match said {
            Ok(kinds) => Self::Plays(kinds),
            Err(why @ (Trouble::NotHere | Trouble::NoLibrary { .. } | Trouble::Unconfined)) => {
                Self::Never(why)
            }
            // Of a file, which there was none of, or of this one try.
            Err(
                why @ (Trouble::NoDecoder(_)
                | Trouble::NotPlayed
                | Trouble::Unreadable
                | Trouble::TooLong
                | Trouble::TooLarge
                | Trouble::UnknownKind
                | Trouble::Damaged
                | Trouble::TooSlow
                | Trouble::Lost
                | Trouble::Broken
                | Trouble::NoRoom),
            ) => Self::Unsaid(why),
        }
    }
}

/// Which kinds this system decodes. It is as old as the ask: what a person installs since shows in the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kinds {
    lacks: Vec<(Kind, Missing)>,
}

/// What is to be expected of a file, by its media type alone. Which kind is in it only its bytes say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outlook {
    /// What it is packed as is opened, and what most such files hold is decoded. A type that isn't known here is this too,
    /// since nothing speaks against it.
    Likely,
    /// What most such files hold has no decoder, which is this. One that holds another kind plays, if only its sound.
    Unlikely(Missing),
    /// It doesn't play, whatever is in it: nothing here opens such a file.
    Never(Trouble),
}

impl Kinds {
    /// A system that decodes these, and says this of itself in its `os-release`, by which its packages are known.
    pub fn new(has: &[Kind], release: &str) -> Self {
        let lacks = Kind::ALL.into_iter().filter(|kind| !has.contains(kind));
        Self {
            lacks: lacks.map(|kind| (kind, kind.missing(release))).collect(),
        }
    }

    fn lack(&self, kind: Kind) -> Option<&Missing> {
        let mut lacks = self.lacks.iter();
        lacks.find(|(own, _)| *own == kind).map(|(_, it)| it)
    }

    /// What to expect of a file of this media type. Its case and its parameters don't count.
    pub fn of(&self, media_type: &str) -> Outlook {
        let essence = media_type.split(';').next().unwrap_or_default().trim();
        let is_in = |types: &[&str]| types.iter().any(|it| it.eq_ignore_ascii_case(essence));
        if is_in(&UNREAD) {
            return Outlook::Never(Trouble::NotPlayed);
        }
        let Some(shape) = SHAPES.iter().find(|shape| is_in(shape.types)) else {
            return Outlook::Likely;
        };
        if let Some(missing) = self.lack(shape.packed) {
            return Outlook::Never(Trouble::NoDecoder(missing.clone()));
        }
        self.lack(shape.usual)
            .map_or(Outlook::Likely, |it| Outlook::Unlikely(it.clone()))
    }
}
