//! What a run starts with, from the environment.

use std::env;
use std::fmt;

/// The state the window opens in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    /// The whole answer. `answer` is the same here, where the bake-off's other regions are left out.
    #[default]
    Main,
    /// The answer stopped within its table.
    Streaming,
    /// The dialog open over the answer.
    Dialog,
    /// Nothing said yet.
    Empty,
    /// The answer refused.
    Error,
    /// Five answers' worth, arriving.
    Live,
}

/// The settings of a run.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The state to open in.
    pub screen: Screen,
    /// Whether to start dark.
    pub dark: bool,
    /// Whether carets blink, which keeps the picture from resting.
    pub blinks: bool,
    /// How many copies of the answer come before the one shown.
    pub earlier: usize,
    /// Whether each of those copies is a message of its own.
    pub split: bool,
    /// Where a live answer waits, in characters, until a key or a button is let go.
    pub hold: Option<usize>,
    /// Whether to print measurements of a live answer.
    pub measure: bool,
}

/// A setting that isn't one.
#[derive(Debug, PartialEq, Eq)]
pub struct OptionsError {
    name: &'static str,
    value: String,
}

impl fmt::Display for OptionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} can't be {:?}", self.name, self.value)
    }
}

impl std::error::Error for OptionsError {}

impl Options {
    /// Reads `LOOK_SCREEN`, `LOOK_THEME`, `LOOK_EARLIER`, `LOOK_SPLIT`, `SAMPLE_HOLD`, and
    /// `SAMPLE_MEASURE`.
    ///
    /// # Errors
    ///
    /// When one is set to what it can't be, such as a screen of a region this sample leaves out.
    pub fn from_environment() -> Result<Self, OptionsError> {
        let screen = read("LOOK_SCREEN", |name| {
            Some(match name {
                "main" | "answer" => Screen::Main,
                "streaming" => Screen::Streaming,
                "dialog" => Screen::Dialog,
                "empty" => Screen::Empty,
                "error" => Screen::Error,
                "live" => Screen::Live,
                _ => return None,
            })
        })?;
        let theme = read("LOOK_THEME", |name| match name {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        })?;
        let number = |text: &str| text.parse().ok();
        let switch = |text: &str| (text == "1").then_some(true);
        Ok(Self {
            screen: screen.unwrap_or_default(),
            dark: theme.unwrap_or_default(),
            blinks: screen.is_none(),
            earlier: read("LOOK_EARLIER", number)?.unwrap_or_default(),
            split: read("LOOK_SPLIT", switch)?.unwrap_or_default(),
            hold: read("SAMPLE_HOLD", number)?,
            measure: read("SAMPLE_MEASURE", switch)?.unwrap_or_default(),
        })
    }
}

fn read<T>(
    name: &'static str,
    parse: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<T>, OptionsError> {
    let Some(value) = env::var_os(name) else {
        return Ok(None);
    };
    let value = value.to_string_lossy().into_owned();
    match parse(&value) {
        Some(parsed) => Ok(Some(parsed)),
        None => Err(OptionsError { name, value }),
    }
}
