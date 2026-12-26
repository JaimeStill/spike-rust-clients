//! How much memory a Vorbis file's code books would take, counted before any is made. A book is told in some 40 bytes and
//! made into 16 MB, and a file may have 256 of them.
//!
//! It reads the books as the decoder does, from the same place, by the Vorbis I specification, section 3.2.1.

/// The most numbers that a file's books may hold in all, of four bytes each. What `libvorbis` writes holds some hundred
/// thousand.
const MOST: u64 = 1 << 22;
/// Where the setup header begins, after an identification header, where the headers lie side by side.
const SETUP: usize = 30;

/// Whether the books of this header, as a format reader hands it to the decoder, are few enough. What can't be read isn't.
pub(super) fn are_few(headers: &[u8]) -> bool {
    let setup = match headers {
        [2, laced @ ..] => laced_setup(laced),
        _ => headers.get(SETUP..),
    };
    setup.and_then(count).is_some_and(|count| count <= MOST)
}

/// The third of three packets, whose first two lengths come before them, each as bytes of 255 and one that is less.
fn laced_setup(laced: &[u8]) -> Option<&[u8]> {
    let mut rest = laced;
    let mut before = 0_usize;
    for _ in 0..2 {
        loop {
            let (&byte, after) = rest.split_first()?;
            rest = after;
            before = before.checked_add(usize::from(byte))?;
            if byte < 255 {
                break;
            }
        }
    }
    rest.get(before..)
}

fn count(setup: &[u8]) -> Option<u64> {
    let mut bits = Bits {
        bytes: setup.strip_prefix(b"\x05vorbis")?,
        at: 0,
    };
    let books = bits.take(8)? + 1;
    let mut count = 0_u64;
    for _ in 0..books {
        count = count.saturating_add(book(&mut bits)?);
        if count > MOST {
            break;
        }
    }
    Some(count)
}

/// Reads past one book, and gives how many numbers it is made into.
fn book(bits: &mut Bits<'_>) -> Option<u64> {
    if bits.take(24)? != 0x56_4342 {
        return None;
    }
    let dimensions = bits.take(16)?;
    let entries = bits.take(24)?;
    if bits.take(1)? == 1 {
        bits.take(5)?;
        let mut read = 0;
        while read < entries {
            let width = u64::from(u64::BITS - (entries - read).leading_zeros());
            read += bits.take(width)?;
        }
    } else if bits.take(1)? == 1 {
        for _ in 0..entries {
            if bits.take(1)? == 1 {
                bits.take(5)?;
            }
        }
    } else {
        bits.skip(entries * 5)?;
    }
    let vectors = entries.saturating_mul(dimensions);
    let values = match bits.take(4)? {
        0 => return Some(entries),
        1 => root(entries, dimensions),
        2 => vectors,
        _ => return None,
    };
    bits.skip(64)?;
    let width = bits.take(4)? + 1;
    bits.skip(1)?;
    bits.skip(values.checked_mul(width)?)?;
    Some(entries.saturating_add(vectors))
}

/// The greatest number that, to this power, is no more than `entries`.
fn root(entries: u64, power: u64) -> u64 {
    let power = u32::try_from(power).unwrap_or(u32::MAX);
    let fits = |value: u64| value.checked_pow(power).is_some_and(|to| to <= entries);
    let mut value = 0;
    // The square root of 2^24 is the most steps there are but for a power of one, where there is nothing to look for.
    if power <= 1 {
        return entries;
    }
    while fits(value + 1) {
        value += 1;
    }
    value
}

/// Bits, the lowest of each byte first.
struct Bits<'a> {
    bytes: &'a [u8],
    at: u64,
}

impl Bits<'_> {
    fn take(&mut self, count: u64) -> Option<u64> {
        let mut value = 0;
        for bit in 0..count {
            let byte = self.bytes.get(usize::try_from(self.at / 8).ok()?)?;
            value |= u64::from(byte >> (self.at % 8) & 1) << bit;
            self.at += 1;
        }
        Some(value)
    }

    fn skip(&mut self, count: u64) -> Option<()> {
        self.at = self.at.checked_add(count)?;
        let length = u64::try_from(self.bytes.len()).ok()?;
        (self.at <= length.checked_mul(8)?).then_some(())
    }
}
