//! What a person chose about how the client looks and answers, which outlives it.
//!
//! The palette, the space, and the type each name a set of tokens: an open set, which a person
//! extends by adding files, so a setting holds a name and not a member of an enum. A name whose
//! set is missing is kept for when it returns. Which sets there are, and which stood in, is the
//! client's to say ([`Offered`]).

use std::path::Path;

use native_sdk::settings::{SettingsFile, Values};
use serde::{Deserialize, Serialize};

/// Declares the options of one choice, by the word each is kept as and the words a person reads.
macro_rules! options {
    ($(#[$about:meta])* $name:ident { $($(#[$what:meta])* $option:ident = $word:literal, $label:literal;)+ }) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name { $($(#[$what])* #[serde(rename = $word)] $option),+ }

        impl $name {
            /// All there are, in the order they show.
            pub const ALL: &[Self] = &[$(Self::$option),+];

            /// What a person reads.
            pub fn label(self) -> &'static str {
                match self { $(Self::$option => $label),+ }
            }
        }
    };
}

/// A set of tokens, by its name in the catalog: the file's name without `.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SetName(String);

impl SetName {
    /// The set called `name`.
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The set that every chain ends at.
    pub fn default_set() -> Self {
        Self::new("default")
    }

    /// The name kept, or `usual` where none is.
    fn read(values: &Values, key: &str, usual: &str) -> Self {
        let kept: Option<String> = values.get(key);
        match kept.as_deref() {
            None | Some("") => Self::new(usual),
            Some(name) => Self::new(name),
        }
    }
}

options! {
    /// Whether it is light or dark.
    Scheme {
        /// As the system is.
        #[default]
        System = "system", "System";
        /// Light.
        Light = "light", "Light";
        /// Dark.
        Dark = "dark", "Dark";
    }
}

options! {
    /// How large running text is.
    TextSize {
        /// 13 pixels.
        Small = "small", "Small";
        /// 15 pixels.
        #[default]
        Regular = "regular", "Regular";
        /// 18 pixels.
        Large = "large", "Large";
        /// 21 pixels.
        Larger = "larger", "Larger";
        /// 24 pixels: the largest that everything still has room for on the narrowest phone.
        Largest = "largest", "Largest";
    }
}

impl TextSize {
    /// Its size in pixels.
    pub fn pixels(self) -> f32 {
        match self {
            Self::Small => 13.0,
            Self::Regular => 15.0,
            Self::Large => 18.0,
            Self::Larger => 21.0,
            Self::Largest => 24.0,
        }
    }
}

/// The sets a person can choose from for each family, each by name and as a person reads it,
/// which the client reads from its catalog, the one owner of which sets there are. None are
/// offered until it does. A setting that names a set not among them shows as missing, and is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offered {
    /// Those that state colors.
    pub palettes: Vec<(SetName, String)>,
    /// Those that state spaces.
    pub spaces: Vec<(SetName, String)>,
    /// Those that state type.
    pub letters: Vec<(SetName, String)>,
    /// The palettes that fail the check, whose warnings the settings list.
    pub warned: Vec<SetName>,
}

options! {
    /// What becomes of a line of code that is too long.
    CodeLines {
        /// It goes on below.
        #[default]
        Wrap = "wrap", "Wrap";
        /// It scrolls.
        Scroll = "scroll", "Scroll";
    }
}

/// Everything there is to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The set whose colors are used.
    pub palette: SetName,
    /// Whether it is light or dark.
    pub scheme: Scheme,
    /// The set whose spaces are used.
    pub space: SetName,
    /// The set whose type is used.
    pub letters: SetName,
    /// How large running text is.
    pub text_size: TextSize,
    /// What becomes of long lines of code.
    pub code_lines: CodeLines,
    /// Whether a character alone is a shortcut. Those with Control, Alt, or Meta stay on.
    pub has_shortcuts: bool,
    /// Whether the side pane shows where there is room for it.
    pub shows_contexts: bool,
    /// The format they were kept in: 0 for those of a version before sets had names, which
    /// [`Settings::migrated`] moves on once, to [`Settings::FORMAT`].
    pub format: u32,
}

/// One choice.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Setting {
    /// For [`Settings::palette`].
    Palette(SetName),
    /// For [`Settings::scheme`].
    Scheme(Scheme),
    /// For [`Settings::space`].
    Space(SetName),
    /// For [`Settings::letters`].
    Letters(SetName),
    /// For [`Settings::text_size`].
    TextSize(TextSize),
    /// For [`Settings::code_lines`].
    CodeLines(CodeLines),
    /// For [`Settings::has_shortcuts`].
    Shortcuts(bool),
    /// For [`Settings::shows_contexts`].
    Contexts(bool),
    /// For [`Settings::format`]: kept once they are migrated.
    Format(u32),
}

