//! [`Bounded`]: the file as the format readers see it, with an end to how much one piece of work may read.

use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use symphonia::core::io::MediaSource;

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
    place: u64,
    length: u64,
    left: Allowance,
}

impl Bounded {
    pub fn new(file: File, length: u64) -> (Self, Allowance) {
        let left = Allowance(Arc::default());
        let bounded = Self {
            file,
            place: 0,
            length,
            left: left.clone(),
        };
        (bounded, left)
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
        let count = read_at(&self.file, &mut bytes[..most], self.place)?;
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
