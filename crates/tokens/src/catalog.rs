//! The catalog: every set a program can offer, from three sources, each named by where it came
//! from.
//!
//! The shipped sets lie lowest, then the system's folders, then the person's own data folder: a
//! name found in a higher source shadows the lower. The installation is never written; the
//! catalog only reads. Each folder is read for its `*.toml` files, at most [`MAX_FILES`] of them
//! by name, each at most [`MAX_BYTES`](crate::MAX_BYTES). A file that can't be read is listed
//! with the notice that says why, so that choosing it says so; a person's palette that fails
//! the check is listed and used, with its warnings.
//!
//! **Owns** nothing but the list, which it derives from the folders and the shipped sets; it is
//! stale when a folder changes, and a caller reads it again when a person opens the list.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::check::Finding;
use crate::names::Scheme;
use crate::set::{MAX_BYTES, Notice, Problem};
use crate::sets::{Choice, Families, Resolved, Sets};

/// The most set files read from one folder.
pub const MAX_FILES: usize = 32;

/// Where a set comes from, from the lowest precedence up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// Built into the program.
    Shipped,
    /// Installed on the system, for every person.
    System,
    /// Added by the person, to the program's data folder.
    Person,
}

/// One set the catalog offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// Its name, which a setting holds: the file's name without `.toml`.
    pub name: String,
    /// Where the set of this name comes from; a lower source's set of the same name is shadowed.
    pub source: Source,
    /// Which settings offer it; none for a set that is refused.
    pub families: Families,
    /// Why it was refused, or what in it was ignored.
    pub notices: Vec<Notice>,
    /// Where its palette fails the check, in each scheme: warnings, since it is still used. Only
    /// for a person's or the system's sets; the shipped sets are tested instead.
    pub findings: usize,
}

/// Every set a program can offer.
#[derive(Clone, Debug)]
pub struct Catalog {
    sets: Sets,
    listed: Vec<Listed>,
    notices: Vec<Notice>,
}

impl Catalog {
    /// The shipped sets, then those in each folder of `folders`, given from the lowest precedence
    /// up: the system's, then the person's. A folder that doesn't exist holds no sets.
    ///
    /// # Errors
    ///
    /// The shipped default's notice, as [`Sets::shipped`] gives it, which only a broken build
    /// can cause.
    pub fn read(folders: &[(Source, PathBuf)]) -> Result<Self, Notice> {
        let mut sets = Sets::shipped()?;
        let mut sources: Vec<(String, Source)> = sets
            .names()
            .map(|n| (n.to_owned(), Source::Shipped))
            .collect();
        let mut notices = Vec::new();
        for (source, folder) in folders {
            for (name, origin, bytes) in files(folder, &mut notices) {
                sets.insert(&name, &origin, &bytes);
                sources.retain(|(known, _)| *known != name);
                sources.push((name, *source));
            }
        }
        sources.sort();
        let listed = sources
            .into_iter()
            .map(|(name, source)| {
                let families = sets.families(&name).unwrap_or_default();
                let findings = if source == Source::Shipped || !families.palette {
                    0
                } else {
                    let choice = Choice {
                        palette: &name,
                        ..Choice::default()
                    };
                    [Scheme::Light, Scheme::Dark]
                        .into_iter()
                        .map(|scheme| sets.resolve(&choice, scheme).findings.len())
                        .sum()
                };
                Listed {
                    notices: sets.notices(&name).to_vec(),
                    name,
                    source,
                    families,
                    findings,
                }
            })
            .collect();
        Ok(Self {
            sets,
            listed,
            notices,
        })
    }

    /// Every set, by name.
    pub fn list(&self) -> &[Listed] {
        &self.listed
    }

    /// The set of this name.
    pub fn get(&self, name: &str) -> Option<&Listed> {
        self.listed.iter().find(|l| l.name == name)
    }

    /// What was wrong with a folder as a whole: more files than are read.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// Resolves a choice for one scheme, as [`Sets::resolve`] does.
    pub fn resolve(&self, choice: &Choice<'_>, scheme: Scheme) -> Resolved {
        self.sets.resolve(choice, scheme)
    }

    /// The failing pairs of a palette in one scheme.
    pub fn findings(&self, name: &str, scheme: Scheme) -> Vec<Finding> {
        let choice = Choice {
            palette: name,
            ..Choice::default()
        };
        self.sets.resolve(&choice, scheme).findings
    }
}

/// The set files in `folder`: each name, the origin its notices give, and its bytes, at most one
/// past the limit, so that one too large is refused as such without being read whole.
fn files(folder: &Path, notices: &mut Vec<Notice>) -> Vec<(String, String, Vec<u8>)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let is_set = path.extension().is_some_and(|e| e == "toml");
            let name = path.file_stem()?.to_str()?.to_owned();
            (is_set && !name.is_empty()).then_some((name, path))
        })
        .collect();
    found.sort();
    if found.len() > MAX_FILES {
        notices.push(Notice {
            file: folder.display().to_string(),
            line: None,
            problem: Problem::TooManyFiles {
                files: found.len(),
                limit: MAX_FILES,
            },
        });
        found.truncate(MAX_FILES);
    }
    found
        .into_iter()
        .map(|(name, path)| {
            let origin = format!("{name}.toml");
            let mut bytes = Vec::new();
            let read = fs::File::open(&path)
                .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes));
            if read.is_err() {
                // A file that can't be opened is read as no text, and refused as such.
                bytes = vec![0xff];
            }
            (name, origin, bytes)
        })
        .collect()
}
