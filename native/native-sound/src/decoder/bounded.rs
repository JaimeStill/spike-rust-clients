//! [`Bounded`]: the file as the format readers see it, with an end to how much one piece of work may read.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use symphonia::core::io::MediaSource;

/// The bytes at the head of an ID3 tag, and the most tags that are left out.
const TAG_HEAD: usize = 10;
const MOST_TAGS: usize = 8;

/// The most that the heads of an MP4's fragments take, all together, in bytes of the file. `symphonia` keeps each for as
/// long as the file is open, and up to seven bytes for one of them, some 450 MB then. An hour of sound has 1 MB of them,
/// and at the very most, with a fragment for each packet, 20.
const MOST_FRAGMENTS: u64 = 64 << 20;
/// What a fragment's head is counted as beside what it says of tracks.
const EACH_FRAGMENT: u64 = 96;
/// The name of such a head, after four bytes for its size, and of what is in it for each track.
const FRAGMENT: &[u8; 4] = b"moof";
const OF_A_TRACK: &[u8; 4] = b"traf";
/// The bytes of a box's size and name, and of a size too long for them.
const BOX_HEAD: usize = 8;
const LONG_HEAD: usize = 16;

/// How many bytes may still be read before the next piece of work.
#[derive(Debug, Clone)]
pub(super) struct Allowance(Arc<AtomicU64>);

impl Allowance {
    pub fn set(&self, bytes: u64) {
        self.0.store(bytes, Ordering::Relaxed);
    }
}

/// Whether an MP4 is read, or what may be one.
#[derive(Debug, Clone)]
pub(super) struct IsMp4(Arc<AtomicBool>);

impl IsMp4 {
    pub fn set(&self, is_mp4: bool) {
        self.0.store(is_mp4, Ordering::Relaxed);
    }
}

/// The heads of an MP4's fragments that were read so far, each counted once however often it is read again: so nothing
/// that a person does adds to them.
///
/// They are found by their name in the bytes themselves, since `symphonia` can't keep one whose name it hasn't read. The
/// same four bytes may stand in a sound by chance, in every fourth file of 1 GB, so a head counts by what is in it: what it
/// says of tracks, which is all that is kept. Such a chance has none, whatever size stands before it.
#[derive(Debug, Default)]
struct Fragments {
    seen: HashSet<u64>,
    bytes: u64,
    /// The last bytes that were read, fewer than a [`BOX_HEAD`], and the place after them.
    tail: (Vec<u8>, u64),
}

impl Fragments {
    /// The places of the heads in what was read at this place, that weren't seen before.
    fn found(&mut self, bytes: &[u8], place: u64) -> Vec<u64> {
        const TAIL: usize = BOX_HEAD - 1;
        let (mut both, end) = std::mem::take(&mut self.tail);
        if end != place {
            both.clear();
        }
        let before = both.len();
        both.extend(bytes.iter().take(TAIL));
        let mut found = Vec::new();
        for (bytes, place) in [(&both[..], place - before as u64), (bytes, place)] {
            for (at, head) in (place..).zip(bytes.windows(BOX_HEAD)) {
                if head.ends_with(FRAGMENT) && self.seen.insert(at) {
                    found.push(at);
                }
            }
        }
        // What is shorter than a tail is whole in `both`.
        let last = if bytes.len() > TAIL { bytes } else { &both };
        self.tail = (
            last[last.len().saturating_sub(TAIL)..].to_vec(),
            place + bytes.len() as u64,
        );
        found
    }
}

/// A box of an MP4: where what is in it begins, and where it ends.
struct Atom {
    name: [u8; 4],
    inside: u64,
    end: u64,
}

/// A file, read by its own place in it, so that nobody else's reading of the same descriptor moves it.
#[derive(Debug)]
pub(super) struct Bounded {
    file: File,
    /// Where in the file its readers' beginning is, and how long it is from there.
    start: u64,
    place: u64,
    length: u64,
    left: Allowance,
    is_mp4: IsMp4,
    fragments: Fragments,
}

impl Bounded {
    pub fn new(file: File, length: u64) -> (Self, Allowance, IsMp4) {
        let left = Allowance(Arc::default());
        let is_mp4 = IsMp4(Arc::new(true.into()));
        let bounded = Self {
            file,
            start: 0,
            place: 0,
            length,
            left: left.clone(),
            is_mp4: is_mp4.clone(),
            fragments: Fragments::default(),
        };
        (bounded, left, is_mp4)
    }

