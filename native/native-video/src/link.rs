//! [`Link`]: a helper that runs, and what it says, message by message. Dropping it ends the helper.

use std::fs::File;
use std::io::{ErrorKind, Read as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use native_lifecycle::child::{Child, bare};

use crate::wire::{HEAD, Head, Said};
use crate::{Helper, Trouble, packages};

/// How often it is looked how the wait stands. What is counted are these, and not the time: a computer that slept meanwhile
/// isn't a helper that hangs.
const TICK: Duration = Duration::from_millis(100);
/// What the system's loader ends a program with whose library is missing, or lacks what it needs.
const UNLOADED: i32 = 127;

pub struct Link {
    socket: UnixStream,
    child: Child,
    slowest: Duration,
    waited: Duration,
}

impl Link {
    /// Starts the helper for this file, and gives a second end of the socket, to ask by. Nothing but the file and the
    /// socket goes to it.
    pub fn start(helper: &Helper, file: File) -> Result<(Self, UnixStream), Trouble> {
        let no_room = |_| Trouble::NoRoom;
        let (socket, theirs) = UnixStream::pair().map_err(no_room)?;
        socket.set_read_timeout(Some(TICK)).map_err(no_room)?;
        let asks = socket.try_clone().map_err(no_room)?;
        let mut command = bare(&helper.path);
        command.stdin(file).stdout(OwnedFd::from(theirs));
        let child = Child::start(command).map_err(|error| match error.kind() {
            ErrorKind::NotFound | ErrorKind::PermissionDenied => Trouble::NotHere,
            _ => Trouble::NoRoom,
        })?;
        let link = Self {
            socket,
            child,
            slowest: helper.slowest,
            waited: Duration::ZERO,
        };
        Ok((link, asks))
    }

    /// What it says next. It waits for as long as `awaits` says that nothing is asked of the helper.
    pub fn next(&mut self, awaits: impl Fn() -> bool) -> Result<Said, Trouble> {
        let mut bytes = Vec::with_capacity(HEAD);
        self.fill(HEAD, &mut bytes, awaits)?;
        let head = bytes.first_chunk().and_then(Head::of);
        let head = head.ok_or(Trouble::Broken)?;
        // Its length was held to what such a message may have.
        let mut body = Vec::with_capacity(head.length());
        self.fill(head.length(), &mut body, || true)?;
        Said::of(head, body).ok_or(Trouble::Broken)
    }

    fn fill(
        &mut self,
        length: usize,
        bytes: &mut Vec<u8>,
        awaits: impl Fn() -> bool,
    ) -> Result<(), Trouble> {
        while bytes.len() < length {
            let before = bytes.len();
            let rest = (length - before) as u64;
            // What was read before an error stays in `bytes`.
            let read = (&self.socket).take(rest).read_to_end(bytes);
            if bytes.len() > before {
                self.waited = Duration::ZERO;
            }
            match read {
                Ok(_) if bytes.len() < length => return Err(Trouble::Lost),
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if bytes.is_empty() && !awaits() {
                        self.waited = Duration::ZERO;
                    } else {
                        self.waited += TICK;
                    }
                    if self.waited >= self.slowest {
                        return Err(Trouble::TooSlow);
                    }
                }
                Err(_) => return Err(Trouble::Lost),
            }
        }
        Ok(())
    }

    /// Why it said nothing at all.
    pub fn unsaid(mut self) -> Trouble {
        match self.child.end().and_then(|it| it.code()) {
            Some(UNLOADED) => Trouble::NoLibrary {
                package: packages::library(&packages::release()),
            },
            _ => Trouble::Lost,
        }
    }
}
