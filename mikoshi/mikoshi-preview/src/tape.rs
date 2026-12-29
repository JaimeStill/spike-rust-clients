//! A recording in the made-up service's item, a sound or a video, by how far a person is with it. Its player is made up too: it
//! has no thread, no clock and no speaker, so nothing here ever makes a sound, and a press is answered within it.

use crate::client::Client;
use crate::item::Held;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::made::{Made, envelope};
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
    /// It plays, and is a person who speaks far from the microphone.
    Spoken,
    /// It plays, and is the same with a click in it, as of a switch.
    Clicked,
    /// It plays, and has short calls over a constant hiss, as over a radio: no hundredth of it is silent.
    Hissing,
    /// It plays, and has a loud part, a quiet one and silence beside each other.
    Uneven,
    /// It is paused, and its file is read half.
    HalfRead,
    /// It plays, and nothing reads how loud it is.
    Unread,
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
            "spoken" => Tape::Spoken,
            "clicked" => Tape::Clicked,
            "hissing" => Tape::Hissing,
            "uneven" => Tape::Uneven,
            "half-read" => Tape::HalfRead,
            "unread" => Tape::Unread,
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
            // Its bars show once ten minutes are read.
            Tape::HalfRead => Duration::from_secs(1_500),
            _ => LONG,
        }
    }

    /// Where it stands, unless it has only begun.
    fn at(self) -> Duration {
        match self.tape {
            Tape::HalfRead => Duration::from_secs(790),
            _ => AT,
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
        let loud = match self.tape {
            Tape::Spoken => spoken,
            Tape::Clicked => clicked,
            Tape::Hissing => hissing,
            Tape::Uneven => uneven,
            _ => music,
        };
        let length = self.duration();
        let until = match self.tape {
            Tape::HalfRead => self.at() + Duration::from_secs(2),
            _ => length,
        };
        let has_envelope = self.picture.is_none() && self.tape != Tape::Unread;
        let envelope = has_envelope.then(|| envelope(loud, length, until));
        let made = Made::sound(length);
        let made = match self.picture {
            Some(size) if self.tape != Tape::Unseen => made.watched(size),
            _ => made,
        };
        let recording = Recording::made(match self.tape {
            Tape::Playing
            | Tape::Paused
            | Tape::Spoken
            | Tape::Clicked
            | Tape::Hissing
            | Tape::Uneven
            | Tape::HalfRead
            | Tape::Unread => made,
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
        });
        Some(match envelope {
            Some(envelope) => recording.with_envelope(envelope),
            None => recording,
        })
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
            client.ask(Asked::Recording(Playing::Seek(self.at())));
        }
        // What says something of its own stands still, so that it can be read and drawn once.
        if matches!(
            self.tape,
            Tape::Paused | Tape::Silent | Tape::Unseen | Tape::HalfRead
        ) {
            client.ask(Asked::Recording(Playing::Pause));
        }
    }
}

/// A number from 0 to 1 that is always the same for this one.
fn chance(of: u32) -> f32 {
    let mixed = (of ^ (of >> 7)).wrapping_mul(2_654_435_761);
    ((mixed ^ (mixed >> 15)) % 1_000) as f32 / 1_000.0
}

/// How loud music is at a hundredth of a second: a beat twice a second, over notes that swell and fade.
fn music(at: u32) -> f32 {
    let beat = (-((at % 50) as f32) / 12.0).exp() * [0.8, 0.45][(at / 50 % 2) as usize];
    let note = 0.32 * (-((at % 25) as f32) / 40.0).exp() * (0.6 + 0.4 * chance(at / 25));
    let part = [0.35, 0.75, 1.0, 0.6][(at / 1_600 % 4) as usize];
    ((beat + note) * part * (0.85 + 0.15 * chance(at))).min(1.0)
}

/// How loud a person is who speaks, in words and pauses, at a twentieth of the loudest.
fn spoken(at: u32) -> f32 {
    let said = at / 22;
    let is_pause = said % 13 > 10 || chance(said) < 0.12;
    if is_pause {
        return 0.0008 * chance(at);
    }
    let rise = (std::f32::consts::PI * (at % 22) as f32 / 22.0).sin();
    0.05 * (0.4 + 0.6 * chance(said)) * rise * (0.8 + 0.2 * chance(at))
}

/// The same with the loudest that there is for three hundredths, two seconds after where it stands and once more later on.
fn clicked(at: u32) -> f32 {
    if (7_400..7_403).contains(&at) || (15_000..15_003).contains(&at) {
        1.0
    } else {
        spoken(at)
    }
}

/// Calls of a few seconds, a third of the time at most, over a hiss that is a fifth as loud.
fn hissing(at: u32) -> f32 {
    let hiss = 0.08 + 0.02 * chance(at);
    if chance(at / 400) < 0.3 {
        hiss.max(8.0 * spoken(at))
    } else {
        hiss
    }
}

/// Loud music, quiet speech and silence, two seconds of each by turns.
fn uneven(at: u32) -> f32 {
    match at / 200 % 3 {
        0 => music(at),
        1 => spoken(at),
        _ => 0.0,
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
