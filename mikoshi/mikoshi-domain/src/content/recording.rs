//! A recording that plays, a sound or a video, as one view of it has it.
//!
//! What decodes and plays it is `native-sound`'s and `native-video`'s, whose pages say what each plays, and its limits. Here
//! is what of the service's is one, the client's own words for how it stands and why not, and [`Recording`], the hold of it
//! that a state keeps: it plays for no longer than somebody holds it.

use std::borrow::Cow;
use std::fmt;
use std::future::{pending, poll_fn};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::{Poll, Waker};
use std::time::Duration;

use native_http::runtime::Bench;
use native_sound::{Decoder, Fault, Output, Player, Shape, Speaker};

use super::Preview;
use crate::error::Error;
use crate::items::size_in_words;

/// The largest file that is played, in bytes.
pub use native_sound::LONGEST;

/// How a recording stands now.
#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    /// Whether it plays.
    pub state: State,
    /// The place that is heard, or seen where nothing is.
    pub place: Duration,
    /// The length, where it is known.
    pub length: Option<Duration>,
    /// From 0 to 1.
    pub volume: f32,
    /// Whether it plays in name alone, since the file gives nothing.
    pub is_waiting: bool,
}

/// Whether a recording plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// It stands at its place.
    Paused,
    /// It plays, or is about to within milliseconds.
    Playing,
    /// It was played to its end, and stands there.
    Ended,
    /// It stopped at its place.
    Failed(Trouble),
}

/// What a recording tells of its own accord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// It was played to its end.
    Ended,
    /// It stopped.
    Failed(Trouble),
    /// It may stand otherwise than it was last seen.
    Moved,
}

/// Why a recording can't be played, or stopped: what is said of it, and what may help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    said: Cow<'static, str>,
    /// What may help.
    pub helps: Helps,
}

/// What may have a recording play after all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Helps {
    /// To press Play once more: it is still open.
    Play,
    /// To open the same file another time.
    Opening,
    /// Nothing here.
    Nothing,
}

impl Trouble {
    /// Whether the same recording may play another time.
    pub fn may_pass(&self) -> bool {
        self.helps != Helps::Nothing
    }
}

/// The reason alone, as part of a sentence.
impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said)
    }
}

impl From<Fault> for Trouble {
    fn from(fault: Fault) -> Self {
        let helps = match fault {
            Fault::NoServer | Fault::ServerGone | Fault::Refused => Helps::Play,
            Fault::TooSlow | Fault::Stuck | Fault::Broken | Fault::Unreadable(_) => Helps::Opening,
            Fault::TooLong
            | Fault::UnknownKind
            | Fault::NoSound
            | Fault::Codec(_)
            | Fault::Shape
            | Fault::Damaged => Helps::Nothing,
        };
        let said = match fault {
            Fault::TooLong => {
                let most = size_in_words(LONGEST);
                format!("it is larger than the {most} that are played")
            }
            _ => fault.to_string(),
        };
        Self {
            said: said.into(),
            helps,
        }
    }
}

/// What plays recordings, on a bench of its own, so that a file that takes long to open holds up no picture and no text.
#[derive(Clone)]
pub struct Recordings {
    speaker: Arc<dyn Fn() -> Box<dyn Speaker> + Send + Sync>,
    bench: Bench,
}

impl fmt::Debug for Recordings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recordings").finish_non_exhaustive()
    }
}

impl Recordings {
    /// Each by a speaker of its own.
    pub fn new<S: Speaker + 'static>(speaker: impl Fn() -> S + Send + Sync + 'static) -> Self {
        Self {
            speaker: Arc::new(move || Box::new(speaker())),
            bench: Bench::default(),
        }
    }

    /// The one in the file, paused at its beginning. What may do better another time is an error, which a person may ask for
    /// again.
    pub(super) async fn open(&self, path: PathBuf) -> Result<Preview, Error> {
        let speaker = (self.speaker)();
        let opened = self.bench.run(move |_| {
            let sound = Decoder::at(&path).map_err(Trouble::from);
            Ok(sound.and_then(|it| Recording::of_sound(it, Own(speaker))))
        });
        match opened.await? {
            Ok(recording) => Ok(Preview::Recording(recording)),
            Err(why) if why.may_pass() => Err(Error::Unplayed(why)),
            Err(why) => Ok(Preview::Unshown(Some(why.to_string()))),
        }
    }
}

/// Why nothing of this media type and length plays, where that is known before any of it is fetched.
pub(super) fn refused(media_type: &str, length: u64) -> Option<Trouble> {
    let essence = media_type.split(';').next().unwrap_or_default().trim();
    let is_aac = ["audio/aac", "audio/aacp", "audio/x-aac"]
        .iter()
        .any(|aac| essence.eq_ignore_ascii_case(aac));
    let fault = if is_aac {
        Some(Fault::Codec(Some("AAC")))
    } else {
        (length > LONGEST).then_some(Fault::TooLong)
    };
    fault.map(Trouble::from)
}

/// One that is a speaker by being held.
struct Own(Box<dyn Speaker>);

impl Speaker for Own {
    fn open(&mut self, shape: Shape, ear: native_sound::Ear) -> Result<Box<dyn Output>, Fault> {
        self.0.open(shape, ear)
    }
}

/// What plays one recording: a sound's player, a video, or what a test stands in for them. None of these waits for anything.
pub trait Plays: Send {
    /// Goes on: from its place, from the beginning after its end, and once more after what [`Helps::Play`] helps.
    fn play(&mut self);
    /// Stops where it is.
    fn pause(&mut self);
    /// Goes to this place, playing or paused as it is.
    fn seek(&mut self, to: Duration);
    /// How loud it is, from 0 to 1.
    fn volume(&mut self, volume: f32);
    /// How it stands.
    fn now(&mut self) -> Now;
}

