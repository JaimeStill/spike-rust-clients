//! A sound that plays, as one view of it has it.
//!
//! What decodes and plays it is `native-sound`'s ([its page](native_sound) says what it plays, and its limits). Here is what
//! of the service's is one, and [`Sound`], the hold of it that a state keeps: a sound plays for no longer than somebody
//! holds it.

use std::fmt;
use std::future::poll_fn;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Waker};
use std::time::Duration;

use native_http::runtime::Bench;
use native_sound::{Decoder, Ear, Output, Player, Shape};

use super::Preview;
use crate::error::Error;

/// How a sound stands, what it tells of its own accord, why it can't be played, and what it is heard by.
pub use native_sound::{Event, Fault, LONGEST, Now, Speaker, State};

/// What plays sounds, on a bench of its own, so that a file that takes long to open holds up no picture and no text.
#[derive(Clone)]
pub struct Sounds {
    speaker: Arc<dyn Fn() -> Box<dyn Speaker> + Send + Sync>,
    bench: Bench,
}

impl fmt::Debug for Sounds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sounds").finish_non_exhaustive()
    }
}

impl Sounds {
    /// Each by a speaker of its own.
    pub fn new<S: Speaker + 'static>(speaker: impl Fn() -> S + Send + Sync + 'static) -> Self {
        Self {
            speaker: Arc::new(move || Box::new(speaker())),
            bench: Bench::default(),
        }
    }

    /// The sound in the file, paused at its beginning. What may do better another time is an error, which a person may ask for
    /// again.
    pub(super) async fn open(&self, path: PathBuf) -> Result<Preview, Error> {
        let speaker = (self.speaker)();
        let opened = self.bench.run(move |_| {
            let sound = Decoder::at(&path);
            Ok(sound.and_then(|it| Sound::new(it, Own(speaker))))
        });
        match opened.await? {
            Ok(sound) => Ok(Preview::Sound(sound)),
            Err(why) if may_pass(why) => Err(Error::Unplayed(why)),
            Err(why) => Ok(Preview::Unshown(Some(why.to_string()))),
        }
    }
}

/// Whether the same file may open another time.
pub(crate) fn may_pass(why: Fault) -> bool {
    match why {
        Fault::TooSlow | Fault::Stuck | Fault::Broken | Fault::Unreadable(_) => true,
        Fault::NoServer | Fault::ServerGone | Fault::Refused => true,
        Fault::TooLong
        | Fault::UnknownKind
        | Fault::NoSound
        | Fault::Codec(_)
        | Fault::Shape
        | Fault::Damaged => false,
    }
}

/// Why nothing of this media type and length plays, where that is known before any of it is fetched.
pub(super) fn refused(media_type: &str, length: u64) -> Option<Fault> {
    let essence = media_type.split(';').next().unwrap_or_default().trim();
    let is_aac = ["audio/aac", "audio/aacp", "audio/x-aac"]
        .iter()
        .any(|aac| essence.eq_ignore_ascii_case(aac));
    if is_aac {
        Some(Fault::Codec(Some("AAC")))
    } else {
        (length > LONGEST).then_some(Fault::TooLong)
    }
}

/// One that is a speaker by being held.
struct Own(Box<dyn Speaker>);

impl Speaker for Own {
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
        self.0.open(shape, ear)
    }
}

/// A sound that is open. Each copy holds the same one, and it ends as the last of them goes.
///
/// It is the one that knows whether it plays and where it is: each command returns at once, and [`now`](Self::now) shows it
/// from then on.
#[derive(Debug, Clone)]
pub struct Sound {
    player: Arc<Player>,
    news: Arc<News>,
}

/// The same one.
impl PartialEq for Sound {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.player, &other.player)
    }
}

impl Sound {
    /// The one in this source, heard by this speaker.
    pub fn new(
        source: impl native_sound::Source + 'static,
        speaker: impl Speaker + 'static,
    ) -> Result<Self, Fault> {
        let news = Arc::<News>::default();
        let told = Arc::clone(&news);
        let player = Player::new(source, speaker, move |event| told.tell(event))?;
        Ok(Self {
            player: Arc::new(player),
            news,
        })
    }

    /// Goes on: from its place, from the beginning after its end, and once more where [`Fault::is_passing`].
    pub fn play(&self) {
        self.player.play();
    }

    /// Stops where it is.
    pub fn pause(&self) {
        self.player.pause();
    }

    /// Goes to this place, playing or paused as it is.
    pub fn seek(&self, to: Duration) {
        self.player.seek(to);
    }

    /// How loud it is, from 0 to 1.
    pub fn volume(&self, volume: f32) {
        self.player.volume(volume);
    }

    /// How it stands. While it plays the place moves on, so that is asked for each frame.
    pub fn now(&self) -> Now {
        self.player.now()
    }

    /// Waits for the next that it tells: that it was heard to its end, or stopped by a fault. One waits at a time.
    pub async fn told(&self) -> Event {
        poll_fn(|context| self.news.next(context.waker())).await
    }
}

/// The last that a sound told and nobody took, and who waits for one.
#[derive(Debug, Default)]
struct News(Mutex<(Option<Event>, Option<Waker>)>);

impl News {
    fn tell(&self, event: Event) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.0 = Some(event);
        let waker = held.1.take();
        drop(held);
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn next(&self, waker: &Waker) -> Poll<Event> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(event) = held.0.take() {
            return Poll::Ready(event);
        }
        held.1 = Some(waker.clone());
        Poll::Pending
    }
}
