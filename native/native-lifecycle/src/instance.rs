//! One copy of the program for each person: a second launch hands over to the one running, so that two copies never
//! write the same files. It is the only way two copies speak.
//!
//! **Owns** the claim: a lock on `instance.lock` in the folder that the root names, by the standard library's file
//! lock, so it holds on every system the library locks files on. It is held until the process ends, and the system
//! lets go of it then: whatever of the program still writes as it closes, no other copy runs beside it. Beside the lock,
//! where the system has local sockets (Unix), `instance.sock` carries the handover. Only the holder of the lock binds
//! the socket, so a stale one is removed safely, and two launches at once can't both run.
//!
//! A launch that finds the lock held asks the running copy to come to the front, and has handed over only when it
//! answers. It passes on its activation token, which the launcher gave it in `XDG_ACTIVATION_TOKEN`
//! (freedesktop's startup notification), since on Wayland only a token the compositor issued for a launch lets
//! another window take the focus (xdg-activation); a launch without one asks for the person's attention instead. A
//! copy answers only while it can come to the front: one still starting, or closing, doesn't, and the launch waits for
//! it to answer or to end, up to its patience. A copy that never answers is [`Failure::Unanswered`], and the launch
//! ends without running. Without a socket, it waits for the lock.
//!
//! A claim that can't be made at all (a folder that can't be written, a file system that doesn't lock) is input,
//! not wiring: the copy runs without it, and says so by its [`Trouble`], which the program puts in words.

use std::fs::{File, OpenOptions, TryLockError};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::lifecycle::{Failure, Late, Shutdown, Start};
use crate::worker::Worker;

/// What a second launch sends, then its activation token if it has one, then a new line; and what the running copy
/// answers once it has come to the front.
#[cfg(unix)]
const RAISE: &[u8] = b"raise";
#[cfg(unix)]
const RAISED: &[u8] = b"!";
/// The longest token passed on, in bytes: a compositor's is tens of bytes.
#[cfg(unix)]
const LONGEST_TOKEN: usize = 256;
/// The longest handover a copy reads, in bytes: the word, a space, a token, and the new line.
#[cfg(unix)]
const LONGEST: u64 = (RAISE.len() + 2 + LONGEST_TOKEN) as u64;

/// Whether `bytes` are an activation token: printable ASCII, not empty, and no longer than [`LONGEST_TOKEN`].
/// Both ends ask it, the sender of its launcher's token and the copy of what arrives, so that nothing else ever
/// reaches the window (a NUL there ended the app).
#[cfg(unix)]
fn is_token(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.len() <= LONGEST_TOKEN && bytes.iter().all(u8::is_ascii_graphic)
}
/// How often a waiting launch tries again.
const AGAIN: Duration = Duration::from_millis(25);

/// The claim on being the one copy, and what it does when another launch hands over.
pub struct Instance {
    folder: PathBuf,
    token: Option<String>,
    raise: Arc<dyn Fn(Option<String>) -> bool + Send + Sync>,
    patience: Duration,
    told: Late<Option<Trouble>>,
    held: Option<Held>,
}

/// A launch, as its entrypoint has it.
#[derive(Clone, Debug, Default)]
pub struct Launch {
    /// The folder the claim is kept in: the person's state folder.
    pub folder: PathBuf,
    /// The token the launcher gave this launch to take the focus with, if any (`XDG_ACTIVATION_TOKEN`).
    pub token: Option<String>,
}

/// What is wrong with a claim though the copy runs, for the program to tell the person.
#[derive(Debug)]
pub enum Trouble {
    /// It couldn't be made, so another copy opened now runs beside this one.
    Unclaimed(std::io::Error),
    /// It is made, and nothing listens for later launches, so none of them brings this copy to the front.
    Unheard(std::io::Error),
}

/// The lock, and the thread that takes handovers.
struct Held {
    /// Never closed, so that dropping the claim, as when the run returns or panics, doesn't let go of it.
    lock: ManuallyDrop<File>,
    socket: PathBuf,
    listening: Option<Worker>,
}

