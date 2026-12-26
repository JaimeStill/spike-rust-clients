//! The signs that a file is damaged, which the decoder doesn't give: it mends what it can, leaves out what it can't, and says
//! nothing of either. What these can't notice is in `docs/decisions/0016-pdf.md`.

use std::collections::HashSet;

use hayro::hayro_syntax::Filter;
use hayro::hayro_syntax::content::ops::TypedInstruction;
use hayro::hayro_syntax::object::{Array, Dict, MaybeRef, Name, Null, ObjectIdentifier, Stream};
use hayro::hayro_syntax::page::Page;
use hayro::hayro_syntax::xref::XRef;

/// How near before its mark of the end a file says where its table is.
const NEAR_THE_END: usize = 1024;
/// The most bytes that nothing is packed into.
const NOTHING: usize = 32;

/// Whether the file has an end, and nothing of it goes on after that. A file that is saved again, and one that is laid out for
/// the web, has an end within it too, so one that lost its own goes on after the last that is left.
///
/// Where the end says that the table is doesn't count: careless programs write it wrongly, and every reader finds the table.
pub(crate) fn has_its_end(file: &[u8]) -> bool {
    let Some(end) = last(file, b"%%EOF") else {
        return false;
    };
    let before = &file[end.saturating_sub(NEAR_THE_END)..end];
    last(before, b"startxref").is_some() && !has_objects(&file[end..])
}

fn last(within: &[u8], what: &[u8]) -> Option<usize> {
    within.windows(what.len()).rposition(|it| it == what)
}

/// Whether an object begins or ends here: `12 0 obj`, or `endobj`.
///
/// The blanks before a word are looked at for that word alone, and end at the word before, so no byte is met more than a few
/// times, however long this is.
fn has_objects(rest: &[u8]) -> bool {
    let word = b"obj";
    let places = rest.windows(word.len()).enumerate();
    let mut words = places.filter(|(_, it)| it == word).map(|(at, _)| at);
    words.any(|at| {
        let (before, after) = (&rest[..at], rest.get(at + word.len()));
        let number = before.trim_ascii_end();
        let begins = number.len() < before.len() && number.last().is_some_and(u8::is_ascii_digit);
        (begins || before.ends_with(b"end")) && !after.is_some_and(u8::is_ascii_alphanumeric)
    })
}

/// Whether the file names pages, or some of its tree of them, that aren't in it.
///
/// How many pages it says that it has doesn't count: some programs count wrongly, for which `pdf.js` counts anew.
pub(crate) fn lacks_pages(xref: &XRef) -> bool {
    let catalog = xref.get::<Dict<'_>>(xref.root_id());
    let Some(top) = catalog.and_then(|it| it.get::<Dict<'_>>("Pages")) else {
        return true;
    };
    // Each is gone through once, so a tree that leads back into itself ends.
    let mut met: HashSet<ObjectIdentifier> = top.obj_id().into_iter().collect();
    let mut left = vec![top];
    while let Some(node) = left.pop() {
        let Some(kids) = node.get::<Array<'_>>("Kids") else {
            if node.contains_key("Kids") {
                return true;
            }
            continue;
        };
        for kid in kids.raw_iter() {
            let kid = match kid {
                MaybeRef::Ref(id) => {
                    let id = id.into();
                    if !met.insert(id) {
                        continue;
                    }
                    xref.get::<Dict<'_>>(id)
                }
                MaybeRef::NotRef(it) => it.into_dict(),
            };
            let Some(kid) = kid else {
                return true;
            };
            if kid.get::<Name<'_>>("Type").as_deref() == Some(b"Pages") {
                left.push(kid);
            }
        }
    }
    false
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
    // Each is unpacked once, however often the page has it.
    let mut met = HashSet::new();
    let mut does = page.typed_operations();
    while let Some(it) = does.next() {
        if let TypedInstruction::XObject(it) = it
            && met.insert(it.0.as_ref().to_vec())
        {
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
            let end = &raw[raw.len().saturating_sub(NOTHING)..];
            !is_zlib || {
                let sum = adler(&bytes).to_be_bytes();
                end.windows(sum.len()).any(|it| it == sum)
            }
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
