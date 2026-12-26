//! Files a person picked to send, and files that are written whole or not at all.
//!
//! No future here blocks the thread that polls it, and none holds more than a block of a file at once.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crate::digest::{Digest, Hasher};
use crate::runtime::blocking;
use native_core::error::Error;

/// How much of a file is read, digested, and checked at once.
pub(crate) const BLOCK: usize = 4 << 20;

/// A file to send, held open, so that a file deleted or replaced under its name is still sent as it was
/// picked. One that is written to or cut while it is sent is found out, with [`Error::FileChanged`].
#[derive(Debug, Clone)]
pub struct Source {
    file: Arc<File>,
    path: PathBuf,
    name: String,
    stamp: Stamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    length: u64,
    modified: Option<SystemTime>,
}

impl Source {
    /// Opens the file at `path`. Anything but a file, such as a folder, is [`Error::File`].
    pub async fn open(path: &Path) -> Result<Self, Error> {
        let path = path.to_owned();
        blocking(move || {
            let failed = |error| failed("read", &path, &error);
            // A pipe would hold its opener until somebody writes to it, so the kind is known first.
            if !fs::metadata(&path).map_err(failed)?.is_file() {
                return Err(Error::File(format!("{} isn't a file", path.display())));
            }
            let file = File::open(&path).map_err(failed)?;
            let stamp = stamp(&file).map_err(failed)?;
            let name = path.file_name().unwrap_or_default();
            Ok(Self {
                file: Arc::new(file),
                name: name.to_string_lossy().into_owned(),
                path,
                stamp,
            })
        })
        .await
    }

    /// Its name, without where it is.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its length in bytes when it was opened.
    pub fn length(&self) -> u64 {
        self.stamp.length
    }

    /// Reads the file through, `read` being told how far it is after each block. It fails where the file isn't as it was when
    /// it was opened.
    pub(crate) async fn print(&self, read: impl Fn(u64)) -> Result<Print, Error> {
        let print = self.print_as_read(read).await?;
        self.check().await?;
        Ok(print)
    }

    /// As [`print`](Self::print), for one who goes by the bytes that were read alone, whoever sets the file's time meanwhile.
    pub(crate) async fn print_as_read(&self, read: impl Fn(u64)) -> Result<Print, Error> {
        let mut whole = Hasher::new();
        let mut blocks = Vec::new();
        for index in 0..self.length().div_ceil(BLOCK as u64) {
            let bytes = self.block(index).await?;
            let (block, rest) = blocking(move || {
                whole.push(&bytes);
                Ok((Digest::of(&bytes), whole))
            })
            .await?;
            whole = rest;
            blocks.push(block);
            read(self.length().min((index + 1) * BLOCK as u64));
        }
        Ok(Print {
            whole: whole.finish(),
            blocks,
        })
    }

    /// The bytes from `at` to the end of its block, as `print` has them.
    pub(crate) async fn rest_of_block(&self, print: &Print, at: u64) -> Result<Vec<u8>, Error> {
        let index = at / BLOCK as u64;
        let promised = usize::try_from(index)
            .ok()
            .and_then(|index| print.blocks.get(index).copied());
        let mut bytes = self.block(index).await?;
        let skipped = usize::try_from(at % BLOCK as u64).unwrap_or(BLOCK);
        blocking(move || {
            if Some(Digest::of(&bytes)) != promised {
                return Err(Error::FileChanged);
            }
            Ok(bytes.split_off(skipped.min(bytes.len())))
        })
        .await
    }

    /// Whether the file is as it was when it was opened, as far as its length and its time of change say.
    pub(crate) async fn check(&self) -> Result<(), Error> {
        let source = self.clone();
        blocking(move || {
            let now = stamp(&source.file).map_err(|error| failed("read", &source.path, &error))?;
            if now == source.stamp {
                Ok(())
            } else {
                Err(Error::FileChanged)
            }
        })
        .await
    }

    async fn block(&self, index: u64) -> Result<Vec<u8>, Error> {
        let source = self.clone();
        blocking(move || {
            let at = index * BLOCK as u64;
            let length = source.length().saturating_sub(at).min(BLOCK as u64);
            let mut bytes = vec![0; usize::try_from(length).unwrap_or(BLOCK)];
            match read_at(&source.file, &mut bytes, at) {
                Ok(()) => Ok(bytes),
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                    Err(Error::FileChanged)
                }
                Err(error) => Err(failed("read", &source.path, &error)),
            }
        })
        .await
    }
}

