//! The signs that a file is damaged, which the decoder doesn't give: it mends what it can, leaves out what it can't, and says
//! nothing of either. What these can't notice is in `docs/decisions/0016-pdf.md`.

use hayro::hayro_syntax::Filter;
use hayro::hayro_syntax::content::ops::TypedInstruction;
use hayro::hayro_syntax::object::{Array, Null, Stream};
use hayro::hayro_syntax::page::Page;

/// How near the file's last bytes its mark of the end stands: readers have looked this far since Acrobat's own first ones.
const NEAR_THE_END: usize = 1024;
/// How far from the start the file's head may stand, by the same custom. What it says of places may count from there.
const NEAR_THE_START: usize = 1024;
/// The most bytes that nothing is packed into.
const NOTHING: usize = 32;

/// Whether the file ends as the standard has it: a mark of the end, and before it where its table is, which is there.
pub(crate) fn ends_whole(file: &[u8]) -> bool {
    let find = |within: &[u8], what: &[u8]| within.windows(what.len()).rposition(|it| it == what);
    let tail = &file[file.len().saturating_sub(NEAR_THE_END)..];
    let Some(end) = find(tail, b"%%EOF") else {
        return false;
    };
    let before = &file[..file.len() - tail.len() + end];
    let before = &before[before.len().saturating_sub(NEAR_THE_END)..];
    let Some(at) = find(before, b"startxref") else {
        return false;
    };
    let said = before[at + b"startxref".len()..].trim_ascii();
    let Some(place) = std::str::from_utf8(said)
        .ok()
        .and_then(|it| it.parse().ok())
    else {
        return false;
    };
    let start = &file[..file.len().min(NEAR_THE_START)];
    let head = find(start, b"%PDF-").unwrap_or(0);
    is_table(file, place) || is_table(file, head.saturating_add(place))
}

/// Whether a table of what is where starts here: the word, or the number of an object that has it.
fn is_table(file: &[u8], place: usize) -> bool {
    let here = file.get(place..).unwrap_or_default();
    let here = here[..here.len().min(NEAR_THE_START)].trim_ascii_start();
    let mut words = here.split(u8::is_ascii_whitespace);
    let mut is_number = || {
        words
            .next()
            .is_some_and(|it| !it.is_empty() && it.iter().all(u8::is_ascii_digit))
    };
    here.starts_with(b"xref") || is_number() && is_number()
}

/// Whether some of what the page has on it isn't there or is damaged. It reads that anew, so it is asked of a page on which
/// nothing shows.
pub(crate) fn is_lost(page: &Page<'_>) -> bool {
    let own = page.raw();
    if !own.contains_key("Contents") || own.get::<Null>("Contents").is_some() {
        return false;
    }
    let has_all = match own.get::<Array<'_>>("Contents") {
        Some(all) => {
            let there = all.filter_iter::<Stream<'_>>();
            there.filter(is_sound).count() == all.raw_iter().count()
        }
        None => own
            .get::<Stream<'_>>("Contents")
            .as_ref()
            .is_some_and(is_sound),
    };
    if !has_all {
        return true;
    }
    let mut does = page.typed_operations();
    while let Some(it) = does.next() {
        if let TypedInstruction::XObject(it) = it {
            let own = page.resources().get_x_object(it.0);
            if !own.as_ref().is_some_and(is_sound) {
                return true;
            }
        }
    }
    false
}

/// Whether what is packed in there comes out as it was put in, as far as that can be told: by the sum that `zlib` ends with.
fn is_sound(stream: &Stream<'_>) -> bool {
    use hayro::hayro_syntax::object::stream::DecodeFailure;
    let raw = stream.raw_data();
    match stream.decoded_data() {
        // A picture's own way of packing, whose failure the decoder tells.
        Err(DecodeFailure::ImageDecode) => true,
        Err(_) => false,
        Ok(bytes) if bytes.is_empty() => raw.len() <= NOTHING,
        Ok(bytes) => {
            let is_zlib = stream.filters().as_slice() == [Filter::FlateDecode]
                && !stream.dict().contains_key("DecodeParms");
            let sum = adler(&bytes).to_be_bytes();
            let end = &raw[raw.len().saturating_sub(NOTHING)..];
            !is_zlib || end.windows(sum.len()).any(|it| it == sum)
        }
    }
}

/// The sum that `zlib` ends with (RFC 1950).
fn adler(bytes: &[u8]) -> u32 {
    const MOST: u32 = 65_521;
    // As many as can be added up before a number of 32 bits is full.
    let (mut one, mut two) = (1, 0);
    for some in bytes.chunks(5552) {
        for byte in some {
            one += u32::from(*byte);
            two += one;
        }
        (one, two) = (one % MOST, two % MOST);
    }
    two << 16 | one
}
