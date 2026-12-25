//! Notes of unfinished work, which outlive the program.
//!
//! Each running program keeps its notes in a folder of its own and holds a lock there, which the system lets go
//! of however the program ends. The next one to open takes over the notes of every folder that nobody holds,
//! so two that run at once never do the same work.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::file::{entries, failed, is_partial, lock, read_whole, write_whole};
use crate::runtime::blocking;
use native_core::error::Error;

const LOCK: &str = "lock";
/// A note says where something is, and not what is in it.
const LIMIT: usize = 1 << 20;
/// Opening takes a few milliseconds, and nobody has a window before it is done.
const PATIENCE: Duration = Duration::from_secs(1);

/// The notes of this program. Its clones are the same notes.
#[derive(Debug, Clone)]
pub struct Records {
    folder: PathBuf,
    lock: Arc<File>,
}

impl Records {
    /// Opens a folder in `folder`, and gives the notes that were left there, each by a number of its own below
    /// their count. One that can't be read stays where it is, since a newer version may have written it. It
    /// waits for the disk, so it is for opening, before there is a window to hold up. When another is stuck while
    /// it opens, this gives up with [`Error::Timeout`] after a second.
    pub fn open<T: DeserializeOwned>(folder: &Path) -> Result<(Self, Vec<(u64, T)>), Error> {
        let told = |error: &std::io::Error| failed("write", folder, error);
        fs::create_dir_all(folder).map_err(|error| told(&error))?;
        // Two that open at once would take over the same folders, or one that is just made.
        let _gate = lock(&folder.join("gate"), PATIENCE)?;

        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let since = since.unwrap_or_default().as_nanos();
        let own = folder.join(format!("{since}-{}", std::process::id()));
        fs::create_dir(&own).map_err(|error| told(&error))?;
        let own_lock = lock(&own.join(LOCK), PATIENCE)?;
        let records = Self {
            folder: own,
            lock: Arc::new(own_lock),
        };
        let mut found = Vec::new();
        let mut left: Vec<PathBuf> = entries(folder);
        left.retain(|left| *left != records.folder && left.is_dir());
        for left in left {
            let held = File::options().write(true).open(left.join(LOCK));
            if held.as_ref().is_ok_and(|lock| lock.try_lock().is_err()) {
                continue;
            }
            let (torn, notes): (Vec<_>, Vec<_>) = entries(&left)
                .into_iter()
                .partition(|it| is_partial(it, None));
            for torn in torn {
                _ = fs::remove_file(torn);
            }
            for note in notes {
                let bytes = read_whole(&note, LIMIT).ok().flatten().unwrap_or_default();
                let id = found.len() as u64;
                if let Ok(value) = serde_json::from_slice(&bytes)
                    && fs::rename(&note, records.path(id)).is_ok()
                {
                    found.push((id, value));
                }
            }
            drop(held);
            let is_empty = entries(&left).iter().all(|note| note.ends_with(LOCK));
            if is_empty {
                _ = fs::remove_dir_all(&left);
            }
        }
        Ok((records, found))
    }

    /// Notes `value` as the number `id`, in the place of what was noted before.
    pub async fn put(&self, id: u64, value: &impl Serialize) -> Result<(), Error> {
        let detail =
            |error: serde_json::Error| Error::File(format!("the note can't be written: {error}"));
        let text = serde_json::to_vec(value).map_err(detail)?;
        let path = self.path(id);
        self.holding(move || write_whole(&path, &text)).await
    }

    /// Drops the note `id`. When there is none, nothing changes.
    pub async fn remove(&self, id: u64) -> Result<(), Error> {
        let path = self.path(id);
        self.holding(move || match fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(failed("remove", &path, &error))
            }
            _ => Ok(()),
        })
        .await
    }

    /// Does `work` on the notes, which stay this program's until it ends. Cancelling doesn't stop it, and whoever
    /// took the notes over meanwhile would have an older one than is written.
    async fn holding(
        &self,
        work: impl FnOnce() -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        let lock = Arc::clone(&self.lock);
        blocking(move || {
            let done = work();
            drop(lock);
            done
        })
        .await
    }

    fn path(&self, id: u64) -> PathBuf {
        self.folder.join(format!("{id}.json"))
    }
}
