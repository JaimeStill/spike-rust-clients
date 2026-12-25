//! What a program and the process that it starts for a PDF say to each other: the work, as arguments, and its answer, as
//! bytes. Each number is written with its lowest byte first. The answer's reader believes none of it: the process that
//! wrote it may have been turned against us by the file.

use crate::{Drawn, Error, KEPT, MOST_PAGES, Size};

/// The first argument, by which a program knows that it was started for a PDF.
const FOR_A_PDF: &str = "--draw-a-pdf-for-the-process-that-started-this";

/// One piece of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    /// How large each page is.
    Sizes,
    /// The page of this number, this many pixels wide.
    Draw(usize, u32),
}

impl Work {
    /// The arguments that ask for it.
    pub(crate) fn arguments(self) -> Vec<String> {
        let mut words = vec![FOR_A_PDF.to_owned()];
        if let Self::Draw(index, wide) = self {
            words.extend([index.to_string(), wide.to_string()]);
        }
        words
    }

    /// What the arguments ask for: `None` where they aren't for a PDF, and nothing where they make no sense.
    pub(crate) fn of(mut arguments: impl Iterator<Item = String>) -> Option<Option<Self>> {
        if arguments.next()? != FOR_A_PDF {
            return None;
        }
        Some(match (arguments.next(), arguments.next()) {
            (None, None) => Some(Self::Sizes),
            (Some(index), Some(wide)) => index
                .parse()
                .ok()
                .zip(wide.parse().ok())
                .map(|(index, wide)| Self::Draw(index, wide)),
            _ => None,
        })
    }

    /// The longest answer to it, in bytes.
    pub(crate) fn longest_answer(self) -> u64 {
        match self {
            Self::Sizes => HEAD + 8 * MOST_PAGES as u64,
            Self::Draw(..) => HEAD + 4 * KEPT,
        }
    }
}

/// The most that an answer has before its sizes or its pixels.
const HEAD: u64 = 16;

const SIZES: u8 = 1;
const DRAWN: u8 = 2;
const REFUSED: u8 = 3;

/// An answer, as it is written.
pub(crate) fn sizes(sizes: &[(f32, f32)]) -> Vec<u8> {
    let sides = sizes.iter().flat_map(|(wide, high)| [*wide, *high]);
    let mut bytes = vec![SIZES];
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
        Error::UnknownLock => (2, 0),
        Error::Shapeless => (3, 0),
        Error::TooMany(count) => (4, *count),
        Error::NoPage(index) => (5, *index),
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

/// Why it was refused, if the answer says so.
fn why(answer: &[u8]) -> Option<Error> {
    let (REFUSED, [code, count @ ..]) = split(answer)? else {
        return None;
    };
    let count = u64::from_le_bytes(count.try_into().ok()?);
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    Some(match code {
        0 => Error::Damaged,
        1 => Error::Locked,
        2 => Error::UnknownLock,
        3 => Error::Shapeless,
        4 => Error::TooMany(count),
        5 => Error::NoPage(count),
        _ => return None,
    })
}

/// The answer to [`Work::Sizes`], or `None` where it makes no sense.
pub(crate) fn read_sizes(answer: &[u8]) -> Option<Result<Vec<Size>, Error>> {
    if let Some(why) = why(answer) {
        return Some(Err(why));
    }
    let (SIZES, sides) = split(answer)? else {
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
    Some(Ok(sides.iter().map(size).collect()))
}

/// The answer to [`Work::Draw`], or `None` where it makes no sense.
pub(crate) fn read_drawn(answer: &[u8]) -> Option<Result<Drawn, Error>> {
    if let Some(why) = why(answer) {
        return Some(Err(why));
    }
    let (DRAWN, rest) = split(answer)? else {
        return None;
    };
    let (lacks_letters, rest) = rest.split_first()?;
    let (wide, rest) = rest.split_first_chunk()?;
    let (high, pixels) = rest.split_first_chunk()?;
    let size = (u32::from_le_bytes(*wide), u32::from_le_bytes(*high));
    let count = u64::from(size.0) * u64::from(size.1);
    let is_whole = (1..=KEPT).contains(&count) && 4 * count == pixels.len() as u64;
    is_whole.then(|| {
        Ok(Drawn {
            size,
            lacks_letters: *lacks_letters != 0,
            pixels: pixels.into(),
        })
    })
}
