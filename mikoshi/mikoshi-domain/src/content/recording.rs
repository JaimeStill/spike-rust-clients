//! A recording that plays, a sound or a video, as one view of it has it.
//!
//! What decodes and plays it is `native-sound`'s and `native-video`'s, whose pages say what each plays, and its limits. Here
//! is what of the service's is one, the client's own words for how it stands and why not, and [`Recording`], the hold of it
//! that a state keeps: it plays for no longer than somebody holds it.
//!
//! **Its limit in time:** files are opened, and the system is asked what it decodes, one after the other on one bench. So a video
//! may wait behind a helper that hangs, for up to 20 seconds, and then take as long itself before its fault is told. Nobody waits
//! on the thread that draws, and a page waits for an ask no longer than a second before it offers Play.

use std::borrow::Cow;
use std::fmt;
use std::fs::File;
use std::future::{pending, poll_fn};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::{Poll, Waker};
use std::time::Duration;

use native_http::runtime::{Bench, pause};
use native_sound::{Decoder, Envelope, Fault, Output, Player, Shape, Speaker};
use native_video::{Answer, Frame, Helper, Missing, Outlook, Picture, Video};

use super::{Asked, Preview};
use crate::error::Error;
use crate::items::size_in_words;

/// The largest file that is played, in bytes.
pub use native_sound::LONGEST;
/// What `native-sound` says of how far a sound's envelope is, for who names no other crate for it.
pub use native_sound::{Known, Progress};
/// What `native-video` says of videos, for who names no other crate for it.
pub mod video {
    pub use native_video::{Colours, Frame, Helper, Matrix, Missing, Trouble, Turn};
}

/// How long nobody is told whether something plays here because the system hasn't said. After that a person may try.
const ASKED_FOR: Duration = Duration::from_secs(1);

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
    /// Whether it plays in name alone, since nothing comes of it.
    pub is_waiting: bool,
    /// Its pictures, where it has some that are shown.
    pub film: Option<Film>,
    /// What of it doesn't play, its sound or its pictures, though the other does.
    pub lacks: Option<Trouble>,
}