/// A name that is this program's to write a file under. An empty file holds it until then, as a browser's does, so that
/// nothing else that is written meanwhile gets the same one, and goes with this unless it is [kept](Self::keep).
#[derive(Debug)]
pub struct Claim {
    path: Option<PathBuf>,
}

impl Claim {
    /// Claims `path`, or where something is there already, the first beside it with a number that isn't taken: "a (1).txt".
    /// The folder for it is made where it isn't there, as a browser makes the one it downloads into, but none around that:
    /// what is missing then is a disk, more likely.
    pub async fn of(path: PathBuf) -> Result<Self, Error> {
        blocking(move || Self::now(&path)).await
    }

    /// The same, on a thread that may wait.
    pub(crate) fn now(path: &Path) -> Result<Self, Error> {
        /// How many names are tried. After those it is told as a folder that is full.
        const MOST: u32 = 1000;
        if let Some(folder) = path.parent().filter(|it| !it.is_dir())
            && let Err(error) = fs::create_dir(folder)
            && error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(failed("make the folder", folder, &error));
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let ending = path.extension().map(|it| format!(".{}", it.display()));
        let ending = ending.unwrap_or_default();
        let numbered = (1..=MOST).map(|it| path.with_file_name(format!("{stem} ({it}){ending}")));
        for name in std::iter::once(path.to_owned()).chain(numbered) {
            match fs::File::create_new(&name) {
                Ok(_) => return Ok(Self { path: Some(name) }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(failed("make", &name, &error)),
            }
        }
        Err(Error::File(format!(
            "{} is there {MOST} times",
            path.display()
        )))
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        self.path.as_deref().unwrap_or(Path::new(""))
    }

    /// Leaves what is there now, and says where.
    pub fn keep(mut self) -> PathBuf {
        self.path.take().unwrap_or_default()
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Some(path) = &self.path {
            // What can't be removed is an empty file in the person's folder, and nothing to tell them of.
            let _ = fs::remove_file(path);
        }
    }
}

/// What a file holds, block by block, so that each can be checked as it is read again.
#[derive(Debug)]
pub(crate) struct Print {
    pub(crate) whole: Digest,
    blocks: Vec<Digest>,
}

fn stamp(file: &File) -> io::Result<Stamp> {
    let metadata = file.metadata()?;
    Ok(Stamp {
        length: metadata.len(),
        modified: metadata.modified().ok(),
    })
}

#[cfg(unix)]
fn read_at(file: &File, bytes: &mut [u8], at: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, bytes, at)
}

#[cfg(windows)]
fn read_at(file: &File, mut bytes: &mut [u8], mut at: u64) -> io::Result<()> {
    while !bytes.is_empty() {
        match std::os::windows::fs::FileExt::seek_read(file, bytes, at)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            read => {
                bytes = &mut bytes[read..];
                at += read as u64;
            }
        }
    }
    Ok(())
}

/// Sets a file's time to now, for what is cleared by when it was used. That takes no right to write into it.
pub(crate) fn note_use(path: &Path) -> io::Result<()> {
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

/// The end of a file's name while it is half written.
const PARTIAL: &str = ".part";

/// A name beside `to` for what will be there, which nothing had before and nothing gets again.
pub(crate) fn beside(to: &Path) -> Result<PathBuf, Error> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let Some(start) = start_of(to) else {
        return Err(Error::File(format!("{} has no name", to.display())));
    };
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let since = since.unwrap_or_default().as_nanos();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    Ok(to.with_file_name(format!("{start}{process}-{since}-{count}{PARTIAL}")))
}

/// How the name of each file that [`beside`] names for `to` begins. A name may be as long as the system allows
/// already, so only its start is in there.
fn start_of(to: &Path) -> Option<String> {
    let name = to.file_name()?.to_string_lossy();
    let start: String = name.chars().take(32).collect();
    Some(format!(".{start}."))
}