impl Plays for Player {
    fn play(&mut self) {
        Self::play(self);
    }

    fn pause(&mut self) {
        Self::pause(self);
    }

    fn seek(&mut self, to: Duration) {
        Self::seek(self, to);
    }

    fn volume(&mut self, volume: f32) {
        Self::volume(self, volume);
    }

    fn now(&mut self) -> Now {
        let now = Self::now(self);
        Now {
            state: match now.state {
                native_sound::State::Paused => State::Paused,
                native_sound::State::Playing => State::Playing,
                native_sound::State::Ended => State::Ended,
                native_sound::State::Failed(why) => State::Failed(why.into()),
            },
            place: now.place,
            length: now.length,
            volume: now.volume,
            is_waiting: now.is_waiting,
        }
    }
}

/// A recording that is open. Each copy holds the same one, and it ends as the last of them goes.
///
/// It is the one that knows whether it plays and where it is: each command returns at once, and [`now`](Self::now) shows it
/// from then on.
#[derive(Clone)]
pub struct Recording {
    held: Arc<Mutex<Held>>,
    bell: Bell,
}

struct Held {
    plays: Box<dyn Plays>,
    /// Whether it was told that it stands at its end or was stopped, since it was last asked to go on.
    is_told: bool,
}

impl fmt::Debug for Recording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Recording({:?})", self.now())
    }
}

/// The same one.
impl PartialEq for Recording {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.held, &other.held)
    }
}

impl Recording {
    /// The one that `open` makes, which is given a bell to ring, from any thread, when it may stand otherwise.
    pub fn new<P: Plays + 'static>(
        open: impl FnOnce(Bell) -> Result<P, Trouble>,
    ) -> Result<Self, Trouble> {
        let bell = Bell::default();
        let plays = Box::new(open(bell.clone())?);
        let is_told = false;
        Ok(Self {
            held: Arc::new(Mutex::new(Held { plays, is_told })),
            bell,
        })
    }

    /// The sound in this source, heard by this speaker.
    pub fn of_sound(
        source: impl native_sound::Source + 'static,
        speaker: impl Speaker + 'static,
    ) -> Result<Self, Trouble> {
        Self::new(|bell| Ok(Player::new(source, speaker, move |_| bell.ring())?))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        lock(&self.held)
    }

    /// Goes on: from its place, from the beginning after its end, and once more after what [`Helps::Play`] helps.
    pub fn play(&self) {
        let mut held = self.held();
        held.plays.play();
        held.is_told = false;
    }

    /// Stops where it is.
    pub fn pause(&self) {
        self.held().plays.pause();
    }

    /// Goes to this place, playing or paused as it is.
    pub fn seek(&self, to: Duration) {
        let mut held = self.held();
        held.plays.seek(to);
        held.is_told = false;
    }

    /// How loud it is, from 0 to 1.
    pub fn volume(&self, volume: f32) {
        self.held().plays.volume(volume);
    }

    /// How it stands. While it plays the place moves on, so that is asked for each frame.
    pub fn now(&self) -> Now {
        let mut held = self.held();
        let now = held.plays.now();
        // A video's end may be seen here first.
        if !held.is_told && now.state.stopped().is_some() {
            self.bell.ring();
        }
        now
    }

    /// What hears it, and doesn't hold it.
    pub fn ear(&self) -> Ear {
        Ear {
            held: Arc::downgrade(&self.held),
            bell: self.bell.clone(),
        }
    }
}

fn lock(held: &Mutex<Held>) -> MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn stopped(&self) -> Option<Event> {
        match self {
            Self::Paused | Self::Playing => None,
            Self::Ended => Some(Event::Ended),
            Self::Failed(why) => Some(Event::Failed(why.clone())),
        }
    }
}

/// Hears a [`Recording`], which ends as if this weren't there.
#[derive(Clone)]
pub struct Ear {
    held: Weak<Mutex<Held>>,
    bell: Bell,
}

impl fmt::Debug for Ear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ear").finish_non_exhaustive()
    }
}

/// Of the same one.
impl PartialEq for Ear {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.held, &other.held)
    }
}

impl Ear {
    /// Waits for the next that it tells: an end or a fault once, and else that it may stand otherwise. One waits at a time: a
    /// second takes the first one's place, which then waits for ever. So does who waits for one that is gone.
    pub async fn told(&self) -> Event {
        poll_fn(|context| self.bell.next(context.waker())).await;
        let told = self.held.upgrade().map(|held| {
            let mut held = lock(&held);
            let stopped = held.plays.now().state.stopped();
            let stopped = stopped.filter(|_| !held.is_told);
            held.is_told |= stopped.is_some();
            stopped.unwrap_or(Event::Moved)
        });
        match told {
            Some(told) => told,
            None => pending().await,
        }
    }
}

/// Whether there is something to look at that nobody has looked at yet, and who waits for that.
#[derive(Debug, Clone, Default)]
pub struct Bell(Arc<Mutex<(bool, Option<Waker>)>>);

impl Bell {
    /// Has who waits look, now or as soon as somebody waits. It asks nothing of the recording, and returns at once.
    pub fn ring(&self) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.0 = true;
        let waker = held.1.take();
        drop(held);
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn next(&self, waker: &Waker) -> Poll<()> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if std::mem::take(&mut held.0) {
            return Poll::Ready(());
        }
        held.1 = Some(waker.clone());
        Poll::Pending
    }
}