/// The pictures of a video as they stand now.
#[derive(Debug, Clone, PartialEq)]
pub struct Film {
    /// The one for this place. It stays until the next.
    pub frame: Option<Arc<Frame>>,
    /// How long until the next is due, where that is known. Else the recording tells that it moved.
    pub next: Option<Duration>,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Helps {
    /// To press Play once more: it is still open.
    Play,
    /// To open the same file another time.
    Opening,
    /// To install what the system lacks, which is in these packages, or in none that we know.
    Installing(Vec<&'static str>),
    /// Nothing here.
    Nothing,
}

impl Trouble {
    /// It, where these packages are to be installed.
    #[must_use]
    pub fn taking(self, packages: Vec<&'static str>) -> Self {
        let helps = Helps::Installing(packages);
        Self { helps, ..self }
    }

    /// Whether the same recording may play another time.
    pub fn may_pass(&self) -> bool {
        self.helps != Helps::Nothing
    }

    /// What shows of a recording that has this: an error, where it may do better another time.
    pub(super) fn shown(self) -> Result<Preview, Error> {
        if self.may_pass() {
            Err(Error::Unplayed(self))
        } else {
            Ok(Preview::Unshown(Some(self.to_string())))
        }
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

impl From<native_video::Trouble> for Trouble {
    fn from(trouble: native_video::Trouble) -> Self {
        use native_video::Trouble as Why;
        let (said, helps): (Cow<'static, str>, _) = match trouble {
            Why::NotHere => (
                "Mikoshi doesn't play videos on this system".into(),
                Helps::Nothing,
            ),
            Why::NotFound => {
                let why = "Mikoshi didn't find the plugins of this system's GStreamer";
                (why.into(), Helps::Nothing)
            }
            Why::NoLibrary { package } => (
                "it takes GStreamer, which this system lacks".into(),
                Helps::Installing(package.into_iter().collect()),
            ),
            Why::NoDecoder(missing) => return missing.into(),
            Why::NotPlayed => (
                "Mikoshi doesn't play videos of this kind".into(),
                Helps::Nothing,
            ),
            Why::Unconfined => {
                let why = "Mikoshi can't open videos safely on this system";
                (why.into(), Helps::Nothing)
            }
            Why::Unreadable => ("the file can't be read".into(), Helps::Opening),
            Why::TooLong => return Fault::TooLong.into(),
            Why::TooLarge => {
                let why = "its picture is larger than those that are shown";
                (why.into(), Helps::Nothing)
            }
            Why::UnknownKind => return Fault::UnknownKind.into(),
            Why::Damaged => return Fault::Damaged.into(),
            Why::TooSlow => return Fault::TooSlow.into(),
            Why::Lost => (
                "the program that reads the file ended".into(),
                Helps::Opening,
            ),
            Why::Broken => (
                "the program that reads the file failed".into(),
                Helps::Nothing,
            ),
            Why::NoRoom => ("the system has no room for it".into(), Helps::Opening),
        };
        Self { said, helps }
    }
}

impl From<Missing> for Trouble {
    fn from(missing: Missing) -> Self {
        Self {
            said: format!("this system has no {}", missing.name).into(),
            helps: Helps::Installing(missing.packages),
        }
    }
}

/// What plays recordings, on a bench of its own, so that a file that takes long to open holds up no picture and no text.
#[derive(Clone)]
pub struct Recordings {
    speaker: Arc<dyn Fn() -> Box<dyn Speaker> + Send + Sync>,
    bench: Bench,
    helper: Option<Helper>,
    /// What this system decodes, or why nothing, as it was last asked.
    answer: Arc<Mutex<Option<Answer>>>,
}

impl fmt::Debug for Recordings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recordings").finish_non_exhaustive()
    }
}

impl Recordings {
    /// Sounds, each by a speaker of its own.
    pub fn new<S: Speaker + 'static>(speaker: impl Fn() -> S + Send + Sync + 'static) -> Self {
        Self {
            speaker: Arc::new(move || Box::new(speaker())),
            bench: Bench::default(),
            helper: None,
            answer: Arc::default(),
        }
    }

    /// Videos too, and sounds in AAC, by this.
    #[must_use]
    pub fn watched_by(self, helper: Helper) -> Self {
        let helper = Some(helper);
        Self { helper, ..self }
    }

    /// What is to be expected of a file, by its media type and its length, before any of it is fetched: why it doesn't play, or
    /// what speaks against it though it may. What the system lacks is asked for once, and again where a person wants to play what
    /// was refused, since they may have installed it.
    pub(super) async fn outlook(
        &self,
        file: &Typed<'_>,
        asked: Asked,
    ) -> Result<Option<Trouble>, Trouble> {
        if file.length > LONGEST {
            return Err(Fault::TooLong.into());
        }
        let holds = Holds::of(file);
        if holds == Holds::Sound {
            return Ok(None);
        }
        let known = lock(&self.answer).clone();
        let known = known.map(|answer| judged(&answer, file, holds));
        match known {
            Some(told) if asked == Asked::ByNobody || told == Ok(None) => told,
            _ => judged(&self.asked().await, file, holds),
        }
    }

    /// What this system decodes, asked for off the thread that draws. An answer is kept for the next, though it come after this
    /// has gone on without it.
    async fn asked(&self) -> Answer {
        let Some(helper) = self.helper.clone() else {
            return Answer::Never(native_video::Trouble::NotHere);
        };
        let kept = Arc::clone(&self.answer);
        let asks = self.bench.run(move |_| {
            let answer = helper.asks();
            if !matches!(answer, Answer::Unsaid(_)) {
                *lock(&kept) = Some(answer.clone());
            }
            Ok(answer)
        });
        match within(ASKED_FOR, asks).await {
            Some(Ok(answer)) => answer,
            Some(Err(_)) | None => Answer::Unsaid(native_video::Trouble::TooSlow),
        }
    }

    /// The one in the file, paused at its beginning. What may do better another time is an error, which a person may ask for
    /// again.
    pub(super) async fn open(&self, path: PathBuf, is_video: bool) -> Result<Preview, Error> {
        let (speaker, helper) = (Own((self.speaker)()), self.helper.clone());
        let opened = self.bench.run(move |_| {
            let own = path.clone();
            let sound = Decoder::at(&path);
            // A sound in AAC is a video without a picture.
            let is_watched = is_video || sound.as_ref().is_err_and(|it| it.is_aac());
            Ok(match (helper.filter(|_| is_watched), sound) {
                (Some(helper), sound) => match Recording::of_video(&helper, &path, speaker) {
                    Err(why) if why == native_video::Trouble::NotHere.into() => {
                        Err(sound.err().map_or(why, Trouble::from))
                    }
                    opened => opened,
                },
                (None, sound) => sound
                    .map_err(Trouble::from)
                    .and_then(|it| Recording::of_sound(it, speaker))
                    // It is read beside the sound, on a thread of its own, so this waits for none of it.
                    .map(|it| {
                        if is_video {
                            it
                        } else {
                            it.drawn_by(Envelope::read(move || Decoder::at(&own)))
                        }
                    }),
            })
        });
        match opened.await? {
            Ok(recording) => Ok(Preview::Recording(recording)),
            Err(why) => why.shown(),
        }
    }
}

/// What is known of a file before any of it is fetched.
pub(super) struct Typed<'a> {
    pub media_type: &'a str,
    pub length: u64,
    pub is_video: bool,
}

