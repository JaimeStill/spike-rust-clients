//! The screens `look` can open, and what each starts with.

use std::str::FromStr;

/// A screen named by `LOOK_SCREEN`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Root open, answer complete.
    Main,
    /// `Context 1` open, its loading row held.
    TreeLoading,
    /// The last row selected.
    ListEnd,
    /// As `Main`, opening on the answer when narrow.
    Answer,
    /// The answer stopped inside the table.
    Streaming,
    /// The dialog open.
    Dialog,
    /// No tree children, rows, or answer.
    Empty,
    /// The refusal in each region.
    Error,
    /// The answer five times over, streamed from the start.
    Live,
}

/// One of the three parts of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    /// The context tree.
    Contexts,
    /// The document list.
    Documents,
    /// The answer and the text field.
    Answer,
}

impl Region {
    /// Every region, in reading order.
    pub const ALL: [Self; 3] = [Self::Contexts, Self::Documents, Self::Answer];

    /// The name a person sees.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Contexts => "Contexts",
            Self::Documents => "Documents",
            Self::Answer => "Answer",
        }
    }
}

impl Screen {
    /// The region that shows when there is room for one.
    pub const fn region(self) -> Region {
        match self {
            Self::Main | Self::TreeLoading => Region::Contexts,
            Self::ListEnd | Self::Empty | Self::Error => Region::Documents,
            Self::Answer | Self::Streaming | Self::Dialog | Self::Live => Region::Answer,
        }
    }
}

impl FromStr for Screen {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        Ok(match name {
            "main" => Self::Main,
            "tree-loading" => Self::TreeLoading,
            "list-end" => Self::ListEnd,
            "answer" => Self::Answer,
            "streaming" => Self::Streaming,
            "dialog" => Self::Dialog,
            "empty" => Self::Empty,
            "error" => Self::Error,
            "live" => Self::Live,
            _ => return Err(format!("no screen '{name}'")),
        })
    }
}
