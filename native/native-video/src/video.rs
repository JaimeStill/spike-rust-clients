//! [`Video`]: what a person holds of one video, and the thread that takes what its helper says.

use std::fs::File;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use native_sound::{Fault, LONGEST, Player, Shape, Speaker, State as Heard, Watch};
use rustix::io::Errno;
use rustix::net::{SendFlags, send};

use crate::clock::Clock;
use crate::held::Held;
use crate::link::{Link, missing, missing_both, trouble};
use crate::track::Track;
use crate::wire::{self, Asked, Said};
use crate::{Helper, Now, Picture, Sound, State, Trouble};

/// A video that is open. It begins paused, with its first picture.
pub struct Video {
    shared: Arc<Shared>,
    /// What plays its sound, while that leads.
    player: Option<Player>,
    /// The same, while the sound server is away: the next play tries it again.
    resting: Option<Player>,
    /// Where it was tried again. Until more is heard than that, nothing says that there is sound.
    tried: Option<Duration>,
    /// What a person asked for last.
    is_playing: bool,
    volume: f32,
    length: Option<Duration>,
    picture: Picture,
    sound: Sound,
}

/// What says where the video is.
enum Leader {
    Sound(Watch),
    System(Clock),
}

/// What the video, its sound's thread and the one that reads the helper have between them. Nobody waits for anything while
/// it is locked.
pub struct Shared {
    inner: Mutex<Inner>,
    pub bell: Condvar,
    socket: UnixStream,
    wake: Box<dyn Fn() + Send + Sync>,
}

pub struct Inner {
    pub held: Held,
    leader: Leader,
    /// Why no more comes. The first reason counts.
    pub trouble: Option<Trouble>,
    /// Whether the system's clock leads, so that nothing of the player's counts any more.
    pub is_left: bool,
    is_closed: bool,
}

impl Inner {
    /// Brings the pictures to the place where the video is, and gives that place. Who looks calls it, and so does the thread
    /// that reads the helper: a window that isn't in view draws nothing, and neither the sound nor the place may wait for
    /// pictures that nobody takes.
    fn pass(&mut self, now: Instant) -> Duration {
        match &mut self.leader {
            Leader::Sound(watch) => {
                let place = watch.now().place;
                self.held.pass(place);
                place
            }
            Leader::System(clock) => {
                if let Some(end) = self.held.end() {
                    clock.end(end);
                }
                let place = clock.place(now);
                self.held.pass(place);
                // It runs from the moment that the picture is there.
                if self.held.lacks(place) {
                    clock.hold(now);
                } else {
                    clock.ready(now);
                }
                place
            }
        }
    }

    /// The system's clock, where that leads.
    fn clock(&mut self) -> Option<&mut Clock> {
        match &mut self.leader {
            Leader::Sound(_) => None,
            Leader::System(clock) => Some(clock),
        }
    }
}

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks the helper, in the order in which it was decided: so with the lock held, and without waiting.
    pub fn ask(&self, inner: &mut Inner, asked: Asked) {
        let bytes = asked.bytes();
        let flags = SendFlags::DONTWAIT | SendFlags::NOSIGNAL;
        match send(&self.socket, &bytes, flags) {
            Ok(count) if count == bytes.len() => {}
            // It has read nothing for thousands of questions.
            Ok(_) | Err(Errno::AGAIN) => {
                inner.trouble.get_or_insert(Trouble::TooSlow);
            }
            // It is gone, and may have said why: who reads it comes to that.
            Err(_) => {}
        }
    }

    /// Lets the helper send as much again as was taken.
    pub fn pay(&self, inner: &mut Inner) {
        if let Some(asked) = inner.held.owed() {
            self.ask(inner, asked);
        }
    }

    /// Takes what the helper says, until it has no more to say or it may not go on.
    fn take(&self, link: &mut Link) -> Trouble {
        loop {
            let awaits = || {
                // None that waits to be shown comes any later than this is asked, ten times a second.
                let mut inner = self.lock();
                inner.pass(Instant::now());
                self.pay(&mut inner);
                inner.held.awaits()
            };
            let said = match link.next(awaits) {
                Ok(Said::Failed(why)) => return trouble(why),
                Ok(said) => said,
                Err(trouble) => return trouble,
            };
            let mut inner = self.lock();
            let is_awaited = match inner.held.came(said) {
                Ok(is_awaited) => is_awaited,
                Err(trouble) => return trouble,
            };
            inner.pass(Instant::now());
            self.pay(&mut inner);
            if let Some(trouble) = inner.trouble.clone() {
                return trouble;
            }
            drop(inner);
            self.bell.notify_all();
            if is_awaited {
                (self.wake)();
            }
        }
    }
}

