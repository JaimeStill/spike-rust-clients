//! Keeps the catalog and the last resolved set, and makes the [`Theme`] a frame draws with.
//!
//! **Owns** nothing: the catalog is read from the sets' sources, and the choice is the caller's,
//! from the person's settings. **Derives** each frame's theme through [`Theme::new`]. **Keeps**
//! the last [`Resolved`], since resolving takes up to about 1 ms in a release build
//! (`cargo run --release -p native-tokens --example resolve_time`, 0.95 ms for Catppuccin light)
//! and a frame has 16; it is stale when the choice, the scheme, or the catalog changes, and only
//! then made again. A width or a text size only works the lengths out again.

use std::path::PathBuf;

use native_tokens::{Catalog, Choice, Notice, Resolved, Scheme, Source};

use crate::Theme;

/// What a person wants the screen to look like: the three sets by name, the scheme, and the text
/// size in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    /// The set whose colors are used.
    pub palette: String,
    /// The set whose spaces are used.
    pub space: String,
    /// The set whose type is used.
    pub letters: String,
    /// Light or dark, as the setting or the system has it.
    pub scheme: Scheme,
    /// The text size, in pixels.
    pub text: f32,
}

/// The catalog, and the theme last made from it.
#[derive(Debug)]
pub struct Themes {
    catalog: Catalog,
    folders: Vec<(Source, PathBuf)>,
    kept: Option<(Wanted, Resolved)>,
}

impl Themes {
    /// The sets shipped and in `folders`, given from the lowest precedence up.
    ///
    /// # Errors
    ///
    /// The shipped default's notice, which only a broken build can cause.
    pub fn read(folders: Vec<(Source, PathBuf)>) -> Result<Self, Notice> {
        Ok(Self {
            catalog: Catalog::read(&folders)?,
            folders,
            kept: None,
        })
    }

    /// The sets there are.
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Reads the folders again, as when a person opens the list of sets, so that a file added
    /// since shows. The kept set is made again at the next frame.
    pub fn read_again(&mut self) {
        if let Ok(catalog) = Catalog::read(&self.folders) {
            self.catalog = catalog;
            self.kept = None;
        }
    }

    /// The theme for what is wanted, in a window `width` pixels wide. With it, when the sets it
    /// comes from were resolved again for it, what the reader should be told of them and of the folders they were read from, formatted
    /// once: `Some(None)` when nothing is wrong, `Some(Some(text))` for those missing or damaged,
    /// and `None` when nothing changed since, so that a notice a person dismissed stays so.
    pub fn theme(&mut self, wanted: &Wanted, width: f32) -> (Theme, Option<Option<String>>) {
        let is_kept = self.kept.as_ref().is_some_and(|(kept, ..)| {
            (&kept.palette, &kept.space, &kept.letters, kept.scheme)
                == (
                    &wanted.palette,
                    &wanted.space,
                    &wanted.letters,
                    wanted.scheme,
                )
        });
        if !is_kept {
            self.kept = None;
        }
        let mut told = None;
        let catalog = &self.catalog;
        let (_, resolved) = self.kept.get_or_insert_with(|| {
            let choice = Choice {
                palette: &wanted.palette,
                space: &wanted.space,
                letters: &wanted.letters,
            };
            let resolved = catalog.resolve(&choice, wanted.scheme);
            // What was wrong with the folders, such as a file named `default`, and with these sets.
            let notices = catalog.notices().iter().chain(&resolved.notices);
            let lines: Vec<String> = notices.map(ToString::to_string).collect();
            let text = (!lines.is_empty()).then(|| lines.join("\n"));
            told = Some(text);
            (wanted.clone(), resolved)
        });
        (Theme::new(resolved, wanted.text, width), told)
    }
}
