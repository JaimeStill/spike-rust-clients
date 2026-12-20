//! Files that can be fetched again, kept by the digest of what they hold.
//!
//! A file's name is its digest in hex, so nothing a service sends chooses it. One that is there was whole when it
//! was put there, and is read through before it is handed out again, since anybody's program may have written
//! to it since.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::digest::Digest;
use crate::download::{Download, Promise};
use crate::error::Error;
use crate::file::{Source, failed};
use crate::runtime::blocking;

/// How old a half-written file is before nobody can still be writing it.
const LEFT: Duration = Duration::from_secs(24 * 60 * 60);

/// A folder of such files, which holds about so many bytes.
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

    /// Where what `promise` says is, if it is there and is still that.
    pub async fn find(&self, promise: &Promise) -> Result<Option<PathBuf>, Error> {
        let path = self.path(&promise.digest);
        let Ok(source) = Source::open(&path).await else {
            return Ok(None);
        };
        if source.length() != promise.length {
            return Ok(None);
        }
        let print = source.print(|_| {}).await?;
        Ok((print.whole == promise.digest).then_some(path))
    }

    /// Puts what arrives there, and then removes what was put there first until there is room. `written` is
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
        download.save(&path, promise, written).await?;
        let (cache, kept) = (self.clone(), path.clone());
        blocking(move || {
            cache.make_room(&kept);
            Ok(())
        })
        .await?;
        Ok(path)
    }

    fn path(&self, digest: &Digest) -> PathBuf {
        let name: String = digest
            .as_bytes()
            .iter()
            .map(|it| format!("{it:02x}"))
            .collect();
        self.folder.join(name)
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
        held.sort();
        // What a crash left half written has no other end.
        held.retain(|(since, _, path)| {
            let is_left = path.extension().is_some_and(|it| it == "part")
                && since.elapsed().is_ok_and(|age| age > LEFT);
            !(is_left && fs::remove_file(path).is_ok())
        });
        let mut size: u64 = held.iter().map(|(_, length, _)| length).sum();
        for (_, length, path) in held {
            if size <= self.room {
                return;
            }
            // Another window may be writing what isn't called by a digest yet.
            let is_whole = path.file_name().is_some_and(|name| name.len() == 64);
            if is_whole && path != kept && fs::remove_file(&path).is_ok() {
                size -= length;
            }
        }
    }
}
