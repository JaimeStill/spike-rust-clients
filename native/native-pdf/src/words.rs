//! What a program and the process that it starts for a PDF say to each other: the work, as arguments, and its answer, as
//! bytes. Each number is written with its lowest byte first. The answer's reader believes none of it: the process that
//! wrote it may have been turned against us by the file.

use crate::{Ask, Drawn, Error, MOST_PAGES, Outline, Size};

/// The first argument, by which a program knows that it was started for a PDF.
const FOR_A_PDF: &str = "--draw-a-pdf-for-the-process-that-started-this";

/// One piece of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    /// How large each page is.
    Sizes,
    /// A page, with as many pixels as this says.
    Draw(Ask),
}

impl Work {
    /// The arguments that ask for it.
    pub(crate) fn arguments(self) -> Vec<String> {
        let mut words = vec![FOR_A_PDF.to_owned()];
        if let Self::Draw(Ask { index, pixels }) = self {
            words.extend([
                index.to_string(),
                pixels.0.to_string(),
                pixels.1.to_string(),
            ]);
        }
        words
    }

    /// What the arguments ask for: `None` where they aren't for a PDF, and nothing where they make no sense.
    pub(crate) fn of(mut arguments: impl Iterator<Item = String>) -> Option<Option<Self>> {
        if arguments.next()? != FOR_A_PDF {
            return None;
        }
        let Some(index) = arguments.next() else {
            return Some(Some(Self::Sizes));
        };
        let mut side = || arguments.next()?.parse().ok();
        let page = index.parse().ok().zip(side().zip(side()));
        Some(page.map(|(index, pixels)| Self::Draw(Ask { index, pixels })))
    }

    /// The longest answer to it, in bytes.
    pub(crate) fn longest_answer(self) -> u64 {
        match self {
            Self::Sizes => HEAD + 8 * MOST_PAGES as u64,
            Self::Draw(ask) => HEAD + ask.bytes(),
        }
    }
}

/// The most that an answer has before its sizes or its pixels.
const HEAD: u64 = 16;

const SIZES: u8 = 1;
const DRAWN: u8 = 2;
const REFUSED: u8 = 3;

/// An answer, as it is written.
pub(crate) fn sizes(sizes: &[(f32, f32)], is_damaged: bool) -> Vec<u8> {
    let sides = sizes.iter().flat_map(|(wide, high)| [*wide, *high]);
    let mut bytes = vec![SIZES, is_damaged.into()];
    bytes.extend(sides.flat_map(f32::to_le_bytes));
    bytes
}

/// What stands before a page's pixels.
pub(crate) fn drawn((wide, high): (u32, u32), lacks_letters: bool) -> Vec<u8> {
    let mut bytes = vec![DRAWN, lacks_letters.into()];
    bytes.extend([wide, high].into_iter().flat_map(u32::to_le_bytes));
    bytes
}

/// Why there is no answer. What the process can't know of itself is damage to it.
pub(crate) fn refused(why: &Error) -> Vec<u8> {
    let (code, count) = match why {
        Error::Locked => (1, 0),
        Error::Shapeless => (2, 0),
        Error::TooMany(count) => (3, *count),
        Error::NoPage(index) => (4, *index),
        Error::Unreadable => (5, 0),
        _ => (0, 0),
    };
    let mut bytes = vec![REFUSED, code];
    bytes.extend((count as u64).to_le_bytes());
    bytes
}

/// What an answer says, or `None` where that is nothing.
fn split(answer: &[u8]) -> Option<(u8, &[u8])> {
    let (kind, rest) = answer.split_first()?;
    Some((*kind, rest))
}

/// Why it was refused, if the answer says so, and for a reason that this work can have.
fn why(work: Work, answer: &[u8]) -> Option<Error> {
    let (REFUSED, [code, count @ ..]) = split(answer)? else {
        return None;
    };
    let count = u64::from_le_bytes(count.try_into().ok()?);
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    match (code, work) {
        (0, _) => Some(Error::Damaged),
        (1, _) => Some(Error::Locked),
        (2, Work::Draw(_)) => Some(Error::Shapeless),
        (3, Work::Sizes) if count > MOST_PAGES => Some(Error::TooMany(count)),
        (4, Work::Draw(ask)) if count == ask.index => Some(Error::NoPage(count)),
        (5, Work::Draw(_)) => Some(Error::Unreadable),
        _ => None,
    }
}

/// The answer to [`Work::Sizes`], or `None` where it makes no sense.
pub(crate) fn read_sizes(answer: &[u8]) -> Option<Result<Outline, Error>> {
    if let Some(why) = why(Work::Sizes, answer) {
        return Some(Err(why));
    }
    let (SIZES, [is_damaged, sides @ ..]) = split(answer)? else {
        return None;
    };
    let (sides, rest) = sides.as_chunks::<8>();
    if sides.is_empty() || sides.len() > MOST_PAGES || !rest.is_empty() {
        return None;
    }
    let size = |[a, b, c, d, e, f, g, h]: &[u8; 8]| {
        let wide = f32::from_le_bytes([*a, *b, *c, *d]);
        let high = f32::from_le_bytes([*e, *f, *g, *h]);
        Size::stated(wide, high)
    };
    Some(Ok(Outline {
        sizes: sides.iter().map(size).collect(),
        is_damaged: *is_damaged != 0,
    }))
}

/// The answer to [`Work::Draw`], or `None` where it makes no sense, as where it isn't as large as was asked.
pub(crate) fn read_drawn(ask: Ask, answer: &[u8]) -> Option<Result<Drawn, Error>> {
    if let Some(why) = why(Work::Draw(ask), answer) {
        return Some(Err(why));
    }
    let (DRAWN, rest) = split(answer)? else {
        return None;
    };
    let (lacks_letters, rest) = rest.split_first()?;
    let (wide, rest) = rest.split_first_chunk()?;
    let (high, pixels) = rest.split_first_chunk()?;
    let size = (u32::from_le_bytes(*wide), u32::from_le_bytes(*high));
    let is_asked = size == ask.pixels && pixels.len() as u64 == ask.bytes();
    is_asked.then(|| {
        Ok(Drawn {
            size,
            lacks_letters: *lacks_letters != 0,
            pixels: pixels.into(),
        })
    })
}
