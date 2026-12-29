//! A PDF's pages as pictures, drawn in a process of their own within a stated time and memory.
//!
//! # Purpose
//!
//! It says how large each page of a PDF is, and draws one as wide as it is wanted: a platform service (layer 2 of
//! `docs/layers.md`), since it starts processes. What it draws with can be neither stopped nor held to a memory from
//! within, so each piece of work is a [`Program`]'s, started for it and ended with it. A file made to do harm costs that
//! process, and never the one that a person works in.
//!
//! # Owns, derives, keeps
//!
//! It owns the limits below, and each process from its start until it is gone. It derives [`Size`]s and [`Drawn`] pages
//! from a file, and keeps nothing between two calls. [`Pages`] is what a view keeps: which pages it has, and which one it
//! wants next. It does no work itself.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** [`Program::sizes`] and [`Program::draw`]. Each blocks its thread until it is done, so it is run off the
//!   thread that draws, one at a time: on a `Bench` of its own, which the composition root makes, so that a slow page
//!   holds up no picture.
//! - **In the program that is started:** its `main` calls [`answer`] before all else, and has [`Memory`] for its global
//!   allocator. One that hasn't refuses to work, and doesn't work without a limit.
//!
//! # Lets through
//!
//! Nothing: no type of the decoder's is in its interface.
//!
//! # Limits
//!
//! | What | At the most | What a person meets past it |
//! |---|---|---|
//! | A file | [`LONGEST`], 64 MiB | It isn't shown |
//! | Pages | [`MOST_PAGES`], 10,000 | It isn't shown |
//! | A page's size | From 1 to 1,000,000 points a side, and 200 times as long as wide, or as wide as long | The page isn't shown, and has the place of an A4 page |
//! | A page as it shows | 125 % of its size on paper: [`Size::shown_in`] | It is narrower than the view |
//! | The same where a person has it larger | [`MOST`] times that, and as wide as it can be drawn | It gets no larger |
//! | A drawn page | [`KEPT`], 16 million pixels, 64 MB, and 16,384 to a side | It is less sharp than the display could show |
//! | Memory of the process | [`HEAVIEST`], 1 GiB | The page isn't shown, or the file isn't where opening it takes that |
//! | Time of the process | [`SLOWEST`], 10 seconds | The same |
//! | Tries of a page | [`TRIES`], 2, where another try may do better | It isn't shown, until [`Pages::try_again`] or another width |
//! | Pages held by a view | [`HELD`] bytes, 256 MiB, and [`NEAR`] on either side of those in view | One further off is drawn again |
//!
//! The process may do nothing but its work, by [`native_lifecycle::child::confine`]: where the system doesn't hold it to that,
//! no file is read, by [`Error::Unconfined`]. **On Windows it isn't confined,** and reads the file all the same.
//!
//! Letters of Chinese, Japanese and Korean show where the file brings their font, and else are left out:
//! [`Drawn::lacks_letters`]. It has no links, search, or text to select, and reads no text aloud. A file that asks for a password isn't shown.
//! One that is damaged is shown as far as it can be: [`Outline::is_damaged`], and `docs/decisions/0016-pdf.md` for what that can't notice.

mod child;
mod damage;
mod decoder;
mod memory;
mod pages;
mod program;
mod size;
mod words;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

pub use child::answer;
pub use memory::Memory;
pub use pages::{HELD, NEAR, Pages, SETTLED, TRIES};
pub use program::Program;
pub use size::{Ask, KEPT, MOST, Room, Size};

/// The longest file that is read, in bytes.
pub const LONGEST: u64 = 64 << 20;
/// The most pages of a file that is shown.
pub const MOST_PAGES: usize = 10_000;
/// The most memory that the process of one piece of work takes, in bytes.
pub const HEAVIEST: usize = 1 << 30;
/// The longest that one piece of work goes on.
pub const SLOWEST: Duration = Duration::from_secs(10);

/// What a file says of its pages before any is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// How large each is.
    pub sizes: Vec<Size>,
    /// Whether the file is damaged, mostly since the end of it is missing. Pages may be missing then, and what is there may
    /// be guessed.
    pub is_damaged: bool,
}

/// A page as it was drawn.
#[derive(Clone, PartialEq, Eq)]
pub struct Drawn {
    size: (u32, u32),
    lacks_letters: bool,
    pixels: Arc<[u8]>,
}

