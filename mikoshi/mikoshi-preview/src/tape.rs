//! A recording in the made-up service's item, by how far a person is with it. It has a player, which plays to nobody: nothing
//! here ever makes a sound, nor looks for a device.

use crate::client::Client;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::recording::{Event, LONGEST, Recording, State, Trouble};
use mikoshi_fixture::speaker::{Fault, Quiet, Then, Tone};
use mikoshi_screens::Feed;
use mikoshi_state::command::{Command as Asked, Playing};
use mikoshi_state::request::Heard;
use native_core::error::Error as ServiceError;
use std::time::{Duration, Instant};

/// How long it is, and where a person is in it.
const LONG: Duration = Duration::from_secs(235);
const AT: Duration = Duration::from_secs(72);
/// How long its player has to come where it is to be: it takes milliseconds.
const SOON: Duration = Duration::from_secs(5);

/// How far a person is with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tape {
    /// Nobody asked to play it yet.
    Unasked,
    /// Some of it is here.
    Coming,
    /// The connection was lost on the way.
    Lost,
    Playing,
    /// It plays, and the disk gives nothing.
    Waiting,
    Paused,
    Ended,
    /// No sound server answers.
    Unheard,
    /// It is damaged half way.
    Damaged,
    /// It is of a kind that nothing here plays.
    Aac,
    /// It is longer than is fetched to be played.
    TooLarge,
}

impl Tape {
    /// Its name and its media type.
    pub fn named(self) -> (&'static str, &'static str) {
        match self {
            Self::Aac => ("harbor-master-1901.aac", "audio/aac"),
            _ => ("harbor-master-on-the-storm-of-1901.ogg", "audio/ogg"),
        }
    }

    pub fn size(self) -> u64 {
        match self {
            Self::TooLarge => LONGEST + 240_000_000,
            _ => 3_228_201,
        }
    }

    pub fn duration(self) -> Duration {
        match self {
            Self::TooLarge => Duration::from_secs(7 * 3600 + 312),
            _ => LONG,
        }
    }

    /// What is known of it before anybody asks.
    pub fn preview(self) -> Preview {
        let refused = |why: Fault| Preview::Unshown(Some(Trouble::from(why).to_string()));
        match self {
            Self::Aac => refused(Fault::Codec(Some("AAC"))),
            Self::TooLarge => refused(Fault::TooLong),
            _ => Preview::Playable(Kind::Audio),
        }
    }

    fn recording(self) -> Option<Recording> {
        let tone = |then| Tone::new(LONG, then);
        let still = Quiet::still();
        let sound = match self {
            Self::Unasked | Self::Coming | Self::Lost | Self::Aac | Self::TooLarge => return None,
            Self::Waiting => Recording::of_sound(tone(Then::Waits), Quiet::instant()),
            Self::Damaged => Recording::of_sound(tone(Then::Fails), Quiet::instant()),
            Self::Unheard => {
                Recording::of_sound(tone(Then::Ends), Quiet::refusing(Fault::NoServer))
            }
            Self::Ended => Recording::of_sound(tone(Then::Ends), Quiet::instant()),
            Self::Playing | Self::Paused => Recording::of_sound(tone(Then::Ends), still),
        };
        sound.ok()
    }

    /// Brings the client so far, as a person does.
    pub fn play(self, client: &mut Client) {
        if matches!(self, Self::Unasked | Self::Aac | Self::TooLarge) {
            return;
        }
        client.ask(Asked::Recording(Playing::Play));
        client.screen.feed_mut().settle();
        let Some(sound) = self.recording() else {
            client.answer_content(match self {
                Self::Coming => Heard::Read(1_210_000),
                _ => Heard::Failed(
                    ServiceError::Network("the connection was lost".to_owned()).into(),
                ),
            });
            return;
        };
        client.answer_content(Heard::Preview(Preview::Recording(sound)));
        client.screen.feed_mut().hear_recording(Playing::Play);
        if matches!(self, Self::Playing | Self::Paused) {
            client.ask(Asked::Recording(Playing::Seek(AT)));
        }
        if self == Self::Paused {
            client.ask(Asked::Recording(Playing::Pause));
        }
    }

    /// Waits until its sound came to where it goes by itself once this was asked, and says what it tells of that.
    pub fn told(self, sound: &Recording, asked: Playing) -> Option<Event> {
        let begun = Instant::now();
        while begun.elapsed() < SOON {
            let now = sound.now();
            let is_there = match (asked, now.state) {
                (Playing::Play, State::Playing) => match self {
                    Self::Waiting => now.is_waiting,
                    Self::Ended | Self::Unheard | Self::Damaged => false,
                    _ => true,
                },
                (Playing::Play, State::Ended) => return Some(Event::Ended),
                (Playing::Play, State::Failed(why)) => return Some(Event::Failed(why)),
                (Playing::Seek(_), State::Ended) => false,
                _ => true,
            };
            if is_there {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        None
    }
}
