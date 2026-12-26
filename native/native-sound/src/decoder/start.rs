//! What the beginning of an MP4 says of the sound in it, before the rest is there.

/// The boxes that lead to what a track is encoded as, and how much of each stands before the boxes in it. Every other box is
/// passed over by its length.
const WAY: [(&[u8; 4], usize); 6] = [
    (b"moov", 0),
    (b"trak", 0),
    (b"mdia", 0),
    (b"minf", 0),
    (b"stbl", 0),
    (b"stsd", 8),
];

/// Whether these first bytes of a file are an MP4's that say that the first of its sounds is in AAC. Such a file isn't
/// [opened](super::Decoder::at) here. Where they don't reach what says so, as in a file that has it at its end, this is
/// `false`.
pub fn is_aac_in(start: &[u8]) -> bool {
    inside(start, &WAY).is_some_and(|entry| is_aac(entry))
}

/// The first box of a sound at the end of this way.
fn inside<'a>(mut rest: &'a [u8], way: &[(&[u8; 4], usize)]) -> Option<&'a [u8]> {
    // Each box is at least as long as its head, so this ends.
    while let Some((kind, body, next)) = first(rest) {
        rest = next;
        let found = match way {
            [] => (kind == *b"mp4a").then_some(body),
            [(name, before), way @ ..] if kind == **name => {
                body.get(*before..).and_then(|body| inside(body, way))
            }
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The first box, as much of what is in it as is there, and what follows it.
fn first(bytes: &[u8]) -> Option<([u8; 4], &[u8], &[u8])> {
    let short = u32::from_be_bytes(*bytes.first_chunk()?);
    let kind = *bytes.get(4..)?.first_chunk()?;
    let (head, length) = match short {
        0 => (8, u64::MAX),
        1 => (16, u64::from_be_bytes(*bytes.get(8..)?.first_chunk()?)),
        short => (8, u64::from(short)),
    };
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    if length < head {
        return None;
    }
    let (own, next) = bytes.split_at(length.min(bytes.len()));
    Some((kind, own.get(head..)?, next))
}

/// Whether an `mp4a` holds AAC: MP3 is called so too, and told apart by the number that its descriptor gives the encoding.
fn is_aac(entry: &[u8]) -> bool {
    /// The descriptor of a decoder's settings, whose first byte is that number: MPEG-4's AAC, and MPEG-2's three.
    const DECODER: u8 = 4;
    const AAC: [u8; 4] = [0x40, 0x66, 0x67, 0x68];
    let Some(at) = entry.windows(4).position(|it| it == b"esds") else {
        return false;
    };
    // The version, then a descriptor in which the decoder's is, after an id and its flags.
    let told = entry.get(at + 8..).and_then(|it| descriptor(it, 3));
    let told = told.and_then(|it| descriptor(it.get(3..)?, DECODER));
    told.and_then(<[u8]>::first)
        .is_some_and(|it| AAC.contains(it))
}

/// What is in the descriptor with this tag, where it is the first. Its length is written in one to four bytes, the last of which
/// is less than 128.
fn descriptor(bytes: &[u8], tag: u8) -> Option<&[u8]> {
    let (first, rest) = bytes.split_first()?;
    let long = rest.iter().take(4).position(|it| *it < 128)?;
    (*first == tag).then(|| rest.get(long + 1..))?
}
