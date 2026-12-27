//! A recording in the made-up service's item, a sound or a video, by how far a person is with it. Its player is made up too: it
//! has no thread, no clock and no speaker, so nothing here ever makes a sound, and a press is answered within it.

use crate::client::Client;
use crate::item::Held;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::made::Made;
use mikoshi_domain::content::recording::video::{Missing, Trouble as Unwatched};
use mikoshi_domain::content::recording::{LONGEST, Recording, Trouble};
use mikoshi_domain::error::Error;
use mikoshi_fixture::speaker::Fault;
use mikoshi_screens::Feed;
use mikoshi_state::command::{Command as Asked, Playing};
use mikoshi_state::request::Heard;
use native_core::error::Error as ServiceError;
use std::time::Duration;

/// How long it is, and where a person is in it.
const LONG: Duration = Duration::from_secs(235);
const AT: Duration = Duration::from_secs(72);

/// A recording, and how far a person is with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reel {
    pub tape: Tape,
    /// How many pixels its picture is wide and high, where it has one.
    pub picture: Option<(u32, u32)>,
}

/// How far a person is with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tape {
    /// Nobody asked to play it yet.
    Unasked,
    /// The same, and most of its kind need what the system lacks.
    Doubted,
    /// Some of it is here.
    Coming,
    /// The connection was lost on the way.
    Lost,
    Playing,
    /// It plays, and its first picture hasn't come.
    Begun,
    /// It plays, and nothing comes.
    Waiting,
    Paused,
    Ended,
    /// No sound server answers.
    Unheard,
    /// It is damaged half way.
    Damaged,
    /// What decodes it ended half way.
    Stopped,
    /// It plays, and nothing here decodes its sound.
    Silent,
    /// It plays without its picture, which nothing here decodes.
    Unseen,
    /// It was made for a brighter screen.
    Bright,
    /// Nobody knows how long it is.
    Unmeasured,
    /// The system lacks what plays videos.
    NoLibrary,
    /// The system lacks what decodes this one, and nobody knows the package.
    NoDecoder,
    /// Nothing here plays its kind.
    NotHere,
    /// It is longer than is fetched to be played.
    TooLarge,
}

/// The shape that most videos have, and two others.
pub(crate) const WIDE: (u32, u32) = (1280, 720);
pub(crate) const TALL: (u32, u32) = (720, 1280);
pub(crate) const TINY: (u32, u32) = (64, 48);

impl Reel {
    /// The one that is called so in a capture: `tape` or `film`, and how far a person is with it.
    pub fn of(screen: &str) -> Option<Self> {
        let (kind, how) = screen.split_once('-').unwrap_or((screen, ""));
        let picture = match (kind, how) {
            ("tape", _) => None,
            ("film", "tall") => Some(TALL),
            ("film", "tiny") => Some(TINY),
            ("film", _) => Some(WIDE),
            _ => return None,
        };
        let tape = match how {
            "" => Tape::Unasked,
            "doubted" => Tape::Doubted,
            "coming" => Tape::Coming,
            "lost" => Tape::Lost,
            "playing" | "tall" | "tiny" => Tape::Playing,
            "begun" => Tape::Begun,
            "waiting" => Tape::Waiting,
            "paused" => Tape::Paused,
            "ended" => Tape::Ended,
            "unheard" => Tape::Unheard,
            "damaged" => Tape::Damaged,
            "stopped" => Tape::Stopped,
            "silent" => Tape::Silent,
            "unseen" => Tape::Unseen,
            "bright" => Tape::Bright,
            "unmeasured" => Tape::Unmeasured,
            "no-library" => Tape::NoLibrary,
            "no-decoder" => Tape::NoDecoder,
            "not-here" => Tape::NotHere,
            "too-large" => Tape::TooLarge,
            _ => return None,
        };
        Some(Self { tape, picture })
    }

    /// It, as what an item has.
    pub fn held(self) -> Held {
        match self.picture {
            Some(size) => Held::Film(self.tape, size),
            None => Held::Tape(self.tape),
        }
    }

    /// Its name and its media type.
    pub fn named(self) -> (&'static str, &'static str) {
        let is_aac = matches!(self.tape, Tape::NotHere | Tape::NoLibrary | Tape::NoDecoder);
        match self.picture {
            Some(_) => ("night-loading.mp4", "video/mp4"),
            None if is_aac => ("harbor-master-1901.aac", "audio/aac"),
            None => ("harbor-master-on-the-storm-of-1901.ogg", "audio/ogg"),
        }
    }

    pub fn size(self) -> u64 {
        match (self.tape, self.picture) {
            (Tape::TooLarge, _) => LONGEST + 240_000_000,
            (_, Some(_)) => 48_228_201,
            (_, None) => 3_228_201,
        }
    }