impl Default for Settings {
    fn default() -> Self {
        Self::read(&Values::default())
    }
}

impl Settings {
    /// Those in `values`. One that is missing or can't be read is as it is for a person who never chose.
    pub fn read(values: &Values) -> Self {
        Self {
            palette: palette(values),
            scheme: values.get("scheme").unwrap_or_default(),
            space: SetName::read(values, "space", "default"),
            letters: SetName::read(values, "letters", "default"),
            text_size: values.get("text_size").unwrap_or_default(),
            code_lines: values.get("code_lines").unwrap_or_default(),
            has_shortcuts: values.get("shortcuts").unwrap_or(true),
            shows_contexts: values.get("contexts").unwrap_or(true),
            format: values
                .get("format")
                .unwrap_or_else(|| earlier_format(values)),
        }
    }

    /// These with one choice made otherwise.
    pub fn with(mut self, setting: Setting) -> Self {
        match setting {
            Setting::Palette(it) => self.palette = it,
            Setting::Scheme(it) => self.scheme = it,
            Setting::Space(it) => self.space = it,
            Setting::Letters(it) => self.letters = it,
            Setting::TextSize(it) => self.text_size = it,
            Setting::CodeLines(it) => self.code_lines = it,
            Setting::Shortcuts(it) => self.has_shortcuts = it,
            Setting::Contexts(it) => self.shows_contexts = it,
            Setting::Format(it) => self.format = it,
        }
        self
    }
}

impl Settings {
    /// The format these are kept in now.
    pub const FORMAT: u32 = 1;

    /// What settings kept in an earlier format become, once, with the format they are then kept
    /// in: a space `regular` and a type `mono`, words of the version before sets had names, are
    /// the set `default`. Each word under its own key alone, so a palette named `mono` stays
    /// chosen. Settings already in this format are kept as chosen, missing sets or not.
    pub fn migrated(&self) -> Vec<Setting> {
        if self.format >= Self::FORMAT {
            return Vec::new();
        }
        let mut migrated = Vec::new();
        if self.space == SetName::new("regular") {
            migrated.push(Setting::Space(SetName::default_set()));
        }
        if self.letters == SetName::new("mono") {
            migrated.push(Setting::Letters(SetName::default_set()));
        }
        migrated.push(Setting::Format(Self::FORMAT));
        migrated
    }
}

impl Settings {
    /// What is written with `choices`: the format these are kept in now, where the file's is lower, so that a later
    /// start doesn't migrate them again; never over a later version's, whose values it would have migrated again.
    pub(crate) fn kept(&self, mut choices: Vec<Setting>) -> Vec<Setting> {
        let has_format = choices.iter().any(|it| matches!(it, Setting::Format(_)));
        if !has_format && self.format <= Self::FORMAT {
            choices.push(Setting::Format(Self::FORMAT));
        }
        choices
    }
}

impl Setting {
    /// Whether `other` is a choice of the same thing.
    pub fn is_same_as(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    fn put(self, values: Values) -> Values {
        match self {
            Self::Palette(it) => values.with("palette", it),
            Self::Scheme(it) => values.with("scheme", it),
            Self::Space(it) => values.with("space", it),
            Self::Letters(it) => values.with("letters", it),
            Self::TextSize(it) => values.with("text_size", it),
            Self::CodeLines(it) => values.with("code_lines", it),
            Self::Shortcuts(it) => values.with("shortcuts", it),
            Self::Contexts(it) => values.with("contexts", it),
            Self::Format(it) => values.with("format", it),
        }
    }

    /// These choices as they are kept, and nothing of the others, which another window may have
    /// made since. The format is among them only where it raises the file's ([`Settings::kept`]).
    pub(crate) fn values(choices: &[Self]) -> Values {
        let choices = choices.iter();
        choices.fold(Values::default(), |values, choice| {
            choice.clone().put(values)
        })
    }
}

/// The palette kept: `zen` where none is, or where it is `default`, whatever the format. The default's palette is
/// zen's, and `default` is reserved, so it can be no person's own; an earlier version offered it apart.
fn palette(values: &Values) -> SetName {
    let palette = SetName::read(values, "palette", "zen");
    if palette == SetName::default_set() {
        SetName::new("zen")
    } else {
        palette
    }
}

/// The format of settings kept without one: 0, the earlier, when they hold a space or type an
/// earlier version may have named by a word now migrated; otherwise this one, since there is
/// nothing to migrate, as for a person's first start.
fn earlier_format(values: &Values) -> u32 {
    let earlier = ["space", "letters"]
        .iter()
        .any(|key| values.get::<String>(key).is_some());
    if earlier { 0 } else { Settings::FORMAT }
}

/// The file they are in, in the folder for settings.
pub(crate) fn kept_in(folder: &Path) -> SettingsFile {
    SettingsFile::at(folder.join("settings.json"))
}