impl Video {
    /// Opens a file from its beginning, wherever its descriptor stands, by a helper of its own. It is to be open read-only: what
    /// the descriptor may do the helper may too, whatever the kernel holds it to otherwise.
    ///
    /// **It blocks, for up to 20 seconds, so a worker calls it** and never the thread that draws. It returns once it is known
    /// what the file has: mostly after some 100 milliseconds, and after [`SLOWEST`](crate::SLOWEST) at the most for each of
    /// the helper's first two words. The system's sound server is asked for nothing before the first play.
    ///
    /// `wake` is called, from other threads, when [`now`](Self::now) has something new that it couldn't say a time for. It
    /// must return at once, and may not ask the video itself.
    pub fn open(
        helper: &Helper,
        file: File,
        speaker: impl Speaker + 'static,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, Trouble> {
        let about = file.metadata().map_err(|_| Trouble::Unreadable)?;
        if !about.is_file() {
            return Err(Trouble::Unreadable);
        }
        if about.len() > LONGEST {
            return Err(Trouble::TooLong);
        }
        let (mut link, socket) = Link::start(helper, file)?;
        let (length, picture, sound) = match link.next(|| true)? {
            Said::Ready {
                length,
                picture,
                sound,
            } => (length, picture, sound),
            Said::Failed(why) => return Err(trouble(why)),
            _ => return Err(Trouble::Broken),
        };
        let has = (picture == wire::Track::Plays, sound == wire::Track::Plays);
        if has == (false, false) {
            return Err(match (picture, sound) {
                (wire::Track::Lacks(first), wire::Track::Lacks(sound)) => {
                    Trouble::NoDecoder(missing_both(first, Some(sound)))
                }
                (wire::Track::Lacks(lack), _) | (_, wire::Track::Lacks(lack)) => {
                    Trouble::NoDecoder(missing(lack))
                }
                _ => Trouble::UnknownKind,
            });
        }
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                held: Held::new(has.0, has.1),
                leader: Leader::System(Clock::new(Duration::ZERO, false, Instant::now())),
                trouble: None,
                is_left: false,
                is_closed: false,
            }),
            bell: Condvar::new(),
            socket,
            wake: Box::new(wake),
        });
        let mut video = Self {
            shared: Arc::clone(&shared),
            player: None,
            resting: None,
            tried: None,
            is_playing: false,
            volume: 1.0,
            length,
            picture: match picture {
                wire::Track::Plays => Picture::Plays,
                wire::Track::None => Picture::None,
                wire::Track::Lacks(lack) => Picture::NoDecoder(missing(lack)),
            },
            sound: match sound {
                wire::Track::Plays => Sound::Plays,
                wire::Track::None => Sound::None,
                wire::Track::Lacks(lack) => Sound::NoDecoder(missing(lack)),
            },
        };
        let reads = move || {
            let why = shared.take(&mut link);
            drop(link);
            let mut inner = shared.lock();
            inner.trouble.get_or_insert(why);
            let is_closed = inner.is_closed;
            drop(inner);
            shared.bell.notify_all();
            if !is_closed {
                (shared.wake)();
            }
        };
        let thread = thread::Builder::new().name("native-video".to_owned());
        thread.spawn(reads).map_err(|_| Trouble::NoRoom)?;
        if has.1 {
            match video.player(speaker) {
                Ok(player) => {
                    video.shared.lock().leader = Leader::Sound(player.watch());
                    video.player = Some(player);
                }
                Err(fault) => video.leave(Duration::ZERO, fault),
            }
        }
        Ok(video)
    }

    fn player(&self, speaker: impl Speaker + 'static) -> Result<Player, Fault> {
        let track = Track {
            shared: Arc::clone(&self.shared),
            shape: Shape::new(wire::RATE, 2).ok_or(Fault::Shape)?,
            length: self.length,
            asked: 0,
        };
        let wakes = Arc::clone(&self.shared);
        Player::new(track, speaker, move |_| (wakes.wake)())
    }

    /// Goes on from there without sound, by the system's clock.
    fn leave(&mut self, place: Duration, fault: Fault) {
        self.sound = Sound::Silent(fault);
        let mut inner = self.shared.lock();
        inner.is_left = true;
        inner.held.mute();
        // A seek that the player hadn't come to yet would be lost, so it is done anew.
        let asked = inner.held.seek(place);
        self.shared.ask(&mut inner, asked);
        inner.leader = Leader::System(Clock::new(place, self.is_playing, Instant::now()));
        drop(inner);
        self.tried = None;
        self.resting = self.player.take().filter(|_| fault.is_passing());
    }

    /// The sound leads again, from the place where the pictures are, if its server is back. Else it is left once more.
    /// Until the server answers the picture stands: the speaker's own opening bounds that, 3 seconds in all to be let in by a
    /// server that hangs (`PATIENCE` in `native-sound`), and one that lets it in and says nothing more is given up after as
    /// long.
    fn return_to(&mut self, player: Player) {
        let now = Instant::now();
        let mut inner = self.shared.lock();
        let place = match inner.clock() {
            Some(clock) if !clock.is_ended(now) => clock.place(now),
            _ => Duration::ZERO,
        };
        inner.is_left = false;
        inner.held.unmute();
        player.volume(self.volume);
        player.seek(place);
        player.play();
        inner.leader = Leader::Sound(player.watch());
        drop(inner);
        self.tried = Some(place);
        self.player = Some(player);
    }

    /// Plays on from the place, or from the beginning after the end. It tries a sound server again that was away.
    pub fn play(&mut self) {
        if self.shared.lock().trouble.is_some() {
            return;
        }
        self.is_playing = true;
        if let Some(player) = &self.player {
            player.play();
            return;
        }
        if let Some(player) = self.resting.take() {
            self.return_to(player);
            return;
        }
        let now = Instant::now();
        let is_ended = |inner: &mut Inner| inner.clock().is_some_and(|it| it.is_ended(now));
        if is_ended(&mut self.shared.lock()) {
            self.seek(Duration::ZERO);
        }
        if let Some(clock) = self.shared.lock().clock() {
            clock.play(true, now);
        }
    }

    /// Stops here.
    pub fn pause(&mut self) {
        self.is_playing = false;
        if let Some(player) = &self.player {
            player.pause();
        } else if let Some(clock) = self.shared.lock().clock() {
            clock.play(false, Instant::now());
        }
    }

    /// Goes to a place, playing or paused as it was; past the end is the end.
    pub fn seek(&mut self, to: Duration) {
        if let Some(player) = &self.player {
            player.seek(to);
            return;
        }
        let to = self.length.map_or(to, |length| to.min(length));
        let mut inner = self.shared.lock();
        if let Some(clock) = inner.clock() {
            clock.seek(to, Instant::now());
        }
        let asked = inner.held.seek(to);
        self.shared.ask(&mut inner, asked);
    }

    /// How loud, from 0 to 1.
    pub fn volume(&mut self, volume: f32) {
        self.volume = if volume.is_nan() {
            0.0
        } else {
            volume.clamp(0.0, 1.0)
        };
        if let Some(player) = &self.player {
            player.volume(self.volume);
        }
    }

    /// What there is to see now, for whoever draws it or tells of its end. It takes the picture that is due, and that stays what
    /// is seen until the next is.
    pub fn now(&mut self) -> Now {
        let heard = self.player.as_ref().map(Player::now);
        // Looked at after the player, which says that it is broken where this is why.
        let trouble = self.shared.lock().trouble.clone();
        if let (Some(heard), None) = (&heard, &trouble)
            && let Heard::Failed(fault) = heard.state
        {
            self.leave(heard.place, fault);
        }
        if let Some(heard) = &heard
            && self.tried.is_some_and(|from| heard.place > from)
        {
            self.tried = None;
            self.sound = Sound::Plays;
        }
        let now = Instant::now();
        let mut inner = self.shared.lock();
        if trouble.is_some() {
            // Its player broke with it and takes no seek any more, and a person still chooses where to go on from.
            if let Some(heard) = &heard {
                inner.leader = Leader::System(Clock::new(heard.place, false, now));
                self.player = None;
            } else if let Some(clock) = inner.clock() {
                clock.play(false, now);
            }
        }
        let place = inner.pass(now);
        // The player tells of its own end.
        let mut end = None;
        let (mut state, mut is_waiting) = if let Some(clock) = inner.clock() {
            let state = if clock.is_ended(now) {
                clock.play(false, now);
                State::Ended
            } else if clock.is_playing() {
                State::Playing
            } else {
                State::Paused
            };
            let is_waiting = clock.is_waiting(now);
            end = inner.held.end();
            self.length = end.or(self.length);
            (state, is_waiting)
        } else if let Some(heard) = heard {
            self.length = heard.length;
            let state = match heard.state {
                Heard::Playing => State::Playing,
                Heard::Ended => State::Ended,
                Heard::Paused | Heard::Failed(_) => State::Paused,
            };
            (state, heard.is_waiting)
        } else {
            (State::Paused, false)
        };
        let due = inner.held.due();
        self.shared.pay(&mut inner);
        drop(inner);
        if state == State::Ended {
            self.is_playing = false;
        }
        let next = (state == State::Playing).then(|| {
            let next = due.next.or(end)?;
            Some(next.saturating_sub(place))
        });
        if let Some(trouble) = trouble {
            is_waiting = false;
            state = State::Failed(trouble);
        }
        Now {
            state,
            place,
            length: self.length,
            volume: self.volume,
            is_waiting,
            frame: due.frame,
            next: next.flatten(),
            picture: self.picture.clone(),
            sound: self.sound.clone(),
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        self.shared.lock().is_closed = true;
        // The thread that reads the helper wakes by this, and ends it.
        _ = self.shared.socket.shutdown(Shutdown::Both);
        self.shared.bell.notify_all();
    }
}
