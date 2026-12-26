//! [`Talk`]: this program's end of the socket, and how much it may send.

use std::fs::File;
use std::io::{self, Read as _};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use native_video::wire::{AHEAD, Asked, Credit, HEAD, Said, Why};

/// What is said and asked. Whoever started this program is gone when the socket closes, and then so is this.
pub struct Talk {
    socket: UnixStream,
    says: Mutex<()>,
    state: Mutex<State>,
    bell: Condvar,
}

struct State {
    /// The number of the last seek that was asked for.
    number: u32,
    credit: Credit,
    /// The seek that isn't begun yet. One that comes meanwhile takes its place.
    wish: Option<(u32, Duration)>,
    /// Whether it was said what the file has.
    is_ready: bool,
}

/// Ends this program at once, from any thread. Decoders may be at work on others, so nothing runs that a library left to be
/// done at the end, as it would by `std::process::exit` or after `main`: there is nothing here to be put in order.
#[expect(unsafe_code, reason = "the standard library has no such way out")]
pub fn leave() -> ! {
    // SAFETY: it takes a number and touches nothing of this program's.
    unsafe { libc::_exit(0) }
}

/// Which of the two is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Sound,
}

impl Talk {
    /// Takes this program's output for its socket, and leaves nothing in its place: what a library prints would be read as
    /// a message.
    pub fn take() -> io::Result<Arc<Self>> {
        let socket = rustix::io::fcntl_dupfd_cloexec(io::stdout(), 3)?;
        rustix::stdio::dup2_stdout(File::options().write(true).open("/dev/null")?)?;
        Ok(Arc::new(Self {
            socket: UnixStream::from(socket),
            says: Mutex::new(()),
            state: Mutex::new(State {
                number: 0,
                credit: AHEAD,
                wish: None,
                is_ready: false,
            }),
            bell: Condvar::new(),
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says this whole, from any thread.
    pub fn say(&self, said: &Said) {
        let _one = self.says.lock().unwrap_or_else(PoisonError::into_inner);
        if said.write(&mut &self.socket).is_err() {
            leave();
        }
    }

    /// Says why nothing goes on, and ends this program.
    pub fn fail(&self, why: Why) -> ! {
        self.say(&Said::Failed(why));
        leave()
    }

    /// Says what the file has. What it holds may follow from now on.
    pub fn ready(&self, said: &Said) {
        self.say(said);
        self.state().is_ready = true;
        self.bell.notify_all();
    }

    /// Waits until one of this kind may be sent for the seek of this number, and counts it. `false` once another was asked
    /// for.
    pub fn may(&self, kind: Kind, number: u32) -> bool {
        let is_waiting = |state: &mut State| {
            let credit = match kind {
                Kind::Picture => state.credit.pictures,
                Kind::Sound => state.credit.pieces,
            };
            state.number == number && (credit == 0 || !state.is_ready)
        };
        let waited = self.bell.wait_while(self.state(), is_waiting);
        let mut state = waited.unwrap_or_else(PoisonError::into_inner);
        if state.number != number {
            return false;
        }
        match kind {
            Kind::Picture => state.credit.pictures -= 1,
            Kind::Sound => state.credit.pieces -= 1,
        }
        true
    }

    /// The seek that is to be done.
    pub fn wish(&self) -> Option<(u32, Duration)> {
        self.state().wish.take()
    }

    /// Takes what is asked, until the socket closes, and calls this for each seek.
    pub fn listen(&self, wake: impl Fn()) -> ! {
        let mut bytes = [0; HEAD];
        while (&self.socket).read_exact(&mut bytes).is_ok() {
            let mut state = self.state();
            match Asked::of(&bytes) {
                Some(Asked::Seek(number, to)) => {
                    state.number = number;
                    state.credit = AHEAD;
                    state.wish = Some((number, to));
                    drop(state);
                    self.bell.notify_all();
                    wake();
                }
                Some(Asked::More(number, more)) => {
                    if number == state.number {
                        let credit = &mut state.credit;
                        credit.pictures = credit.pictures.saturating_add(more.pictures);
                        credit.pieces = credit.pieces.saturating_add(more.pieces);
                    }
                    drop(state);
                    self.bell.notify_all();
                }
                None => break,
            }
        }
        leave()
    }
}
