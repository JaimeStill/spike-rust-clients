//! [`Video`]: what a person holds of one video, and the thread that takes what its helper says.

use std::fs::File;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use native_sound::{Fault, LONGEST, Player, Shape, Speaker, State as Heard};
use rustix::io::Errno;
use rustix::net::{SendFlags, send};

use crate::clock::Clock;
use crate::held::Held;
use crate::link::Link;
use crate::track::Track;
use crate::wire::{self, Asked, Lack, Said, VERSION, Why};
use crate::{Helper, Missing, Now, Picture, Sound, State, Trouble, packages};

/// A video that is open. It begins paused, with its first picture.
pub struct Video {
    shared: Arc<Shared>,
    leader: Leader,
    /// What a person asked for last.
    is_playing: bool,
    volume: f32,
    length: Option<Duration>,
    picture: Picture,
    sound: Sound,
}

/// What says where the video is.
enum Leader {
    Sound(Player),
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
    /// Why no more comes. The first reason counts.
    pub trouble: Option<Trouble>,
    /// Whether the system's clock leads, so that nothing of the player's counts any more.
    pub is_left: bool,
    is_closed: bool,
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
            let said = match link.next(|| self.lock().held.awaits()) {
                Ok(Said::Failed(why)) => return trouble(why),
                Ok(said) => said,
                Err(trouble) => return trouble,
            };
            let mut inner = self.lock();
            let is_awaited = match inner.held.came(said) {
                Ok(is_awaited) => is_awaited,
                Err(trouble) => return trouble,
            };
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

fn missing(lack: Lack) -> Missing {
    let package = packages::decoder(&packages::release(), &lack.kind);
    Missing {
        package,
        kind: lack.kind,
        name: lack.name,
    }
}

fn trouble(why: Why) -> Trouble {
    match why {
        Why::Unconfined => Trouble::Unconfined,
        Why::NoPlugins => Trouble::NoLibrary {
            package: packages::library(&packages::release()),
        },
        Why::UnknownKind => Trouble::UnknownKind,
        Why::Damaged => Trouble::Damaged,
        Why::TooLarge => Trouble::TooLarge,
        Why::NoDecoder(lack) => Trouble::NoDecoder(missing(lack)),
    }
}

impl Video {
    /// Opens a file from its beginning, wherever its descriptor stands, by a helper of its own. It is to be open read-only: what
    /// the descriptor may do the helper may too, whatever the kernel holds it to otherwise. This blocks its thread until
    /// it is known what the file has: some 100 milliseconds, and [`SLOWEST`](crate::SLOWEST) at the most for each of the
    /// helper's first two words. The system's sound server is asked for nothing before the first play.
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
        match link.next(|| true) {
            Ok(Said::Hello(VERSION)) => {}
            Ok(_) | Err(Trouble::Broken) => return Err(Trouble::NotHere),
            Err(Trouble::Lost) => return Err(link.unsaid()),
            Err(trouble) => return Err(trouble),
        }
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
                (wire::Track::Lacks(lack), _) | (_, wire::Track::Lacks(lack)) => {
                    Trouble::NoDecoder(missing(lack))
                }
                _ => Trouble::UnknownKind,
            });
        }
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                held: Held::new(has.0, has.1),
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
            leader: Leader::System(Clock::new(Duration::ZERO, false, Instant::now())),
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
                Ok(player) => video.leader = Leader::Sound(player),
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
        let number = inner.held.number().wrapping_add(1);
        let asked = inner.held.seek(number, place);
        self.shared.ask(&mut inner, asked);
        drop(inner);
        self.leader = Leader::System(Clock::new(place, self.is_playing, Instant::now()));
    }

    /// Plays on from the place, or from the beginning after the end.
    pub fn play(&mut self) {
        self.is_playing = true;
        let now = Instant::now();
        let is_ended = match &mut self.leader {
            Leader::Sound(player) => {
                player.play();
                return;
            }
            Leader::System(clock) => clock.is_ended(now),
        };
        if is_ended {
            self.seek(Duration::ZERO);
        }
        if let Leader::System(clock) = &mut self.leader {
            clock.play(true, now);
        }
    }

    /// Stops here.
    pub fn pause(&mut self) {
        self.is_playing = false;
        match &mut self.leader {
            Leader::Sound(player) => player.pause(),
            Leader::System(clock) => clock.play(false, Instant::now()),
        }
    }

    /// Goes to a place, playing or paused as it was; past the end is the end.
    pub fn seek(&mut self, to: Duration) {
        match &mut self.leader {
            Leader::Sound(player) => player.seek(to),
            Leader::System(clock) => {
                let to = self.length.map_or(to, |length| to.min(length));
                clock.seek(to, Instant::now());
                let mut inner = self.shared.lock();
                let number = inner.held.number().wrapping_add(1);
                let asked = inner.held.seek(number, to);
                self.shared.ask(&mut inner, asked);
            }
        }
    }

    /// How loud, from 0 to 1.
    pub fn volume(&mut self, volume: f32) {
        self.volume = if volume.is_nan() {
            0.0
        } else {
            volume.clamp(0.0, 1.0)
        };
        if let Leader::Sound(player) = &self.leader {
            player.volume(self.volume);
        }
    }

    /// What there is to see now. It takes the picture that is due, so it is asked by one place alone.
    pub fn now(&mut self) -> Now {
        let heard = match &self.leader {
            Leader::Sound(player) => Some(player.now()),
            Leader::System(_) => None,
        };
        // Looked at after the player, which says that it is broken where this is why.
        let trouble = self.shared.lock().trouble.clone();
        if let (Some(heard), None) = (&heard, &trouble)
            && let Heard::Failed(fault) = heard.state
        {
            self.leave(heard.place, fault);
        }
        let now = Instant::now();
        let mut inner = self.shared.lock();
        let mut is_waiting = false;
        let (place, mut state) = match (&mut self.leader, heard) {
            (Leader::Sound(_), Some(heard)) => {
                self.length = heard.length;
                is_waiting = heard.is_waiting;
                let state = match heard.state {
                    Heard::Playing => State::Playing,
                    Heard::Ended => State::Ended,
                    Heard::Paused | Heard::Failed(_) => State::Paused,
                };
                (heard.place, state)
            }
            (Leader::System(clock), _) => {
                if let Some(end) = inner.held.end() {
                    clock.end(end);
                    self.length = Some(end);
                }
                let state = if clock.is_ended(now) {
                    clock.play(false, now);
                    State::Ended
                } else if clock.is_playing() {
                    State::Playing
                } else {
                    State::Paused
                };
                (clock.place(now), state)
            }
            // The leader was a player when it was asked, or is one no more.
            (Leader::Sound(_), None) => (Duration::ZERO, State::Paused),
        };
        let due = inner.held.due(place);
        self.shared.pay(&mut inner);
        let end = match &mut self.leader {
            Leader::System(clock) => {
                // It runs from the moment that the picture is given out.
                if inner.held.lacks(place) {
                    clock.hold(now);
                } else {
                    clock.ready(now);
                }
                is_waiting = clock.is_waiting(now);
                inner.held.end()
            }
            // The player tells of its own end.
            Leader::Sound(_) => None,
        };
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