    /// Counts the heads of fragments in what was read here. `false` once there are too many.
    fn count(&mut self, bytes: &[u8]) -> io::Result<bool> {
        for at in self.fragments.found(bytes, self.place) {
            self.fragments.bytes += EACH_FRAGMENT;
            let Some(head) = self.atom(at, self.length)? else {
                continue;
            };
            // As `symphonia` goes through it: past what is in it, up to what makes no sense.
            let mut at = head.inside;
            while let Some(inner) = self.atom(at, head.end)? {
                if inner.name == *OF_A_TRACK {
                    self.fragments.bytes += inner.end - at;
                }
                at = inner.end;
                // Looking takes from the allowance too, so that this has an end.
                let left = self.left.0.load(Ordering::Relaxed);
                self.left.set(left.saturating_sub(LONG_HEAD as u64));
                if left == 0 {
                    return Ok(false);
                }
            }
        }
        Ok(self.fragments.bytes <= MOST_FRAGMENTS)
    }

    /// The box at this place, if it is one that ends by there.
    fn atom(&self, at: u64, by: u64) -> io::Result<Option<Atom>> {
        let mut head = [0; LONG_HEAD];
        let count = read_at(&self.file, &mut head, self.start + at)?;
        if count < BOX_HEAD {
            return Ok(None);
        }
        let [a, b, c, d, name @ .., _, _, _, _, _, _, _, _] = head;
        let [_, _, _, _, _, _, _, _, long @ ..] = head;
        let (inside, size) = match u32::from_be_bytes([a, b, c, d]) {
            // To the end, and further on.
            0 => (BOX_HEAD, by.saturating_sub(at)),
            1 => (LONG_HEAD, u64::from_be_bytes(long)),
            size => (BOX_HEAD, size.into()),
        };
        let end = at.checked_add(size).filter(|end| *end <= by);
        let inside = inside as u64;
        Ok(end.filter(|_| size >= inside).map(|end| Atom {
            name,
            inside: at + inside,
            end,
        }))
    }

    /// Begins after the ID3 tags that stand before most MP3s. A reader that looks for the sound gives up after 1 MB, and the
    /// picture in a tag may be larger; and the crate's own reader of tags follows chapters in chapters without an end, so
    /// it isn't built.
    pub fn skip_tags(&mut self) -> io::Result<()> {
        for _ in 0..MOST_TAGS {
            let mut head = [0; TAG_HEAD];
            let count = self.read(&mut head)?;
            self.place = 0;
            let [b'I', b'D', b'3', _, _, flags, size @ ..] = head else {
                break;
            };
            // Four times seven bits, of which the eighth is never set.
            if count < TAG_HEAD || size.iter().any(|byte| byte & 0x80 != 0) {
                break;
            }
            let size = size.iter().fold(0, |sum, &byte| sum << 7 | u64::from(byte));
            let foot = if flags & 0x10 == 0 { 0 } else { 10 };
            let tag = size + 10 + foot;
            // One that says it is longer than the file is no reason to find nothing in it.
            if tag >= self.length {
                break;
            }
            self.start += tag;
            self.length -= tag;
        }
        Ok(())
    }
}

#[cfg(unix)]
fn read_at(file: &File, bytes: &mut [u8], place: u64) -> io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, bytes, place)
}

#[cfg(windows)]
fn read_at(file: &File, bytes: &mut [u8], place: u64) -> io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(file, bytes, place)
}

impl Read for Bounded {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let left = self.left.0.load(Ordering::Relaxed);
        if left == 0 {
            return Err(ErrorKind::QuotaExceeded.into());
        }
        // What was added to the file since it was opened is no part of it.
        let rest = left.min(self.length.saturating_sub(self.place));
        let most = bytes.len().min(usize::try_from(rest).unwrap_or(usize::MAX));
        let count = read_at(&self.file, &mut bytes[..most], self.start + self.place)?;
        let is_mp4 = self.is_mp4.0.load(Ordering::Relaxed);
        if is_mp4 && !self.count(&bytes[..count])? {
            return Err(ErrorKind::QuotaExceeded.into());
        }
        let read = u64::try_from(count).unwrap_or(u64::MAX);
        self.place = self.place.saturating_add(read);
        let left = self.left.0.load(Ordering::Relaxed);
        self.left.set(left.saturating_sub(read));
        Ok(count)
    }
}

impl Seek for Bounded {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let place = match to {
            SeekFrom::Start(place) => Some(place),
            SeekFrom::End(by) => self.length.checked_add_signed(by),
            SeekFrom::Current(by) => self.place.checked_add_signed(by),
        };
        self.place = place.ok_or(ErrorKind::InvalidInput)?;
        Ok(self.place)
    }
}

impl MediaSource for Bounded {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.length)
    }
}
