//! What a person chose about how the client looks and answers, which outlives it.

use std::path::Path;

use native_sdk::settings::{Settings, Values};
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

options! {
    /// The colors.
    Palette {
        /// Zen.
        #[default]
        Zen = "zen", "Zen";
        /// GitHub.
        Github = "github", "GitHub";
        /// Catppuccin.
        Catppuccin = "catppuccin", "Catppuccin";
        /// Everforest.
        Everforest = "everforest", "Everforest";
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
    /// How much room there is between things.
    Space {
        /// Usual.
        #[default]
        Regular = "regular", "Regular";
        /// Less.
        Compact = "compact", "Compact";
    }
}

options! {
    /// The kind of letters.
    Letters {
        /// All of one width.
        #[default]
        Mono = "mono", "Mono";
        /// Without serifs.
        Sans = "sans", "Sans";
    }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preferences {
    /// The colors.
    pub palette: Palette,
    /// Whether it is light or dark.
    pub scheme: Scheme,
    /// How much room there is.
    pub space: Space,
    /// The kind of letters.
    pub letters: Letters,
    /// What becomes of long lines of code.
    pub code_lines: CodeLines,
    /// Whether a character alone is a shortcut. Those with Control, Alt, or Meta stay on.
    pub has_shortcuts: bool,
    /// Whether the side pane shows where there is room for it.
    pub shows_contexts: bool,
}

/// One choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Preference {
    /// For [`Preferences::palette`].
    Palette(Palette),
    /// For [`Preferences::scheme`].
    Scheme(Scheme),
    /// For [`Preferences::space`].
    Space(Space),
    /// For [`Preferences::letters`].
    Letters(Letters),
    /// For [`Preferences::code_lines`].
    CodeLines(CodeLines),
    /// For [`Preferences::has_shortcuts`].
    Shortcuts(bool),
    /// For [`Preferences::shows_contexts`].
    Contexts(bool),
}

impl Default for Preferences {
    fn default() -> Self {
        Self::read(&Values::default())
    }
}

impl Preferences {
    /// Those in `values`. One that is missing or can't be read is as it is for a person who never chose.
    pub fn read(values: &Values) -> Self {
        Self {
            palette: values.get("palette").unwrap_or_default(),
            scheme: values.get("scheme").unwrap_or_default(),
            space: values.get("space").unwrap_or_default(),
            letters: values.get("letters").unwrap_or_default(),
            code_lines: values.get("code_lines").unwrap_or_default(),
            has_shortcuts: values.get("shortcuts").unwrap_or(true),
            shows_contexts: values.get("contexts").unwrap_or(true),
        }
    }

    /// These with one choice made otherwise.
    pub fn with(mut self, preference: Preference) -> Self {
        match preference {
            Preference::Palette(it) => self.palette = it,
            Preference::Scheme(it) => self.scheme = it,
            Preference::Space(it) => self.space = it,
            Preference::Letters(it) => self.letters = it,
            Preference::CodeLines(it) => self.code_lines = it,
            Preference::Shortcuts(it) => self.has_shortcuts = it,
            Preference::Contexts(it) => self.shows_contexts = it,
        }
        self
    }
}

impl Preference {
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
            Self::CodeLines(it) => values.with("code_lines", it),
            Self::Shortcuts(it) => values.with("shortcuts", it),
            Self::Contexts(it) => values.with("contexts", it),
        }
    }

    /// These choices as they are kept, and nothing of the others, which another window may have made since.
    pub(crate) fn values(choices: &[Self]) -> Values {
        let choices = choices.iter();
        choices.fold(Values::default(), |values, choice| choice.put(values))
    }
}

/// The file they are in, in the folder for settings.
pub(crate) fn kept_in(folder: &Path) -> Settings {
    Settings::at(folder.join("settings.json"))
}
