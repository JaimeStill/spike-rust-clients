//! Keeps the catalog and the last resolved set, and makes the [`Theme`] a frame draws with.
//!
//! **Owns** nothing: the catalog is read from the sets' sources, and the choice is the caller's,
//! from the person's settings. **Derives** each frame's theme through [`Theme::new`]. **Keeps**
//! the last [`Resolved`], and the last text of what was wrong with it, since resolving takes up to about 1 ms in a release build
//! (`cargo run --release -p native-tokens --example resolve_time`, 0.95 ms for Catppuccin light)
//! and a frame has 16; it is stale when the choice, the scheme, or the catalog changes, and only
//! then made again. A width or a text size only works the lengths out again.
//!
//! Its interface (C15): the theme is a Query, [`Themes::theme`], which gives the same theme for the same choice
//! and catalog however often it is asked; reading the folders again is a Command, [`Themes::read_again`]; and what
//! is wrong with the sets is an Event, [`Look`], raised when the sets are resolved anew and it reads otherwise
//! than the last one raised, and taken with [`Themes::events`].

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

/// An Event: what is wrong with the sets the theme comes from, and the folders they are read from, changed.
/// `None` says nothing is wrong any more; a text names each set missing or damaged, and what stood in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look(pub Option<String>);

/// The catalog, and the theme last made from it.
#[derive(Debug)]
pub struct Themes {
    catalog: Catalog,
    folders: Vec<(Source, PathBuf)>,
    kept: Option<(Wanted, Resolved)>,
    /// What the last [`Look`] said, or `None` before the first.
    raised: Option<Option<String>>,
    events: Vec<Look>,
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
            raised: None,
            events: Vec::new(),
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

    /// The theme for what is wanted, in a window `width` pixels wide: the same for the same choice and catalog,
    /// however often it is asked. Resolving the sets anew may raise a [`Look`].
    pub fn theme(&mut self, wanted: &Wanted, width: f32) -> Theme {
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
        let catalog = &self.catalog;
        let mut found = None;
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
            found = Some((!lines.is_empty()).then(|| lines.join("\n")));
            (wanted.clone(), resolved)
        });
        let theme = Theme::new(resolved, wanted.text, width);
        if let Some(text) = found
            && self.raised.as_ref() != Some(&text)
        {
            self.raised = Some(text.clone());
            self.events.push(Look(text));
        }
        theme
    }

    /// The Events raised since this was last asked, oldest first.
    pub fn events(&mut self) -> Vec<Look> {
        std::mem::take(&mut self.events)
    }
}