/// What may be in a file of its type, by what plays that.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// What `native-sound` plays, or knows for itself that it doesn't.
    Sound,
    Video,
    /// A sound in AAC, which the helper of videos plays.
    Aac,
    /// Mostly that.
    MayBeAac,
}

impl Holds {
    fn of(file: &Typed<'_>) -> Self {
        let essence = file.media_type.split(';').next().unwrap_or_default().trim();
        let is_one_of = |types: &[&str]| types.iter().any(|it| essence.eq_ignore_ascii_case(it));
        if file.is_video {
            Self::Video
        } else if is_one_of(&["audio/aac", "audio/aacp", "audio/x-aac"]) {
            Self::Aac
        } else if is_one_of(&["audio/mp4", "audio/x-m4a", "audio/m4a"]) {
            Self::MayBeAac
        } else {
            Self::Sound
        }
    }
}

/// What is to be expected of such a file by this answer. An ask that went wrong says nothing against it, and what most of its
/// kind hold is no word on this one.
fn judged(answer: &Answer, file: &Typed<'_>, holds: Holds) -> Result<Option<Trouble>, Trouble> {
    use native_video::Trouble as Why;
    let (why, may_play) = match answer {
        Answer::Plays(kinds) => match kinds.of(file.media_type) {
            Outlook::Likely => return Ok(None),
            Outlook::Unlikely(missing) => (Why::NoDecoder(missing), true),
            Outlook::Never(why) => (why, false),
        },
        Answer::Never(why) => (why.clone(), false),
        Answer::Unsaid(_) => return Ok(None),
    };
    let why = match why {
        // No video, so nothing is said of those.
        Why::NotHere | Why::Unconfined if !file.is_video => Fault::AAC.into(),
        // All that such a file takes, so that nobody installs one to be told of the next.
        why @ Why::NoLibrary { .. } => {
            Trouble::from(why).taking(native_video::packages::here(file.media_type))
        }
        why => why.into(),
    };
    // What isn't in AAC there `native-sound` plays.
    if may_play || holds == Holds::MayBeAac {
        Ok(Some(why))
    } else {
        Err(why)
    }
}

