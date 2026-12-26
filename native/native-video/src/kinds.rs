//! [`Kinds`]: what this system's own decoders are for, asked before there is a file, and [`Outlook`]: what that says of one.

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
    /// AVI as it is packed.
    Avi,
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

/// What GStreamer calls one.
#[derive(Debug, Clone, Copy)]
pub struct Named {
    /// As a pipeline has it, with what tells it from its like.
    pub caps: &'static str,
    /// For a person.
    pub words: &'static str,
}

impl Kind {
    /// All that is asked for. The helper answers by their order.
    pub const ALL: [Self; 11] = [
        Self::Mp4,
        Self::Matroska,
        Self::WebM,
        Self::Avi,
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
            Self::Avi => ("video/x-msvideo", "Audio Video Interleave (AVI) demuxer"),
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

/// What a file of a media type is packed as, and what may be in it, what most have first.
struct Shape {
    types: &'static [&'static str],
    packed: Option<Kind>,
    holds: &'static [Kind],
}

const SHAPES: [Shape; 6] = [
    Shape {
        types: &["video/mp4", "video/quicktime", "video/x-m4v"],
        packed: Some(Kind::Mp4),
        holds: &[Kind::H264, Kind::H265, Kind::Av1, Kind::Vp9, Kind::Mpeg4],
    },
    Shape {
        types: &["video/webm"],
        packed: Some(Kind::WebM),
        holds: &[Kind::Vp9, Kind::Vp8, Kind::Av1],
    },
    Shape {
        types: &["video/x-matroska", "video/matroska"],
        packed: Some(Kind::Matroska),
        holds: &[
            Kind::H264,
            Kind::H265,
            Kind::Vp9,
            Kind::Av1,
            Kind::Vp8,
            Kind::Mpeg4,
        ],
    },
    Shape {
        types: &["video/x-msvideo", "video/avi"],
        packed: Some(Kind::Avi),
        holds: &[Kind::Mpeg4, Kind::H264],
    },
    // What else is in one, such as ALAC, isn't asked for: `native-sound` knows that itself.
    Shape {
        types: &["audio/mp4", "audio/x-m4a", "audio/m4a"],
        packed: Some(Kind::Mp4),
        holds: &[Kind::Aac],
    },
    Shape {
        types: &["audio/aac", "audio/aacp", "audio/x-aac"],
        packed: None,
        holds: &[Kind::Aac],
    },
];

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
    /// What most such files hold has no decoder, which is this. One that holds another kind plays.
    Unlikely(Missing),
    /// It doesn't play, whatever is in it.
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
        let is_it = |shape: &&Shape| {
            shape
                .types
                .iter()
                .any(|it| it.eq_ignore_ascii_case(essence))
        };
        let Some(shape) = SHAPES.iter().find(is_it) else {
            return Outlook::Likely;
        };
        let never = |missing: &Missing| Outlook::Never(Trouble::NoDecoder(missing.clone()));
        if let Some(missing) = shape.packed.and_then(|it| self.lack(it)) {
            return never(missing);
        }
        let Some(missing) = shape.holds.first().and_then(|it| self.lack(*it)) else {
            return Outlook::Likely;
        };
        if shape.holds.iter().all(|it| self.lack(*it).is_some()) {
            never(missing)
        } else {
            Outlook::Unlikely(missing.clone())
        }
    }
}
