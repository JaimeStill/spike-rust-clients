//! Settings in a file that several windows, and several versions of a program, share.
//!
//! The file is one JSON object. A change names its fields alone, and is made on the file as it is then, under a
//! lock, so two windows that change different things both keep theirs, and a field that only a newer version
//! knows stays. The file is replaced whole, so a crash leaves the one before. One that can't be read counts as
//! empty, and is put aside under another name before anything is written in its place.
//!
//! The file owns its format number, as a schema version: it is kept under [`FORMAT_KEY`], which no value can be
//! called, so no change can name it. Values read from a file in an earlier format, or with none, are migrated
//! by the program's [`Format::migrate`] before anyone sees them, and the file is migrated the same way, before
//! the change is put beside its values, and stamped with the program's format, when a change is written. A later
//! version's format is never lowered, and its values are never migrated. Nor are those of a file whose format is
//! there and isn't one this program can read, such as `2.0` or `"2"`: it may be a later version's, so it is
//! written back as it was.
//!
//! How a change rewrites a person's file, decided in issue 41:
//!
//! - **[`FORMAT_KEY`] is the file's, not a setting's.** A program that names a setting so has made a mistake, which
//!   fails its tests: [`Values::with`] asserts it in a build with debug assertions. A build without them drops the
//!   value, so the file's format stays right.
//! - **The file is written whole, in one form:** its keys sorted, indented by two spaces, and ended with a newline.
//!   The same settings are always the same bytes. What a person wrote by hand is kept by name and value, and its
//!   order, spacing and comments are not: JSON has no comments, and the file is the program's to write.
//! - **Replacing the file keeps its permissions.** One that a person made readable by others stays so, and a new
//!   one is readable by its user alone.
//! - **`settings.lock` stays beside the file.** Whoever changes the settings locks it, and it is never removed:
//!   removing it would let one window lock a file another has just removed while a third locks a new one, so that
//!   two change the settings at once. Its name stays the same in every version, which all share it.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::file::{Partial, entries, failed, is_partial, lock, read_whole};
use crate::runtime::blocking;
use native_core::error::Error;

/// A few settings are far smaller than this.
const LIMIT: usize = 1 << 20;
/// A change takes a few milliseconds, so a lock held for longer is one that something else is wrong with.
const PATIENCE: Duration = Duration::from_secs(5);
/// The key the file keeps its format under, beside the values.
pub const FORMAT_KEY: &str = "format";

/// The file settings are in.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    path: PathBuf,
    format: Format,
}

/// The format a program keeps its settings in, and how it reads those of an earlier one.
#[derive(Debug, Clone, Copy)]
pub struct Format {
    /// The format number this program writes.
    pub number: u32,
    /// What values kept in the format given, lower than `number`, mean in this one; `None` for a file that has
    /// no format, which is also so for a file that is missing or damaged, whose values are then empty. It is
    /// applied on each read, and to the file's values before a change is put beside them. It can add and replace
    /// values, and can't remove one, since [`Values`] has no way to.
    pub migrate: fn(Option<u32>, Values) -> Values,
}

/// The format a file says it is in.
#[derive(Debug, Clone, PartialEq)]
enum Stamp {
    /// It says none.
    Absent,
    /// A format this program can read.
    Number(u32),
    /// One it can't, which is kept as it is.
    Unreadable(Value),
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
    /// nothing, and neither does one called [`FORMAT_KEY`], which is the file's own.
    ///
    /// # Panics
    ///
    /// With debug assertions, when `name` is [`FORMAT_KEY`]: no setting may be called so.
    pub fn with(mut self, name: &str, value: impl Serialize) -> Self {
        debug_assert_ne!(name, FORMAT_KEY, "the settings file's format is no setting");
        if name == FORMAT_KEY {
            return self;
        }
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

impl SettingsFile {
    /// Those in the file at `path`, which need not exist, kept in `format`.
    pub fn at(path: impl Into<PathBuf>, format: Format) -> Self {
        Self {
            path: path.into(),
            format,
        }
    }

    /// Reads them, migrated to this program's format, and waits for the disk. It is for opening, before there is
    /// a window to hold up.
    pub fn read_now(&self) -> Result<Values, Error> {
        let (values, format) = self.read_kept()?;
        Ok(self.migrated(values, &format))
    }

    /// The values as the file holds them, and its format.
    fn read_kept(&self) -> Result<(Values, Stamp), Error> {
        let bytes = match read_whole(&self.path, LIMIT) {
            Ok(None) => return Ok((Values::default(), Stamp::Absent)),
            Ok(Some(bytes)) => bytes,
            Err(Error::TooLarge { .. }) => Vec::new(),
            Err(error) => return Err(error),
        };
        let held: Result<Map<String, Value>, _> = serde_json::from_slice(&bytes);
        let is_damaged = held.is_err();
        let mut held = held.unwrap_or_default();
        let format = match held.remove(FORMAT_KEY) {
            None => Stamp::Absent,
            Some(kept) => match kept.as_u64().and_then(|it| u32::try_from(it).ok()) {
                Some(number) => Stamp::Number(number),
                None => Stamp::Unreadable(kept),
            },
        };
        Ok((Values { held, is_damaged }, format))
    }

    /// `values`, kept in `format`, as this program reads them.
    fn migrated(&self, values: Values, format: &Stamp) -> Values {
        let format = match format {
            Stamp::Absent => None,
            Stamp::Number(number) if *number < self.format.number => Some(*number),
            Stamp::Number(_) | Stamp::Unreadable(_) => return values,
        };
        let is_damaged = values.is_damaged;
        let mut migrated = (self.format.migrate)(format, values);
        migrated.is_damaged = is_damaged;
        migrated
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
        let _lock = lock(&self.path.with_extension("lock"), PATIENCE)?;
        // Nobody writes them without the lock, so one that is half written is one that a crash left.
        let beside = self.path.parent().map(entries).unwrap_or_default();
        for left in beside.iter().filter(|it| is_partial(it, Some(&self.path))) {
            _ = fs::remove_file(left);
        }
        let (values, format) = self.read_kept()?;
        let mut values = self.migrated(values, &format);
        if values.is_damaged {
            let aside = self.path.with_extension("damaged");
            fs::rename(&self.path, &aside)
                .map_err(|error| failed("put aside", &self.path, &error))?;
            values.is_damaged = false;
        }
        // Migrated first, so that the change, made in this program's format, holds over what migrating gives.
        values.held.extend(changes.held);
        // Raised to this program's, whose meaning the values now have, and never lowered below a later one's.
        let format = match format {
            Stamp::Absent => self.format.number.into(),
            Stamp::Number(number) => number.max(self.format.number).into(),
            Stamp::Unreadable(kept) => kept,
        };
        let mut kept = values.held.clone();
        kept.insert(FORMAT_KEY.to_owned(), format);
        let detail = |error: serde_json::Error| Error::File(error.to_string());
        let mut text = serde_json::to_vec_pretty(&kept).map_err(detail)?;
        text.push(b'\n');
        let mut partial = Partial::create(&self.path)?;
        partial.keep_permissions()?;
        partial.write(&text)?;
        partial.keep()?;
        Ok(values)
    }
}