/// What comes of it in this time.
async fn within<T>(time: Duration, work: impl Future<Output = T>) -> Option<T> {
    let (mut work, mut over) = (pin!(work), pin!(pause(time)));
    poll_fn(|context| {
        if let Poll::Ready(done) = work.as_mut().poll(context) {
            return Poll::Ready(Some(done));
        }
        over.as_mut().poll(context).map(|()| None)
    })
    .await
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
            film: None,
            lacks: None,
        }
    }
}

impl Plays for Video {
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
                native_video::State::Paused => State::Paused,
                native_video::State::Playing => State::Playing,
                native_video::State::Ended => State::Ended,
                native_video::State::Failed(why) => State::Failed(why.into()),
            },
            place: now.place,
            length: now.length,
            volume: now.volume,
            is_waiting: now.is_waiting,
            film: (now.picture == Picture::Plays).then_some(Film {
                frame: now.frame,
                next: now.next,
            }),
            lacks: match (now.picture, now.sound) {
                (Picture::NoDecoder(missing), _) | (_, native_video::Sound::NoDecoder(missing)) => {
                    Some(missing.into())
                }
                (_, native_video::Sound::Silent(fault)) => Some(fault.into()),
                _ => None,
            },
        }
    }
}

/// What tells how loud a sound is all along, for whoever draws it: its envelope, or what a test stands in for that. Neither of
/// these waits for anything.
pub trait Drawn: Send + Sync {
    /// How far it is known.
    fn known(&self) -> Known;
    /// The loudest of each of so many stretches side by side, each this long, the first from this place on: from 0 to 1, and
    /// `None` where it isn't known.
    fn loudest(&self, from: Duration, each: Duration, count: usize) -> Vec<Option<f32>>;
}

impl Drawn for Envelope {
    fn known(&self) -> Known {
        Self::known(self)
    }

    fn loudest(&self, from: Duration, each: Duration, count: usize) -> Vec<Option<f32>> {
        Self::loudest(self, from, each, count)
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
    /// How loud it is all along, where something reads that. It ends with the last copy, as the sound does.
    drawn: Option<Arc<dyn Drawn>>,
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
            drawn: None,
        })
    }

    /// One that is made up of how it stands, with nothing behind it.
    #[cfg(feature = "testing")]
    pub fn made(made: super::made::Made) -> Self {
        let bell = Bell::default();
        let held = Held {
            plays: Box::new(made),
            is_told: false,
        };
        Self {
            held: Arc::new(Mutex::new(held)),
            bell,
            drawn: None,
        }
    }

    /// It, whose loudness this tells.
    #[must_use]
    pub fn drawn_by(self, drawn: impl Drawn + 'static) -> Self {
        let drawn: Option<Arc<dyn Drawn>> = Some(Arc::new(drawn));
        Self { drawn, ..self }
    }

    /// What tells how loud it is all along. `None` for a video, and for a sound in AAC (issue 414).
    pub fn drawn(&self) -> Option<&dyn Drawn> {
        self.drawn.as_deref()
    }

    /// The sound in this source, heard by this speaker.
    pub fn of_sound(
        source: impl native_sound::Source + 'static,
        speaker: impl Speaker + 'static,
    ) -> Result<Self, Trouble> {
        Self::new(|bell| Ok(Player::new(source, speaker, move |_| bell.ring())?))
    }

    /// The video in the file at `path`, or what else that reads, heard by this speaker. This blocks its thread, as
    /// [`Video::open`] does.
    fn of_video(
        helper: &Helper,
        path: &Path,
        speaker: impl Speaker + 'static,
    ) -> Result<Self, Trouble> {
        let file = File::open(path).map_err(|_| native_video::Trouble::Unreadable)?;
        Self::new(|bell| Ok(Video::open(helper, file, speaker, move || bell.ring())?))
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

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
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
