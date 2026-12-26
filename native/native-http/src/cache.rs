//! Files that can be fetched again, kept by the digest of what they hold.
//!
//! A file's name is its digest in hex, so nothing a service sends chooses it. One that is there was whole when it
//! was put there, and is read through before it is handed out again, since anybody's program may have written
//! to it since.
//!
//! # Limits
//!
//! The files take the room that the cache is made with, and one more may lie beside them: of those over an eighth of the
//! room only the newest stays, whatever its length, and it doesn't count. So with room for 1 GiB, and files of up to 1 GB,
//! some 2 GB lie there at the most, and what is being written meanwhile. What was used longest ago goes first, by the
//! file's own time, whatever it is. A cleared file that is open is read on to its end by whoever has it open. A
//! path that is handed out is to be opened at once, since another window may clear the file at any time.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, io};

use crate::digest::Digest;
use crate::download::{Download, Promise};
use crate::file::{Source, failed, is_partial, note_use};
use crate::runtime::blocking;
use native_core::error::Error;

/// How old a half-written file is before nobody can still be writing it.
const LEFT: Duration = Duration::from_secs(24 * 60 * 60);

/// How far ahead a file's time may be and still be of now: another machine that holds the folder has a clock of its own.
const SLACK: Duration = Duration::from_secs(60);

/// The part of the room above which a file is a large one. Were it to count, one recording would push out all the rest.
const LARGE: u64 = 8;

/// A folder of such files, which holds about so many bytes, and one large file more.
#[derive(Debug, Clone)]
pub struct Cache {
    folder: PathBuf,
    room: u64,
}

impl Cache {
    /// The one in `folder`, with room for `room` bytes. The folder is made once something goes in.
    pub fn new(folder: impl Into<PathBuf>, room: u64) -> Self {
        Self {
            folder: folder.into(),
            room,
        }
    }

    /// Where what `promise` says is, if it is there and is still that. This is a use of it, which keeps it for longer.
    pub async fn find(&self, promise: &Promise) -> Result<Option<PathBuf>, Error> {
        let path = self.path(&promise.digest);
        let Ok(source) = Source::open(&path).await else {
            return Ok(None);
        };
        if source.length() != promise.length {
            return Ok(None);
        }
        // Its digest alone says whether it is that. Its time doesn't, since another window that finds it sets that.
        match source.print_as_read(|_| {}).await {
            Ok(print) if print.whole == promise.digest => {}
            // It was made shorter as it was read.
            Ok(_) | Err(Error::FileChanged) => return Ok(None),
            Err(error) => return Err(error),
        }
        blocking(move || {
            // Another window may have cleared it while it was read. Where its time can't be set, it only goes sooner.
            let is_gone =
                note_use(&path).is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
            Ok((!is_gone).then_some(path))
        })
        .await
    }

    /// Puts what arrives there, and then removes what was used longest ago until there is room. `written` is
    /// told how many bytes have arrived.
    pub async fn put(
        &self,
        download: Download,
        promise: Promise,
        written: impl Fn(u64),
    ) -> Result<PathBuf, Error> {
        let folder = self.folder.clone();
        blocking(move || {
            fs::create_dir_all(&folder).map_err(|error| failed("write", &folder, &error))
        })
        .await?;
        let path = self.path(&promise.digest);
        download.save(&path, promise, None, written).await?;
        let (cache, kept) = (self.clone(), path.clone());
        blocking(move || {
            cache.make_room(&kept);
            Ok(())
        })
        .await?;
        Ok(path)
    }

    fn path(&self, digest: &Digest) -> PathBuf {
        self.folder.join(digest.hex())
    }

    /// One that can't be removed, such as one that Windows has open, stays for another time.
    fn make_room(&self, kept: &Path) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        let held = entries.flatten().filter_map(|entry| {
            let metadata = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            let since = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            Some((since, metadata.len(), entry.path()))
        });
        let mut held: Vec<(SystemTime, u64, PathBuf)> = held.collect();
        let to_come = SystemTime::now() + SLACK;
        // One of a time to come was used before the clock was set back, and so before all the others.
        held.sort_by_key(|(since, _, path)| (path == kept, *since < to_come, *since));
        // What a crash left half written has no other end.
        held.retain(|(since, _, path)| {
            let is_left = is_partial(path, None) && since.elapsed().is_ok_and(|age| age > LEFT);
            !(is_left && fs::remove_file(path).is_ok())
        });
        // Another window may be writing what isn't called by a digest yet.
        let is_whole = |path: &Path| path.file_name().is_some_and(|name| name.len() == 64);
        let (large, small): (Vec<_>, Vec<_>) = held
            .into_iter()
            .partition(|(_, length, _)| *length > self.room / LARGE);
        let mut large = large.into_iter().filter(|(.., path)| is_whole(path));
        _ = large.next_back();
        for (.., path) in large {
            _ = fs::remove_file(path);
        }
        let mut size: u64 = small.iter().map(|(_, length, _)| length).sum();
        for (_, length, path) in small {
            if size <= self.room {
                return;
            }
            if is_whole(&path) && path != kept && fs::remove_file(&path).is_ok() {
                size -= length;
            }
        }
    }
}
