//! [`Link`]: a helper that runs, and what it says, message by message. Dropping it ends the helper.

use std::fs::File;
use std::io::{ErrorKind, Read as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::Duration;

use native_lifecycle::child::{Child, bare};

use crate::wire::{AHEAD, HEAD, Head, KINDS, Lack, Said, VERSION, Why};
use crate::{Helper, Kinds, Missing, Trouble, packages};

/// How often it is looked how the wait stands. What is counted are these, and not the time: a computer that slept meanwhile
/// isn't a helper that hangs.
const TICK: Duration = Duration::from_millis(100);
/// What the system's loader ends a program with whose library is missing, or lacks what it needs.
const UNLOADED: i32 = 127;
/// As many pictures as are held at once: those that were sent ahead, the one that shows, the one that the graphics card had
/// last, and the one that is read.
const HELD: usize = AHEAD.pictures as usize + 3;

/// Which kinds this system decodes.
pub fn kinds(helper: &Helper) -> Result<Kinds, Trouble> {
    let nothing = File::open("/dev/null").map_err(|_| Trouble::NoRoom)?;
    let (mut link, _asks) = Link::with(helper, nothing, &[KINDS])?;
    match link.next(|| true)? {
        Said::Kinds(has) => Ok(Kinds::new(&has, &packages::release())),
        Said::Failed(why) => Err(trouble(why)),
        _ => Err(Trouble::Broken),
    }
}

/// What the helper lacks, with its packages.
pub fn missing(lack: Lack) -> Missing {
    let packages = packages::decoder(&packages::release(), &lack.kind);
    Missing {
        packages: packages.to_vec(),
        kind: lack.kind,
        name: lack.name,
    }
}

/// What a file lacks of which nothing plays, by the name of the first, with all that it takes: whoever installs only the one is
/// told of the other next.
pub fn missing_both(first: Lack, sound: Option<Lack>) -> Missing {
    both(&packages::release(), first, sound)
}

fn both(release: &str, first: Lack, sound: Option<Lack>) -> Missing {
    let sound = sound.map(|it| packages::decoder(release, &it.kind));
    let picture = packages::decoder(release, &first.kind);
    Missing {
        packages: packages::together(&[picture], sound.unwrap_or_default()),
        kind: first.kind,
        name: first.name,
    }
}

/// Why the helper gave up, as it is told on.
pub fn trouble(why: Why) -> Trouble {
    match why {
        Why::Unconfined => Trouble::Unconfined,
        Why::NoPlugins => Trouble::NoLibrary {
            package: packages::library(&packages::release()),
        },
        Why::NotFound => Trouble::NotFound,
        Why::UnknownKind => Trouble::UnknownKind,
        Why::Damaged => Trouble::Damaged,
        Why::TooLarge => Trouble::TooLarge,
        Why::NoDecoder(first, sound) => Trouble::NoDecoder(missing_both(first, sound)),
        Why::NotPlayed => Trouble::NotPlayed,
    }
}

pub struct Link {
    socket: UnixStream,
    child: Child,
    slowest: Duration,
    waited: Duration,
    pixels: Pixels,
}

impl Link {
    /// Starts the helper for this file, takes its first word, and gives a second end of the socket, to ask by. Nothing but
    /// the file and the socket goes to it.
    pub fn start(helper: &Helper, file: File) -> Result<(Self, UnixStream), Trouble> {
        Self::with(helper, file, &[])
    }

    fn with(
        helper: &Helper,
        file: File,
        arguments: &[&str],
    ) -> Result<(Self, UnixStream), Trouble> {
        let no_room = |_| Trouble::NoRoom;
        let (socket, theirs) = UnixStream::pair().map_err(no_room)?;
        socket.set_read_timeout(Some(TICK)).map_err(no_room)?;
        let asks = socket.try_clone().map_err(no_room)?;
        let mut command = bare(&helper.path);
        command
            .args(arguments)
            .stdin(file)
            .stdout(OwnedFd::from(theirs));
        let child = Child::start(command).map_err(|error| match error.kind() {
            ErrorKind::NotFound | ErrorKind::PermissionDenied => Trouble::NotHere,
            _ => Trouble::NoRoom,
        })?;
        let mut link = Self {
            socket,
            child,
            slowest: helper.slowest,
            waited: Duration::ZERO,
            pixels: Pixels::default(),
        };
        match link.next(|| true) {
            Ok(Said::Hello(VERSION)) => Ok((link, asks)),
            Ok(_) | Err(Trouble::Broken) => Err(Trouble::NotHere),
            Err(Trouble::Lost) => Err(link.unsaid()),
            Err(trouble) => Err(trouble),
        }
    }

    /// What it says next. It waits for as long as `awaits` says that nothing is asked of the helper.
    pub fn next(&mut self, awaits: impl Fn() -> bool) -> Result<Said, Trouble> {
        let mut bytes = Vec::with_capacity(HEAD);
        self.fill(HEAD, &mut bytes, awaits)?;
        let head = bytes.first_chunk().and_then(Head::of);
        let head = head.ok_or(Trouble::Broken)?;
        // Its length was held to what such a message may have.
        let mut body = if head.is_picture() {
            self.pixels.take()
        } else {
            Arc::default()
        };
        let bytes = Arc::make_mut(&mut body);
        bytes.reserve_exact(head.length());
        self.fill(head.length(), bytes, || true)?;
        let said = Said::of(head, body).ok_or(Trouble::Broken)?;
        if let Said::Picture(_, frame) = &said {
            self.pixels.keep(&frame.pixels);
        }
        Ok(said)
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
    fn unsaid(mut self) -> Trouble {
        match self.child.end().and_then(|it| it.code()) {
            Some(UNLOADED) => Trouble::NoLibrary {
                package: packages::library(&packages::release()),
            },
            _ => Trouble::Lost,
        }
    }
}

/// The memory of pictures, for later ones to be read into. Memory that is new for each is some megabytes that the system has to
/// clear, 60 times a second.
#[derive(Default)]
struct Pixels(Vec<Arc<Vec<u8>>>);

impl Pixels {
    /// Memory that nobody holds, empty: that of an earlier picture where there is one.
    fn take(&mut self) -> Arc<Vec<u8>> {
        for at in 0..self.0.len() {
            if let Some(own) = Arc::get_mut(&mut self.0[at]) {
                own.clear();
                return self.0.swap_remove(at);
            }
        }
        Arc::default()
    }

    /// Takes these back once nobody holds them. More than are held at once are let go as ever.
    fn keep(&mut self, pixels: &Arc<Vec<u8>>) {
        if self.0.len() < HELD {
            self.0.push(pixels.clone());
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test fails where one does")]
mod tests {
    use super::*;
    use crate::{Kind, Outlook};

    /// A person who is told what to install after the fetch reads what they read before it.
    #[test]
    fn what_a_file_lacks_is_the_same_before_it_is_fetched_and_after() {
        for (release, count) in [
            ("ID=arch", 1),
            ("ID=debian", 1),
            ("ID=fedora", 3),
            ("ID=rhel", 0),
            ("ID=own", 0),
        ] {
            let before = match Kinds::new(&[Kind::Mp4], release).of("video/mp4") {
                Outlook::Unlikely(missing) => missing,
                other => panic!("{other:?}"),
            };
            let lack = |kind: Kind| Lack {
                kind: kind.called().to_owned(),
                name: kind.named().words.to_owned(),
            };
            let after = both(release, lack(Kind::H264), Some(lack(Kind::Aac)));
            assert_eq!(after, before, "{release}");
            assert_eq!(after.packages.len(), count, "{release}");
        }
    }

    #[test]
    fn a_picture_is_read_into_what_nobody_holds_and_never_into_what_one_does() {
        let mut pixels = Pixels::default();
        let mut picture = |light: u8| {
            let mut own = pixels.take();
            assert!(own.is_empty());
            let is_new = own.capacity() == 0;
            Arc::make_mut(&mut own).resize(100, light);
            pixels.keep(&own);
            (own, is_new)
        };
        let mut held = Vec::new();
        for light in 0..=u8::try_from(HELD).unwrap() {
            let (own, is_new) = picture(light);
            assert!(is_new, "{light}");
            held.push(own);
        }
        let as_sent = |(at, it): (usize, &Arc<Vec<u8>>)| it.iter().all(|it| usize::from(*it) == at);
        assert!(held.iter().enumerate().all(as_sent));
        held.remove(1);
        assert!(!picture(200).1);
        // The last was one more than are kept, so it is let go for good.
        let last = held.pop().unwrap();
        let gone = Arc::downgrade(&last);
        drop(last);
        assert!(gone.upgrade().is_none());
        assert_eq!(held[0].as_slice(), [0; 100]);
    }
}
