//! [`Bounded`]: the file as the format readers see it, with an end to how much one piece of work may read.

use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use symphonia::core::io::MediaSource;

/// The bytes at the head of an ID3 tag, and the most tags that are left out.
const TAG_HEAD: usize = 10;
const MOST_TAGS: usize = 8;

/// How many bytes may still be read before the next piece of work.
#[derive(Debug, Clone)]
pub(super) struct Allowance(Arc<AtomicU64>);

impl Allowance {
    pub fn set(&self, bytes: u64) {
        self.0.store(bytes, Ordering::Relaxed);
    }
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
}

impl Bounded {
    pub fn new(file: File, length: u64) -> (Self, Allowance) {
        let left = Allowance(Arc::default());
        let bounded = Self {
            file,
            start: 0,
            place: 0,
            length,
            left: left.clone(),
        };
        (bounded, left)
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
        let read = u64::try_from(count).unwrap_or(u64::MAX);
        self.place = self.place.saturating_add(read);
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
