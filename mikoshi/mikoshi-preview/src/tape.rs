//! A recording in the made-up service's item, by how far a person is with it. It has a player, which plays to nobody: nothing
//! here ever makes a sound, nor looks for a device.

use crate::client::Client;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::sound::{Event, Fault, LONGEST, Sound, State};
use mikoshi_fixture::speaker::{Quiet, Then, Tone};
use mikoshi_screens::Feed;
use mikoshi_state::command::{Command as Asked, Playing};
use mikoshi_state::request::{Heard, Listen, Source};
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
        let refused = |why: Fault| Preview::Unshown(Some(why.to_string()));
        match self {
            Self::Aac => refused(Fault::Codec(Some("AAC"))),
            Self::TooLarge => refused(Fault::TooLong),
            _ => Preview::Playable(Kind::Audio),
        }
    }

    fn sound(self) -> Option<Sound> {
        let tone = |then| Tone::new(LONG, then);
        let still = Quiet::still();
        let sound = match self {
            Self::Unasked | Self::Coming | Self::Lost | Self::Aac | Self::TooLarge => return None,
            Self::Waiting => Sound::new(tone(Then::Waits), Quiet::fast(1_000)),
            Self::Damaged => Sound::new(tone(Then::Fails), Quiet::fast(1_000)),
            Self::Unheard => Sound::new(tone(Then::Ends), Quiet::refusing(Fault::NoServer)),
            Self::Ended => Sound::new(tone(Then::Ends), Quiet::fast(1_000)),
            Self::Playing | Self::Paused => Sound::new(tone(Then::Ends), still),
        };
        sound.ok()
    }

    /// Brings the client so far, as a person does.
    pub fn play(self, client: &mut Client) {
        if matches!(self, Self::Unasked | Self::Aac | Self::TooLarge) {
            return;
        }
        client.ask(Asked::Sound(Playing::Play));
        client.screen.feed_mut().settle();
        let Some(sound) = self.sound() else {
            client.answer_content(match self {
                Self::Coming => Heard::Read(1_210_000),
                _ => Heard::Failed(
                    ServiceError::Network("the connection was lost".to_owned()).into(),
                ),
            });
            return;
        };
        client.answer_content(Heard::Preview(Preview::Sound(sound.clone())));
        if matches!(self, Self::Playing | Self::Paused) {
            client.ask(Asked::Sound(Playing::Seek(AT)));
        }
        if self == Self::Paused {
            client.ask(Asked::Sound(Playing::Pause));
        }
        let is_there = || {
            let now = sound.now();
            match self {
                Self::Waiting => now.is_waiting,
                Self::Ended => now.state == State::Ended,
                Self::Unheard | Self::Damaged => matches!(now.state, State::Failed(_)),
                _ => true,
            }
        };
        let begun = Instant::now();
        while !is_there() && begun.elapsed() < SOON {
            std::thread::sleep(Duration::from_millis(2));
        }
        let told = match sound.now().state {
            State::Ended => Event::Ended,
            State::Failed(why) => Event::Failed(why),
            _ => return,
        };
        let is_sound = |it: &Listen| matches!(it.source, Source::Sound(_));
        if let Some(listen) = client.state().listens().into_iter().find(is_sound) {
            client.hear(&listen, Heard::Sound(told));
        }
    }
}
