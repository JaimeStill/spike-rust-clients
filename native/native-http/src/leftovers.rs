//! What a crash leaves half written in folders that aren't the program's own.
//!
//! A file that is saved where a person chose is written beside its place first, under a name nothing else has.
//! That name is noted before the file is made, so the next program can remove it, and it looks at nothing else.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::file::is_partial;
use crate::records::Records;
use crate::runtime::blocking;
use native_core::error::Error;

/// The half-written files of this program, and those that ended programs left. Its clones are the same.
#[derive(Debug, Clone)]
pub struct Leftovers {
    records: Records,
    left: Arc<[(u64, PathBuf)]>,
    next: Arc<AtomicU64>,
}

impl Leftovers {
    /// Opens the notes of them in `folder`, as [`Records::open`] does. It looks at no file that is noted, since
    /// one may be on a network share that is gone: [`clear`](Self::clear) does.
    pub fn open(folder: &Path) -> Result<Self, Error> {
        let (records, left) = Records::open(folder)?;
        Ok(Self {
            records,
            next: Arc::new(AtomicU64::new(left.len() as u64)),
            left: left.into(),
        })
    }

    /// Removes what ended programs left. What can't be reached now stays noted for another time.
    pub async fn clear(&self) {
        for (id, path) in self.left.iter() {
            self.settle(*id, path.clone()).await;
        }
    }

    /// Notes that `path` is about to be made. `None` when it can't be, which is no reason not to make it.
    pub(crate) async fn note(&self, path: &Path) -> Option<u64> {
        let path = std::path::absolute(path).ok()?;
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.records.put(id, &path).await.ok().map(|()| id)
    }

    /// Removes `path`, if it is there and named as half-written files are, and then what was noted of it.
    pub(crate) async fn settle(&self, id: u64, path: PathBuf) {
        let gone = blocking(move || {
            let is_ours = is_partial(&path, None);
            Ok(match fs::symlink_metadata(&path) {
                Ok(found) if is_ours && found.is_file() => fs::remove_file(&path).is_ok(),
                Ok(_) => true,
                // Its folder may be on a disk that comes back.
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    path.parent().is_some_and(Path::is_dir)
                }
                Err(_) => false,
            })
        });
        if gone.await == Ok(true) {
            _ = self.records.remove(id).await;
        }
    }
}
