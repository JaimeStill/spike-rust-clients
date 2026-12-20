//! Settings in a file that several windows, and several versions of a program, share.
//!
//! The file is one JSON object. A change names its fields alone, and is made on the file as it is then, under a
//! lock, so two windows that change different things both keep theirs, and a field that only a newer version
//! knows stays. The file is replaced whole, so a crash leaves the one before. One that can't be read counts as
//! empty, and is put aside under another name before anything is written in its place.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::Error;
use crate::file::{failed, read_whole, write_whole};
use crate::runtime::blocking;

/// A few settings are far smaller than this.
const LIMIT: usize = 1 << 20;
/// A change takes a few milliseconds, so a lock held for longer is one that something else is wrong with.
const PATIENCE: Duration = Duration::from_secs(5);

/// The file settings are in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    path: PathBuf,
}

/// What settings hold, by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    held: Map<String, Value>,
    is_damaged: bool,
}

impl Values {
    /// The value called `name`, or `None` when there is none or it isn't what a `T` can be.
    pub fn get<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        T::deserialize(self.held.get(name)?).ok()
    }

    /// These with `value` called `name`, in the place of one already there. One that JSON can't hold changes
    /// nothing.
    pub fn with(mut self, name: &str, value: impl Serialize) -> Self {
        if let Ok(value) = serde_json::to_value(value) {
            self.held.insert(name.to_owned(), value);
        }
        self
    }

    /// Whether the file was there and couldn't be read, so that these are none of what it held.
    pub fn is_damaged(&self) -> bool {
        self.is_damaged
    }
}

impl Settings {
    /// Those in the file at `path`, which need not exist.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Reads them, and waits for the disk. It is for opening, before there is a window to hold up.
    pub fn read_now(&self) -> Result<Values, Error> {
        let bytes = match read_whole(&self.path, LIMIT) {
            Ok(None) => return Ok(Values::default()),
            Ok(Some(bytes)) => bytes,
            Err(Error::TooLarge { .. }) => Vec::new(),
            Err(error) => return Err(error),
        };
        let held = serde_json::from_slice(&bytes);
        Ok(Values {
            is_damaged: held.is_err(),
            held: held.unwrap_or_default(),
        })
    }

    /// Reads them.
    pub async fn read(&self) -> Result<Values, Error> {
        let settings = self.clone();
        blocking(move || settings.read_now()).await
    }

    /// Puts `changes` in the file beside what is in it by now, and gives all of it. Dropping this doesn't stop
    /// a write that has begun.
    pub async fn change(&self, changes: Values) -> Result<Values, Error> {
        let settings = self.clone();
        blocking(move || settings.change_now(changes)).await
    }

    fn change_now(&self, changes: Values) -> Result<Values, Error> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|error| failed("write", &self.path, &error))?;
        }
        // The settings' own file is replaced, so a lock on it would be one on the file before.
        let _lock = lock(&self.path.with_extension("lock"))?;
        let mut values = self.read_now()?;
        if values.is_damaged {
            let aside = self.path.with_extension("damaged");
            fs::rename(&self.path, &aside)
                .map_err(|error| failed("put aside", &self.path, &error))?;
            values.is_damaged = false;
        }
        values.held.extend(changes.held);
        let detail = |error: serde_json::Error| Error::File(error.to_string());
        let text = serde_json::to_vec_pretty(&values.held).map_err(detail)?;
        write_whole(&self.path, &text)?;
        Ok(values)
    }
}

fn lock(path: &Path) -> Result<File, Error> {
    let mut options = File::options();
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
