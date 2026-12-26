//! Copies of files for other programs to open: a person's own to look at, for a while, and never the way back.
//!
//! Each lies in a folder named by the digest of what it holds, under its own name made safe, so that a program shows that
//! name and nothing a service sends chooses the place. Only this user can read it, and nobody write to it, so that a program
//! doesn't save over it without a word.
//!
//! **A changed copy is a person's work.** It is never handed out again as the file it was, since each is read through before
//! that, and it is never removed: one is read through before that too. A fresh one lies beside it then.
//!
//! What is there is the whole record. So whatever a crash leaves is cleared as the rest is, by its age.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use crate::digest::{Digest, Hasher};
use crate::download::Promise;
use crate::file::{BLOCK, Claim, entries, failed, is_partial, safe_name};
use crate::runtime::blocking;
use native_core::error::Error;

/// How long copies stay, and how much of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// A copy that was handed out longer ago than this goes.
    pub oldest: Duration,
    /// Where there are more bytes than this, those handed out longest ago go.
    pub room: u64,
    /// But none that was handed out more lately than this, since a program may be about to read it.
    pub youngest: Duration,
}

impl Default for Limits {
    /// Seven days, two gibibytes, and one day.
    fn default() -> Self {
        const DAY: Duration = Duration::from_secs(24 * 60 * 60);
        Self {
            oldest: 7 * DAY,
            room: 2 << 30,
            youngest: DAY,
        }
    }
}

/// A folder of copies. Its clones are the same.
#[derive(Debug, Clone)]
pub struct Copies {
    folder: PathBuf,
    limits: Limits,
    /// The copies that were found changed as the rest was cleared, each with its length and its time then, so that it isn't
    /// read through each time.
    ///
    /// Its lock is held while a copy is chosen to be handed out, and while some are removed, so that none is both.
    changed: Arc<Mutex<HashMap<PathBuf, Held>>>,
}

/// A copy for another program to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// Where it is.
    pub path: PathBuf,
    /// Those of the same file that were changed since they were handed out, the latest first. They are the person's.
    pub changed: Vec<PathBuf>,
}

impl Copies {
    /// Those in `folder`, which is made once one goes in.
    pub fn new(folder: impl Into<PathBuf>, limits: Limits) -> Self {
        Self {
            folder: folder.into(),
            limits,
            changed: Arc::default(),
        }
    }

    /// A copy of the file that `promise` says, called `name`: the one that is there, or else what `fetch` writes at the
    /// path it is given. Dropped before its end, it leaves nothing new.
    pub async fn give<E: From<Error>>(
        &self,
        name: &str,
        promise: Promise,
        fetch: impl AsyncFnOnce(&Path) -> Result<(), E>,
    ) -> Result<Copy, E> {
        let name = safe_name(name, "file");
        let folder = self.folder.join(promise.digest.hex());
        let (own, at) = (self.clone(), folder.join(&name));
        let (found, changed) = blocking(move || Ok(own.find(&at, &promise))).await?;
        if let Some(path) = found {
            return Ok(Copy { path, changed });
        }
        let at = folder.join(&name);
        blocking(move || make_private(&folder)).await?;
        // A name beside a changed one. An empty file holds it until the copy is whole.
        let claim = Claim::of(at).await?;
        fetch(claim.path()).await?;
        let path = claim.path().to_owned();
        blocking(move || seal(&path, &promise)).await?;
        let path = claim.keep();
        self.clear().await;
        Ok(Copy { path, changed })
    }

    /// Removes the copies that are too old or too many, and what a crash left. One that can't be removed, such as one that
    /// Windows has open, stays for another time.
    pub async fn clear(&self) {
        let own = self.clone();
        let cleared = blocking(move || {
            own.clear_now();
            Ok(())
        });
        // It fails only as the program ends.
        _ = cleared.await;
    }

