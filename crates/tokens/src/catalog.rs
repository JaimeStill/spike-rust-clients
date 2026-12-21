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
use crate::sets::{Choice, DEFAULT, Families, Resolved, Sets};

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
    /// How many of those it adds to the set it extends, its baseline: [`Warnings::added`].
    pub added: usize,
}

/// Where a palette fails the check, in both schemes, split as a linter splits against its baseline: the set it is
/// laid over, the one it extends or else the default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Warnings {
    /// The set it is laid over, by name: `default` where it names none.
    pub baseline: String,
    /// The set it names to extend, where that is missing or refused and the default stands in for the whole set.
    pub missing: Option<String>,
    /// Those the set adds: failures its baseline hasn't, or has and it makes worse.
    pub added: Vec<(Scheme, Finding)>,
    /// Those it keeps from its baseline, no worse.
    pub inherited: Vec<(Scheme, Finding)>,
}

/// The warnings of the palette of this name, against the set it extends.
fn warnings(sets: &Sets, name: &str) -> Warnings {
    let parent = sets.extends(name).unwrap_or(DEFAULT);
    let is_there = parent == DEFAULT || sets.is_read(parent);
    let baseline = if is_there { parent } else { DEFAULT };
    let mut found = Warnings {
        baseline: baseline.to_owned(),
        missing: (!is_there).then(|| parent.to_owned()),
        ..Warnings::default()
    };
    for scheme in [Scheme::Light, Scheme::Dark] {
        let findings = |palette: &str| {
            let choice = Choice {
                palette,
                ..Choice::default()
            };
            sets.resolve(&choice, scheme).findings
        };
        let before = findings(baseline);
        for finding in findings(name) {
            let is_kept = before.iter().any(|it| finding.is_kept_from(it));
            let to = if is_kept {
                &mut found.inherited
            } else {
                &mut found.added
            };
            to.push((scheme, finding));
        }
    }
    found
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
            for (name, origin, file) in files(folder, &mut notices) {
                if name == DEFAULT {
                    notices.push(Notice {
                        file: origin,
                        line: None,
                        problem: Problem::Reserved,
                    });
                    continue;
                }
                match file {
                    Ok(bytes) => sets.insert(&name, &origin, &bytes),
                    Err(problem) => {
                        let line = None;
                        sets.refuse(
                            &name,
                            Notice {
                                file: origin,
                                line,
                                problem,
                            },
                        );
                    }
                }
                sources.retain(|(known, _)| *known != name);
                sources.push((name, *source));
            }
        }
        sources.sort();
        let listed = sources
            .into_iter()
            .map(|(name, source)| {
                let families = sets.families(&name).unwrap_or_default();
                let found = if source == Source::Shipped || !families.palette {
                    Warnings::default()
                } else {
                    warnings(&sets, &name)
                };
                Listed {
                    notices: sets.told(&name),
                    name,
                    source,
                    families,
                    findings: found.added.len() + found.inherited.len(),
                    added: found.added.len(),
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

    /// What was wrong with a folder as a whole: more files than are read, or one named
    /// `default`, which is passed over.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// Resolves a choice for one scheme, as [`Sets::resolve`] does.
    pub fn resolve(&self, choice: &Choice<'_>, scheme: Scheme) -> Resolved {
        self.sets.resolve(choice, scheme)
    }

    /// Where a palette fails the check in both schemes, against the set it extends.
    pub fn warnings(&self, name: &str) -> Warnings {
        warnings(&self.sets, name)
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

/// What a folder gives of one set file: its bytes, at most one past the limit, or why it can't be
/// read.
type File = Result<Vec<u8>, Problem>;

/// The set files in `folder`: each name, the origin its notices give, and its bytes or why it
/// can't be read. Only regular files are opened, so that a pipe or a device named `*.toml` can't
/// hold the reader; one too large is refused by its size, unread. A folder is named by its own
/// name alone, never its path, which holds the person's home.
fn files(folder: &Path, notices: &mut Vec<Notice>) -> Vec<(String, String, File)> {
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
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned());
        notices.push(Notice {
            file: format!("the folder {}", name.unwrap_or_default()),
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
            (name, origin, file(&path))
        })
        .collect()
}

/// One file's bytes, or why it can't be read.
fn file(path: &Path) -> File {
    let unopenable = |error: std::io::Error| Problem::Unopenable {
        reason: error.kind().to_string(),
    };
    // Followed through a link, as the file it names.
    let meta = fs::metadata(path).map_err(unopenable)?;
    if !meta.is_file() {
        return Err(Problem::NotAFile);
    }
    if meta.len() > MAX_BYTES as u64 {
        let bytes = usize::try_from(meta.len()).unwrap_or(usize::MAX);
        return Err(Problem::TooLarge { bytes });
    }
    let mut bytes = Vec::new();
    let read =
        fs::File::open(path).and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes));
    read.map_err(unopenable)?;
    Ok(bytes)
}
