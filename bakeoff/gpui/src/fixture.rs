//! The data every sample shows, with no UI framework in it.

use std::{fmt, str::FromStr};

/// The answer every sample streams.
pub const ANSWER: &str = include_str!("../../fixture/answer.md");

/// How many rows the list holds.
pub const ROWS: usize = 10_000;

/// How many characters of the answer arrive at a time.
pub const CHUNK: usize = 12;

/// Where the `streaming` screen stops: inside the table.
pub const STREAMING: usize = 598;

/// What a refused region says.
pub const REFUSAL: &str = "You can't read this context. Ask its owner for access.";

const LIVE_REPEATS: usize = 5;
const LONG_NAME_LENGTH: usize = 120;

/// What the program opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The root open, and the answer complete.
    Main,
    /// The first context open, its children still loading.
    TreeLoading,
    /// The answer stopped inside its table.
    Streaming,
    /// The last row of the list selected.
    ListEnd,
    /// The dialog open.
    Dialog,
    /// As `Main`, with the answer first in a narrow window.
    Answer,
    /// Nothing in any region.
    Empty,
    /// A refusal in every region.
    Error,
    /// The answer five times over, streamed from the start.
    Live,
}

/// A name `LOOK_SCREEN` doesn't know.
#[derive(Debug, PartialEq, Eq)]
pub struct UnknownScreen(String);

impl fmt::Display for UnknownScreen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no screen is named '{}'", self.0)
    }
}

impl std::error::Error for UnknownScreen {}

impl FromStr for Screen {
    type Err = UnknownScreen;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Ok(match name {
            "main" => Self::Main,
            "tree-loading" => Self::TreeLoading,
            "streaming" => Self::Streaming,
            "list-end" => Self::ListEnd,
            "dialog" => Self::Dialog,
            "answer" => Self::Answer,
            "empty" => Self::Empty,
            "error" => Self::Error,
            "live" => Self::Live,
            _ => return Err(UnknownScreen(name.to_owned())),
        })
    }
}

/// The region a narrow window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    /// The tree of contexts.
    Tree,
    /// The list of documents.
    List,
    /// The answer and its text field.
    Answer,
}

impl Region {
    /// Every region, in the order they show.
    pub const ALL: [Self; 3] = [Self::Tree, Self::List, Self::Answer];

    /// The region's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tree => "Contexts",
            Self::List => "Documents",
            Self::Answer => "Answer",
        }
    }
}

impl Screen {
    /// The region this screen opens on in a narrow window.
    pub fn region(self) -> Region {
        match self {
            Self::Main | Self::TreeLoading => Region::Tree,
            Self::ListEnd | Self::Empty | Self::Error => Region::List,
            Self::Answer | Self::Streaming | Self::Dialog | Self::Live => Region::Answer,
        }
    }
}

/// A context's children, by the path of numbers that leads to it.
pub fn children(path: &str) -> Vec<String> {
    let count = match path.split('.').count() {
        _ if path.is_empty() => 12,
        1 => 8,
        2 => 5,
        _ => 0,
    };
    (1..=count)
        .map(|number| {
            if path.is_empty() {
                number.to_string()
            } else {
                format!("{path}.{number}")
            }
        })
        .collect()
}

/// The name of the context at a path of numbers.
pub fn context_name(path: &str) -> String {
    let name = format!("Context {path}");
    if path != "7" {
        return name;
    }
    name.chars()
        .chain(" ".chars())
        .chain("with a long name ".chars().cycle())
        .take(LONG_NAME_LENGTH)
        .collect()
}

/// A document's progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Processed.
    Ready,
    /// In progress.
    Running,
    /// Stopped by a fault.
    Failed,
}

impl Status {
    /// The status as the list shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Running => "running",
            Self::Failed => "failed",
        }
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// The file's name.
    pub name: String,
    /// The file's size, in KB.
    pub kilobytes: usize,
    /// The file's progress.
    pub status: Status,
}

impl Document {
    /// The document at a position in the list, from 0.
    pub fn at(index: usize) -> Self {
        let number = index + 1;
        Self {
            name: format!("document-{number:05}.pdf"),
            kilobytes: (number * 7919) % 5000,
            status: match number % 3 {
                1 => Status::Ready,
                2 => Status::Running,
                _ => Status::Failed,
            },
        }
    }
}

/// The long answer `live` streams, in the pieces it arrives in.
pub fn chunks() -> Vec<String> {
    let characters: Vec<char> = ANSWER.repeat(LIVE_REPEATS).chars().collect();
    characters
        .chunks(CHUNK)
        .map(|chunk| chunk.iter().collect())
        .collect()
}