    pub fn duration(self) -> Duration {
        match self.tape {
            Tape::TooLarge => Duration::from_secs(7 * 3600 + 312),
            _ => LONG,
        }
    }

    /// Why it can't be played, where that is known before anybody asks.
    fn refused(self) -> Option<Trouble> {
        Some(match self.tape {
            Tape::NotHere if self.picture.is_some() => Unwatched::NotHere.into(),
            Tape::NotHere => Fault::AAC.into(),
            Tape::TooLarge => Fault::TooLong.into(),
            Tape::NoLibrary => {
                let packages = vec!["gst-plugins-base", "gst-plugins-good", "gst-libav"];
                Trouble::from(Unwatched::NoLibrary { package: None }).taking(packages)
            }
            Tape::NoDecoder => missing(Vec::new()).into(),
            _ => return None,
        })
    }

    /// What speaks against it before anybody asks, though it may play.
    fn doubt(self) -> Option<Trouble> {
        (self.tape == Tape::Doubted).then(|| {
            let mut missing = missing(vec!["gst-libav"]);
            if self.picture.is_some() {
                missing.name = "H.264 decoder".to_owned();
            }
            missing.into()
        })
    }

    /// What is known of it before anybody asks. Nothing, where that is an error.
    pub fn preview(self) -> Option<Preview> {
        let kind = if self.picture.is_some() {
            Kind::Video
        } else {
            Kind::Audio
        };
        match self.refused() {
            Some(why) if why.may_pass() => None,
            Some(why) => Some(Preview::Unshown(Some(why.to_string()))),
            None => Some(Preview::Playable(kind, self.doubt())),
        }
    }

    fn recording(self) -> Option<Recording> {
        let made = Made::sound(LONG);
        let made = match self.picture {
            Some(size) if self.tape != Tape::Unseen => made.watched(size),
            _ => made,
        };
        Some(Recording::made(match self.tape {
            Tape::Playing | Tape::Paused => made,
            Tape::Begun => made.unseen(),
            Tape::Waiting => made.waits(),
            Tape::Ended => made.ends(),
            Tape::Unheard => made.fails(Fault::NoServer),
            Tape::Damaged => made.fails(Fault::Damaged),
            Tape::Stopped => made.fails(Unwatched::Lost),
            Tape::Silent => made.lacking(missing(vec!["gst-libav"])),
            Tape::Unseen => made.lacking(missing(Vec::new())),
            Tape::Bright => made.bright(),
            Tape::Unmeasured => made.unmeasured(),
            Tape::Unasked
            | Tape::Doubted
            | Tape::Coming
            | Tape::Lost
            | Tape::NoLibrary
            | Tape::NoDecoder
            | Tape::NotHere
            | Tape::TooLarge => return None,
        }))
    }

    /// Brings the client so far, as a person does.
    pub fn play(self, client: &mut Client) {
        if matches!(self.tape, Tape::Unasked | Tape::Doubted) {
            return;
        }
        if let Some(why) = self.refused() {
            client.screen.feed_mut().settle();
            client.answer_content(Heard::Failed(Error::Unplayed(why)));
            return;
        }
        client.ask(Asked::Recording(Playing::Play));
        client.screen.feed_mut().settle();
        let Some(recording) = self.recording() else {
            client.answer_content(match self.tape {
                Tape::Coming => Heard::Read(self.size() / 8 * 3),
                _ => Heard::Failed(
                    ServiceError::Network("the connection was lost".to_owned()).into(),
                ),
            });
            return;
        };
        client.answer_content(Heard::Preview(Preview::Recording(recording)));
        client.screen.feed_mut().hear_recording();
        if matches!(
            self.tape,
            Tape::Ended | Tape::Unheard | Tape::Damaged | Tape::Stopped
        ) {
            return;
        }
        if !matches!(self.tape, Tape::Begun | Tape::Waiting) {
            client.ask(Asked::Recording(Playing::Seek(AT)));
        }
        // What says something of its own stands still, so that it can be read and drawn once.
        if matches!(self.tape, Tape::Paused | Tape::Silent | Tape::Unseen) {
            client.ask(Asked::Recording(Playing::Pause));
        }
    }
}

fn missing(packages: Vec<&'static str>) -> Missing {
    let (kind, name) = if !packages.is_empty() {
        ("audio/mpeg", "MPEG-4 AAC decoder")
    } else {
        ("video/x-h265", "H.265 decoder")
    };
    Missing {
        kind: kind.to_owned(),
        name: name.to_owned(),
        packages,
    }
}