/// Whether `path` is named as [`beside`] names a file, be it for `to` or, without one, for any.
pub(crate) fn is_partial(path: &Path, to: Option<&Path>) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let of = to.and_then(start_of);
    let name = match &of {
        Some(of) => name.strip_prefix(of.as_str()),
        None => name.strip_prefix('.').and_then(|name| {
            let (_, number) = name.strip_suffix(PARTIAL)?.rsplit_once('.')?;
            Some(&name[name.len() - PARTIAL.len() - number.len()..])
        }),
    };
    let number = name.and_then(|name| name.strip_suffix(PARTIAL));
    number.is_some_and(|it| {
        let is_number = |byte| matches!(byte, b'0'..=b'9' | b'-');
        !it.is_empty() && it.bytes().all(is_number)
    })
}

/// How long a lock is waited for. Each is held for one change, or while one program opens: a few milliseconds, and once more
/// than a second, for the last of eight that opened together on a machine with much else to do. The system lets go of it as its
/// holder ends, however that ends, so a longer wait is for one that is stuck. To wait costs a person a moment, some of it before
/// there is a window, and to give up costs them that what they do goes unnoted.
const PATIENCE: Duration = Duration::from_secs(5);

/// Takes the lock on `path`, which is made when there is none, and waits for it as long as [`PATIENCE`] says. It
/// is let go of with the file, however the program ends.
pub(crate) fn lock(path: &Path) -> Result<File, Error> {
    let mut options = OpenOptions::new();
    let options = options.create(true).truncate(false).write(true);
    let file = options
        .open(path)
        .map_err(|error| failed("lock", path, &error))?;
    let since = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if since.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => return Err(Error::Timeout),
            Err(TryLockError::Error(error)) => return Err(failed("lock", path, &error)),
        }
    }
}

/// What is in `folder`, in order.
pub(crate) fn entries(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut paths: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
    paths.sort();
    paths
}

/// A file under a name of its own until it is whole. Dropped before [`keep`](Self::keep), it is removed.
#[derive(Debug)]
pub struct Partial {
    file: Option<File>,
    path: PathBuf,
    to: PathBuf,
}

impl Partial {
    /// Begins a file that will be at `to`. It is written beside it, so that it can take its place at once,
    /// and where the system has users, only this one can read it.
    pub fn create(to: &Path) -> Result<Self, Error> {
        loop {
            match Self::create_at(beside(to)?, to) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                created => return created.map_err(|error| failed("write", to, &error)),
            }
        }
    }

    /// Begins one at `path`, which [`beside`] gave for `to`, and where nothing may be yet.
    pub(crate) fn create_at(path: PathBuf, to: &Path) -> io::Result<Self> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        Ok(Self {
            file: Some(options.open(&path)?),
            path,
            to: to.to_owned(),
        })
    }

    /// Gives it the permissions of the file it is to replace, when there is one, so that replacing a file
    /// doesn't change who may read it. A new file stays readable by this user alone.
    pub fn keep_permissions(&mut self) -> Result<(), Error> {
        let (Some(file), Ok(replaced)) = (&self.file, fs::metadata(&self.to)) else {
            return Ok(());
        };
        file.set_permissions(replaced.permissions())
            .map_err(|error| failed("write", &self.to, &error))
    }

    /// Adds `bytes` to it.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let Some(file) = &mut self.file else {
            return Ok(());
        };
        file.write_all(bytes)
            .map_err(|error| failed("write", &self.to, &error))
    }

    /// Puts it in its place, over what was there, once the disk has it. After a crash there is the old file or
    /// the new one, and never a part of either.
    pub fn keep(mut self) -> Result<(), Error> {
        let Some(file) = self.file.take() else {
            return Ok(());
        };
        let kept = file.sync_all();
        drop(file);
        let kept = kept.and_then(|()| fs::rename(&self.path, &self.to));
        if let Err(error) = kept {
            _ = fs::remove_file(&self.path);
            return Err(failed("write", &self.to, &error));
        }
        // The name is in the folder, which is written on its own. Windows can't do that, and does it itself.
        #[cfg(unix)]
        if let Some(folder) = self.to.parent()
            && let Ok(folder) = File::open(folder)
        {
            _ = folder.sync_all();
        }
        Ok(())
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        if self.file.take().is_some() {
            _ = fs::remove_file(&self.path);
        }
    }
}

