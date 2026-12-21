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
//! and catalog however often it is asked, and raises nothing. Choosing what is wanted, [`Themes::choose`], and
//! reading the folders again, [`Themes::read_again`], are Commands, which resolve the sets. What is wrong with
//! them is an Event, [`Look`], which a resolve raises when it reads otherwise than the last one raised, taken with
//! [`Themes::events`].

use std::path::PathBuf;

use native_tokens::{Catalog, Choice, Hue, Notice, Resolved, Role, Scheme, Source};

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
/// `None` says nothing is wrong any more; a text names each set missing or damaged, and what stood in, and how many
/// warnings the chosen palette adds to the set it extends, a sentence each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look(pub Option<String>);

/// The catalog, and the theme last made from it.
#[derive(Debug)]
pub struct Themes {
    catalog: Catalog,
    folders: Vec<(Source, PathBuf)>,
    kept: Option<(Wanted, Resolved)>,
    /// The roles the app states over every palette's.
    roles: Vec<(Role, Hue)>,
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
            roles: Vec::new(),
            raised: None,
            events: Vec::new(),
        })
    }

    /// The sets there are.
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// States roles over every palette's, as an app's own CSS layer sets a hook over its theme's, such as the
    /// client's accent; the kept choice is resolved again with them, which may raise a [`Look`]. A Command.
    pub fn state(&mut self, roles: &[(Role, Hue)]) {
        roles.clone_into(&mut self.roles);
        if let Some((wanted, _)) = self.kept.take() {
            self.choose(&wanted);
        }
    }

    /// Reads the folders again, as when a person opens the list of sets or a file of them changed, so that a file
    /// added since shows; the kept choice is resolved again from them, which may raise a [`Look`]. A Command.
    pub fn read_again(&mut self) {
        if let Ok(catalog) = Catalog::read(&self.folders) {
            self.catalog = catalog;
            if let Some((wanted, _)) = self.kept.take() {
                self.choose(&wanted);
            }
        }
    }

    /// Takes what the person wants now, and resolves the sets for it when the sets or the scheme changed, which
    /// may raise a [`Look`]. A text size or a width alone changes nothing here. A Command; asked again with the
    /// same choice, it does nothing.
    pub fn choose(&mut self, wanted: &Wanted) {
        if self
            .kept
            .as_ref()
            .is_some_and(|(kept, _)| is_same(kept, wanted))
        {
            return;
        }
        let (resolved, text) = resolve(&self.catalog, wanted, &self.roles);
        self.kept = Some((wanted.clone(), resolved));
        if self.raised.as_ref() != Some(&text) {
            self.raised = Some(text.clone());
            self.events.push(Look(text));
        }
    }

    /// The theme for what is wanted, in a window `width` pixels wide: a Query, the same for the same choice and
    /// catalog however often it is asked, and raising nothing. It is drawn from the set [`choose`](Self::choose)
    /// keeps; a choice not chosen first is resolved for this answer alone, at the cost of a resolve.
    pub fn theme(&self, wanted: &Wanted, width: f32) -> Theme {
        match &self.kept {
            Some((kept, resolved)) if is_same(kept, wanted) => {
                Theme::new(resolved, wanted.text, width)
            }
            _ => Theme::new(
                &resolve(&self.catalog, wanted, &self.roles).0,
                wanted.text,
                width,
            ),
        }
    }

    /// Every family stack a set of the catalog states, `font.body`, `font.ui` and `font.code`, once each: what the
    /// fonts are resolved for, so that a backend has faces for whichever set a person chooses.
    pub fn stacks(&self) -> Vec<Vec<String>> {
        let mut all: Vec<Vec<String>> = Vec::new();
        let sets = self.catalog.list().iter().filter(|it| it.families.letters);
        let names = std::iter::once(native_tokens::DEFAULT).chain(sets.map(|it| it.name.as_str()));
        for name in names {
            let choice = Choice {
                letters: name,
                ..Choice::default()
            };
            let letters = self.catalog.resolve(&choice, Scheme::Light).letters;
            for stack in [letters.ui, letters.body, letters.code] {
                if !all.contains(&stack) {
                    all.push(stack);
                }
            }
        }
        all
    }

    /// The Events raised since this was last asked, oldest first.
    pub fn events(&mut self) -> Vec<Look> {
        std::mem::take(&mut self.events)
    }
}

/// Whether two wants resolve alike: the same sets and scheme, whatever their text size.
fn is_same(kept: &Wanted, wanted: &Wanted) -> bool {
    (&kept.palette, &kept.space, &kept.letters, kept.scheme)
        == (
            &wanted.palette,
            &wanted.space,
            &wanted.letters,
            wanted.scheme,
        )
}

/// The sets `wanted` names, resolved from `catalog`, and what is wrong with them and with the folders, such as a
/// file named `default`: `None` when nothing is.
fn resolve(
    catalog: &Catalog,
    wanted: &Wanted,
    roles: &[(Role, Hue)],
) -> (Resolved, Option<String>) {
    let choice = Choice {
        palette: &wanted.palette,
        space: &wanted.space,
        letters: &wanted.letters,
        roles,
    };
    let resolved = catalog.resolve(&choice, wanted.scheme);
    let notices = catalog.notices().iter().chain(&resolved.notices);
    let mut lines: Vec<String> = notices.map(ToString::to_string).collect();
    let listed = catalog.get(&wanted.palette);
    // Those it adds to the set it extends: what it keeps of that set's it didn't cause, and Settings lists apart.
    if let Some(count) = listed.map(|it| it.added).filter(|count| *count > 0) {
        let palette = &wanted.palette;
        lines.push(format!(
            "{palette} adds {count} warnings, listed in Settings"
        ));
    }
    // Each a sentence, so that lines joined read as sentences.
    let lines: Vec<String> = lines.into_iter().map(|line| format!("{line}.")).collect();
    let text = (!lines.is_empty()).then(|| lines.join("\n"));
    (resolved, text)
}