impl Drawn {
    /// One that wasn't drawn from a file, for a view that is shown without any: these [`pixels`](Self::pixels), of a page
    /// this many wide and high. `None` where they are more or fewer.
    pub fn new(size: (u32, u32), pixels: Arc<[u8]>, lacks_letters: bool) -> Option<Self> {
        let count = u64::from(size.0) * u64::from(size.1);
        let is_whole = count > 0 && count.checked_mul(4) == u64::try_from(pixels.len()).ok();
        is_whole.then_some(Self {
            size,
            lacks_letters,
            pixels,
        })
    }

    /// How many pixels it is wide and high.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Whether letters may be missing from it: Chinese, Japanese or Korean ones, where the file names a font for them
    /// and doesn't bring it. Nothing in the page shows that, so whoever shows it says so.
    pub fn lacks_letters(&self) -> bool {
        self.lacks_letters
    }

    /// Its pixels, each row from the left and the top one first: red, green, blue, each multiplied by how opaque the
    /// pixel is, and that. A page is on white, so each is opaque.
    pub fn pixels(&self) -> &Arc<[u8]> {
        &self.pixels
    }
}

impl fmt::Debug for Drawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Drawn({} x {})", self.size.0, self.size.1)
    }
}

/// Why there are no sizes, or no page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file is this many bytes, more than [`LONGEST`].
    TooLong(u64),
    /// It has this many pages, more than [`MOST_PAGES`].
    TooMany(usize),
    /// It can't be read as a PDF, or what it holds was more than the decoder could make sense of.
    Damaged,
    /// It opens with a password alone, or is locked in a way that isn't known here.
    Locked,
    /// It has no page of this number, counted from 0.
    NoPage(usize),
    /// The page has a shape that no paper has.
    Shapeless,
    /// Nothing of what is on the page could be read, though the file says that there is something.
    Unreadable,
    /// It took longer than [`SLOWEST`].
    TooSlow,
    /// The process was ended by the system, or ended itself without an answer, as one does that needs more than
    /// this many bytes of memory: [`HEAVIEST`], or fewer where the person gave the app fewer.
    TooHeavy(usize),
    /// The system doesn't confine the process, which so read nothing of the file. On Windows nothing does, and this isn't said.
    Unconfined,
    /// The process couldn't be started, or what it said made no sense, for this reason, which is the system's or for whoever
    /// works on this: [`technical`](Self::technical) has it, and [`fmt::Display`] leaves it out.
    Failed(String),
    /// It wasn't wanted any more before it was done.
    Unwanted,
}

impl Error {
    /// Whether another try may do better, since it may have been the moment's: the system was busy, or the process
    /// couldn't be started.
    pub fn may_pass(&self) -> bool {
        matches!(self, Self::TooSlow | Self::Failed(_))
    }

    /// The reason where the words for a person leave one out.
    pub fn technical(&self) -> Option<&str> {
        match self {
            Self::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// Whether it is so of the file or the page itself, however large that is drawn.
    pub(crate) fn is_the_files(&self) -> bool {
        match self {
            Self::TooLong(_)
            | Self::TooMany(_)
            | Self::Damaged
            | Self::Locked
            | Self::NoPage(_)
            | Self::Shapeless
            | Self::Unreadable => true,
            Self::TooSlow
            | Self::TooHeavy(_)
            | Self::Unconfined
            | Self::Failed(_)
            | Self::Unwanted => false,
        }
    }
}

/// Whole sentences for a person, of the file or of the page: whoever shows one says first which.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong(_) => {
                let most = LONGEST >> 20;
                write!(f, "It is larger than the {most} MB that are shown.")
            }
            Self::TooMany(count) => {
                write!(
                    f,
                    "It has {count} pages, more than the {MOST_PAGES} that are shown."
                )
            }
            Self::Damaged => f.write_str("It is damaged, or isn't a PDF."),
            Self::Locked => f.write_str("It is locked, as by a password."),
            Self::NoPage(index) => write!(f, "It has no page {}.", index.saturating_add(1)),
            Self::Shapeless => f.write_str("It is far too long or too wide."),
            Self::Unreadable => f.write_str("What is on it is damaged."),
            Self::TooSlow => {
                let most = SLOWEST.as_secs();
                write!(f, "It takes longer to draw than {most} seconds.")
            }
            Self::TooHeavy(most) => {
                let most = most >> 20;
                write!(
                    f,
                    "The program that draws it ended early, as it does where {most} MB of memory aren't enough."
                )
            }
            Self::Unconfined => f.write_str("It can't be opened safely on this system."),
            Self::Failed(_) => f.write_str("The program that draws it failed."),
            Self::Unwanted => f.write_str("It wasn't wanted any more."),
        }
    }
}

impl std::error::Error for Error {}