    /// The copy that is still what was promised, of those called as `at` is, and those that aren't any more.
    fn find(&self, at: &Path, promise: &Promise) -> (Option<PathBuf>, Vec<PathBuf>) {
        let _turn = self.changed.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut found, mut changed) = (None, Vec::new());
        for path in entries(at.parent().unwrap_or(at)) {
            let Some(held) = Held::at(&path).filter(|_| is_called(&path, at)) else {
                continue;
            };
            // An empty one holds a name for what is on its way.
            if held.length == 0 {
                continue;
            }
            // One that can't be read isn't known to be the same, and holds up no fresh one.
            let is_same =
                held.length == promise.length && digest_of(&path).ok() == Some(promise.digest);
            if !is_same {
                changed.push((held.since, path));
            } else if found.is_none() && lock(&path).and_then(|()| note_use(&path)).is_ok() {
                found = Some(path);
            }
        }
        changed.sort_by(|a, b| b.cmp(a));
        let changed = changed.into_iter().map(|(_, path)| path).collect();
        (found, changed)
    }

    fn clear_now(&self) {
        let mut changed = self.changed.lock().unwrap_or_else(PoisonError::into_inner);
        let is_older = |since: SystemTime, than: Duration| {
            // One from the future, by a clock that was set back, is as young as can be.
            since.elapsed().is_ok_and(|age| age > than)
        };
        let mut copies = Vec::new();
        let mut empty = Vec::new();
        for folder in entries(&self.folder) {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            let is_folder = fs::symlink_metadata(&folder)
                .ok()
                .filter(fs::Metadata::is_dir);
            let (Some(digest), Some(metadata)) = (Digest::from_hex(&name), is_folder) else {
                continue;
            };
            for path in entries(&folder) {
                let Some(held) = Held::at(&path) else {
                    continue;
                };
                if is_partial(&path, None) || held.length == 0 {
                    // Nobody can still be writing it.
                    if is_older(held.since, self.limits.youngest) {
                        _ = fs::remove_file(&path);
                    }
                } else {
                    copies.push((held, path, digest));
                }
            }
            // One whose copy is about to come was made just now.
            if metadata
                .modified()
                .is_ok_and(|since| is_older(since, self.limits.youngest))
            {
                empty.push(folder);
            }
        }
        copies.sort_by_key(|(held, ..)| held.since);
        let mut size: u64 = copies.iter().map(|(held, ..)| held.length).sum();
        for (held, path, digest) in copies {
            let is_due = is_older(held.since, self.limits.oldest) || size > self.limits.room;
            if !is_due || !is_older(held.since, self.limits.youngest) {
                continue;
            }
            // A changed one is no copy any more, and takes no room of theirs.
            let is_known = changed.get(&path) == Some(&held);
            if is_known || digest_of(&path).ok() != Some(digest) {
                changed.insert(path, held);
                size -= held.length;
            } else if remove(&path, held) {
                size -= held.length;
            }
        }
        changed.retain(|path, held| Held::at(path) == Some(*held));
        for folder in empty {
            // It goes only where nothing is in it.
            _ = fs::remove_dir(folder);
        }
    }
}

/// Removes a copy that was as `held` says when it was read through, and says whether it is gone. One that a program wrote
/// since is the person's, and stays. So that nothing is written between the last look and the end of it, it goes to
/// another name first, where no program looks for it. A crash leaves it there, as a copy like any other.
fn remove(path: &Path, held: Held) -> bool {
    let Ok(aside) = Claim::now(path) else {
        return false;
    };
    if fs::rename(path, aside.path()).is_err() {
        return false;
    }
    let aside = aside.keep();
    if Held::at(&aside) == Some(held) && fs::remove_file(&aside).is_ok() {
        return true;
    }
    // Back, unless the disk has no links or a program has saved another one there meanwhile, which a link never takes the place of.
    if fs::hard_link(&aside, path).is_ok() {
        _ = fs::remove_file(&aside);
    }
    false
}

/// What the disk says of a file there. A link isn't followed, and is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    since: SystemTime,
    length: u64,
}

impl Held {
    fn at(path: &Path) -> Option<Self> {
        let metadata = fs::symlink_metadata(path).ok()?;
        let since = metadata.modified().ok()?;
        metadata.is_file().then_some(Self {
            since,
            length: metadata.len(),
        })
    }
}

/// Whether `path` is named as [`Claim`] names a file for `at`: as it is, or with a number.
fn is_called(path: &Path, at: &Path) -> bool {
    let text = |it: Option<&std::ffi::OsStr>| it.unwrap_or_default().to_string_lossy().into_owned();
    let numbered = || {
        let (stem, of) = (text(path.file_stem()), text(at.file_stem()));
        let number = stem.strip_prefix(&of)?.strip_prefix(" (")?;
        let number = number.strip_suffix(')')?;
        Some(!number.is_empty() && number.bytes().all(|it| it.is_ascii_digit()))
    };
    let is_same = path.file_name() == at.file_name();
    is_same || (path.extension() == at.extension() && numbered() == Some(true))
}

fn digest_of(path: &Path) -> Result<Digest, Error> {
    let failed = |error| failed("read", path, &error);
    let mut file = File::open(path).map_err(failed)?;
    let (mut digest, mut block) = (Hasher::new(), vec![0; BLOCK]);
    loop {
        match file.read(&mut block) {
            Ok(0) => return Ok(digest.finish()),
            Ok(read) => digest.push(&block[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(failed(error)),
        }
    }
}

/// Sets a copy's time to now, by which it is cleared. Its bytes are only for reading, and its time isn't.
fn note_use(path: &Path) -> io::Result<()> {
    let mut options = File::options();
    #[cfg(not(windows))]
    options.read(true);
    #[cfg(windows)]
    {
        /// `FILE_WRITE_ATTRIBUTES`.
        const ATTRIBUTES: u32 = 0x100;
        std::os::windows::fs::OpenOptionsExt::access_mode(&mut options, ATTRIBUTES);
    }
    options.open(path)?.set_modified(SystemTime::now())
}

/// Makes the folder, and those around it, for this user alone where the system has users.
fn make_private(folder: &Path) -> Result<(), Error> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(folder)
        .map_err(|error| failed("make the folder", folder, &error))
}

/// Reads through what was fetched, whoever fetched it, and lets nobody write to it from then on.
fn seal(path: &Path, promise: &Promise) -> Result<(), Error> {
    if digest_of(path)? != promise.digest {
        return Err(Error::Corrupt("its digest is another".to_owned()));
    }
    lock(path).map_err(|error| failed("keep", path, &error))
}

/// Has it that nobody writes to it. One whose ask was let go of in the moment it came may lie there without.
fn lock(path: &Path) -> io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    #[cfg(unix)]
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o400);
    #[cfg(not(unix))]
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions)
}