/// Copies the file at `from` to `to`, whole or not at all, as [`Partial`] writes one.
pub async fn copy_whole(from: &Path, to: &Path) -> Result<(), Error> {
    let (from, to) = (from.to_owned(), to.to_owned());
    blocking(move || {
        let failed = |error| failed("read", &from, &error);
        let mut source = File::open(&from).map_err(failed)?;
        let mut partial = Partial::create(&to)?;
        let mut block = vec![0; BLOCK];
        loop {
            match io::Read::read(&mut source, &mut block) {
                Ok(0) => return partial.keep(),
                Ok(read) => partial.write(&block[..read])?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(failed(error)),
            }
        }
    })
    .await
}

/// Writes `bytes` as the whole of the file at `path`, as [`Partial`] does, and makes its folder if it has
/// none.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| failed("write", path, &error))?;
    }
    let mut partial = Partial::create(path)?;
    partial.write(bytes)?;
    partial.keep()
}

/// Reads the whole file at `path`, or `None` when there is none. One over `limit` bytes is refused.
pub fn read_whole(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, Error> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed("read", path, &error)),
    };
    let bytes = read_all(file, limit).map_err(|error| failed("read", path, &error))?;
    bytes.map(Some).ok_or(Error::TooLarge { limit })
}

/// All that `from` gives, or `None` when that is more than `limit` bytes, of which one more is read at the most.
pub(crate) fn read_all(from: impl io::Read, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let mut start = io::Read::take(from, limit as u64 + 1);
    io::Read::read_to_end(&mut start, &mut bytes)?;
    Ok(Some(bytes).filter(|it| it.len() <= limit))
}

pub(crate) fn failed(what: &str, path: &Path, error: &io::Error) -> Error {
    Error::File(format!(
        "can't {what} {}: {}",
        path.display(),
        in_words(error)
    ))
}

/// What went wrong as a person is told it: Rust adds the system's number to the system's own words.
fn in_words(error: &io::Error) -> String {
    let told = error.to_string();
    let number = error.raw_os_error().map(|it| format!(" (os error {it})"));
    let words = number.and_then(|number| told.strip_suffix(&number));
    words.unwrap_or(&told).to_owned()
}

const LONGEST_NAME: usize = 200;

/// A name a file can have on any system, made from one that came from elsewhere, or `fallback` when nothing is
/// left of it. It is one name and never a path, it holds no character that a system refuses or that shows the
/// name as another, and it isn't hidden. Its folder is for the person to choose.
pub fn safe_name(name: &str, fallback: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let is_allowed = |character: &char| {
        let is_format = matches!(*character, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{FEFF}');
        !character.is_control() && !is_format && !r#"<>:"|?*"#.contains(*character)
    };
    let kept: String = last.chars().filter(is_allowed).collect();
    let kept = kept.trim_start_matches(['.', ' ']);
    let (stem, ending) = match kept.rsplit_once('.') {
        Some((stem, ending)) if ending.len() <= 16 => (stem, format!(".{ending}")),
        _ => (kept, String::new()),
    };
    let room = LONGEST_NAME - ending.len();
    let cut = (0..=room).rev().find(|at| stem.is_char_boundary(*at));
    let stem = stem.get(..cut.unwrap_or(0)).unwrap_or(stem);
    let name = format!("{stem}{ending}");
    let name = name.trim_end_matches(['.', ' ']);
    // Windows takes these for devices, whatever ending follows.
    let device = name.split('.').next().unwrap_or_default().trim_end();
    let device = device.to_ascii_uppercase();
    let is_device = match device.as_bytes() {
        b"CON" | b"PRN" | b"AUX" | b"NUL" => true,
        [b'C', b'O', b'M', digit] | [b'L', b'P', b'T', digit] => digit.is_ascii_digit(),
        _ => false,
    };
    match name {
        "" => fallback.to_owned(),
        name if is_device => format!("_{name}"),
        name => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_system_says_comes_without_its_number() {
        let path = Path::new("/a");
        let says = |error: &io::Error| failed("read", path, error).in_log().to_string();
        let missing = io::Error::from_raw_os_error(2);
        assert!(missing.to_string().contains("os error 2"));
        assert!(!says(&missing).contains("os error"), "{}", says(&missing));
        assert!(says(&missing).starts_with("can't read /a: "));
        let own = io::Error::other("the end is missing");
        assert_eq!(says(&own), "can't read /a: the end is missing");
    }
}