impl Instance {
    /// The claim of `launch`. `raise` is called on another thread whenever a later launch hands over, with that
    /// launch's activation token, and says whether there was a window to bring to the front; it must not block. A
    /// launch waits up to `patience` for a running copy to answer or end. What is wrong with the claim, if anything
    /// is, goes in `told`.
    pub fn new(
        launch: Launch,
        raise: impl Fn(Option<String>) -> bool + Send + Sync + 'static,
        patience: Duration,
        told: Late<Option<Trouble>>,
    ) -> Self {
        Self {
            folder: launch.folder,
            token: launch.token,
            raise: Arc::new(raise),
            patience,
            told,
            held: None,
        }
    }

    /// Lets go of the claim while the process goes on: for a test that claims again in one process, and for nothing
    /// else, since a program may still write until it ends.
    pub fn release_within_a_test(&mut self) {
        if let Some(held) = self.held.take() {
            _ = ManuallyDrop::into_inner(held.lock);
        }
    }

    fn lock(&self) -> std::io::Result<File> {
        std::fs::create_dir_all(&self.folder)?;
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.folder.join("instance.lock"))
    }

    fn unclaimed(&self, error: std::io::Error) -> Result<(), Failure> {
        self.told.put(Some(Trouble::Unclaimed(error)));
        Ok(())
    }
}

impl Start for Instance {
    /// Becomes the one copy, hands over to a running one, which [`Failure::HandedOver`] says, or says why it
    /// can't do either.
    fn start(&mut self) -> Result<(), Failure> {
        let lock = match self.lock() {
            Ok(lock) => lock,
            Err(error) => return self.unclaimed(error),
        };
        let socket = self.folder.join("instance.sock");
        let deadline = Instant::now() + self.patience;
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) => {
                    if local::hand_over(&socket, self.token.as_deref()) {
                        return Err(Failure::HandedOver);
                    }
                    if Instant::now() >= deadline {
                        return Err(Failure::Unanswered(self.patience));
                    }
                    std::thread::sleep(AGAIN);
                }
                Err(TryLockError::Error(error)) => return self.unclaimed(error),
            }
        }
        let (listening, trouble) = match local::listen(&socket, Arc::clone(&self.raise)) {
            Ok(listening) => (listening, None),
            Err(error) => (None, Some(Trouble::Unheard(error))),
        };
        self.told.put(trouble);
        self.held = Some(Held {
            lock: ManuallyDrop::new(lock),
            socket,
            listening,
        });
        Ok(())
    }
}

impl Shutdown for Instance {
    /// Stops taking handovers and removes the socket. The lock stays: the system lets go of it when the process ends.
    fn shutdown(&mut self, by: Instant) -> Result<(), Failure> {
        let Some(held) = &mut self.held else {
            return Ok(());
        };
        let Some(listening) = held.listening.take() else {
            return Ok(());
        };
        let stopped = listening.stop(by, || local::wake(&held.socket));
        // The lock is still held, so the socket is this copy's own.
        let removed = std::fs::remove_file(&held.socket).map_err(|error| {
            Failure::Failed(format!("can't remove {}: {error}", held.socket.display()))
        });
        stopped.and(removed)
    }
}

#[cfg(unix)]
mod local {
    use std::io::{ErrorKind, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::{LONGEST, RAISE, RAISED, Worker, is_token};
    use crate::worker::Over;

    /// How long a running copy has to answer one handover, and a launch to say it, whole.
    const PATIENCE: Duration = Duration::from_secs(2);

    /// Asks a copy listening at `path` to come to the front, with `token`. `true` only when it answers that it has.
    pub fn hand_over(path: &Path, token: Option<&str>) -> bool {
        let Ok(mut stream) = UnixStream::connect(path) else {
            return false;
        };
        _ = stream.set_write_timeout(Some(PATIENCE));
        _ = stream.set_read_timeout(Some(PATIENCE));
        let mut answer = [0; RAISED.len()];
        let mut said = RAISE.to_vec();
        // One that isn't a token is passed over, as the launcher's mistake, and the raise goes without it.
        if let Some(token) = token.filter(|it| is_token(it.as_bytes())) {
            said.push(b' ');
            said.extend_from_slice(token.as_bytes());
        }
        said.push(b'\n');
        stream.write_all(&said).is_ok()
            && stream.read_exact(&mut answer).is_ok()
            && answer == RAISED
    }

    /// Listens at `path`, which only the holder of the lock does, so one left there is stale.
    pub fn listen(
        path: &Path,
        raise: Arc<dyn Fn(Option<String>) -> bool + Send + Sync>,
    ) -> std::io::Result<Option<Worker>> {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(path)?;
        // The person's own: no other user's process may hand over, or write what reaches the window.
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        let serving = move |over: &Over| serve(&listener, over, raise.as_ref());
        Worker::start("native-instance", serving).map(Some)
    }

    /// Answers each launch handed over while there is a window to raise, until `is_over`.
    fn serve(
        listener: &UnixListener,
        is_over: &Over,
        raise: &(dyn Fn(Option<String>) -> bool + Send + Sync),
    ) {
        for stream in listener.incoming() {
            if is_over.is_so() {
                return;
            }
            let Ok(mut stream) = stream else { continue };
            _ = stream.set_write_timeout(Some(PATIENCE));
            let Some(said) = read_handover(&mut stream) else {
                continue;
            };
            let Some(rest) = said.strip_prefix(RAISE) else {
                continue;
            };
            // What isn't a token is never passed on: the raise goes without it.
            let token = match rest {
                [] => None,
                [b' ', token @ ..] if is_token(token) => String::from_utf8(token.to_vec()).ok(),
                [b' ', ..] => None,
                _ => continue,
            };
            if raise(token) {
                _ = stream.write_all(RAISED);
            }
        }
    }

    /// Reads one handover up to its new line, which it leaves out: [`LONGEST`] bytes at most, and within
    /// [`PATIENCE`] for the whole message, since this thread serves every launch and a sender that drips a byte at a
    /// time would hold it. `None` for one that is cut, or ends, before its new line.
    fn read_handover(stream: &mut UnixStream) -> Option<Vec<u8>> {
        let deadline = Instant::now() + PATIENCE;
        let mut said = Vec::new();
        let mut part = [0; 64];
        loop {
            let left = deadline.checked_duration_since(Instant::now());
            stream
                .set_read_timeout(Some(left.filter(|it| !it.is_zero())?))
                .ok()?;
            // Never more than the limit leaves, so a long message is cut where the limit is.
            let room = (LONGEST as usize - said.len()).min(part.len());
            let read = stream
                .read(&mut part[..room])
                .ok()
                .filter(|read| *read > 0)?;
            said.extend_from_slice(&part[..read]);
            if let Some(end) = said.iter().position(|byte| *byte == b'\n') {
                said.truncate(end);
                return Some(said);
            }
            if said.len() as u64 >= LONGEST {
                return None;
            }
        }
    }

    /// Wakes the listener so that it sees it is over.
    pub fn wake(path: &Path) {
        _ = UnixStream::connect(path);
    }
}

/// No local sockets: a launch waits for the lock instead of handing over.
#[cfg(not(unix))]
mod local {
    use std::path::Path;
    use std::sync::Arc;

    use super::Worker;

    pub fn hand_over(_path: &Path, _token: Option<&str>) -> bool {
        false
    }

    pub fn listen(
        _path: &Path,
        _raise: Arc<dyn Fn(Option<String>) -> bool + Send + Sync>,
    ) -> std::io::Result<Option<Worker>> {
        Ok(None)
    }

    pub fn wake(_path: &Path) {}
}
