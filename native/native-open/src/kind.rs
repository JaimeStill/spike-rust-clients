//! What may be opened by another program: a list of what is allowed, and nothing else.
//!
//! A file comes from anybody who may upload one, and so do its name and its media type. A system picks the program by the
//! name, so a name that lies would have it run what a person took for a document. So three have to agree: the name's
//! ending, the media type, and what the bytes themselves begin with or hold.

use std::cell::{Cell, RefCell};
use std::io::{self, Read, Seek, SeekFrom};

use flate2::read::DeflateDecoder;
use rawzip::{CompressionMethod, ReaderAt, ZipFileHeaderRecord, ZipLocator};

/// One kind that is allowed.
struct Kind {
    endings: &'static [&'static str],
    types: &'static [&'static str],
    body: Body,
}

/// What the bytes of a kind are known by.
enum Body {
    /// How they begin.
    Begins(fn(&[u8; START]) -> bool),
    /// An archive of Microsoft's office documents since 2007, whose main part is of this type.
    Office(&'static str),
    /// An archive that names its own type first, as OpenDocument's and EPUB's do.
    Named(&'static str),
}

/// How much of the beginning is looked at. A shorter file is as if zeros followed.
const START: usize = 16;

/// Word's, Excel's and PowerPoint's file from before 2007.
const COMPOUND: Body = Body::Begins(|it| it.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1"));
/// MP4's family.
const BOXES: Body = Body::Begins(|it| &it[4..8] == b"ftyp");
/// Matroska's family.
const EBML: Body = Body::Begins(|it| it.starts_with(b"\x1A\x45\xDF\xA3"));

/// No web page, and no SVG, which is one: both hold scripts. No plain text either, since a script is one. No archive, message
/// or note, which carry other files.
const ALLOWED: &[Kind] = &[
    Kind {
        endings: &["docx"],
        types: &["application/vnd.openxmlformats-officedocument.wordprocessingml.document"],
        body: Body::Office(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
        ),
    },
    Kind {
        endings: &["xlsx"],
        types: &["application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"],
        body: Body::Office(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
        ),
    },
    Kind {
        endings: &["pptx"],
        types: &["application/vnd.openxmlformats-officedocument.presentationml.presentation"],
        body: Body::Office(
            "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml",
        ),
    },
    Kind {
        endings: &["doc"],
        types: &["application/msword"],
        body: COMPOUND,
    },
    Kind {
        endings: &["xls"],
        types: &["application/vnd.ms-excel"],
        body: COMPOUND,
    },
    Kind {
        endings: &["ppt"],
        types: &["application/vnd.ms-powerpoint"],
        body: COMPOUND,
    },
    Kind {
        endings: &["odt"],
        types: &["application/vnd.oasis.opendocument.text"],
        body: Body::Named("application/vnd.oasis.opendocument.text"),
    },
    Kind {
        endings: &["ods"],
        types: &["application/vnd.oasis.opendocument.spreadsheet"],
        body: Body::Named("application/vnd.oasis.opendocument.spreadsheet"),
    },
    Kind {
        endings: &["odp"],
        types: &["application/vnd.oasis.opendocument.presentation"],
        body: Body::Named("application/vnd.oasis.opendocument.presentation"),
    },
    Kind {
        endings: &["rtf"],
        types: &["application/rtf", "text/rtf"],
        body: Body::Begins(|it| it.starts_with(b"{\\rtf")),
    },
    Kind {
        endings: &["pdf"],
        types: &["application/pdf"],
        body: Body::Begins(|it| it.starts_with(b"%PDF-")),
    },
    Kind {
        endings: &["epub"],
        types: &["application/epub+zip"],
        body: Body::Named("application/epub+zip"),
    },
    Kind {
        endings: &["png"],
        types: &["image/png"],
        body: Body::Begins(|it| it.starts_with(b"\x89PNG\r\n\x1A\n")),
    },
    Kind {
        endings: &["jpg", "jpeg"],
        types: &["image/jpeg"],
        body: Body::Begins(|it| it.starts_with(b"\xFF\xD8\xFF")),
    },
    Kind {
        endings: &["gif"],
        types: &["image/gif"],
        body: Body::Begins(|it| it.starts_with(b"GIF87a") || it.starts_with(b"GIF89a")),
    },
    Kind {
        endings: &["webp"],
        types: &["image/webp"],
        body: Body::Begins(|it| is_riff(it, b"WEBP")),
    },
    Kind {
        endings: &["tif", "tiff"],
        types: &["image/tiff"],
        body: Body::Begins(|it| it.starts_with(b"II*\0") || it.starts_with(b"MM\0*")),
    },
    Kind {
        endings: &["bmp"],
        types: &["image/bmp"],
        body: Body::Begins(|it| it.starts_with(b"BM")),
    },
    Kind {
        endings: &["heic", "heif"],
        types: &["image/heic", "image/heif"],
        body: BOXES,
    },
    Kind {
        endings: &["mp3"],
        types: &["audio/mpeg"],
        body: Body::Begins(|it| it.starts_with(b"ID3") || is_frame(it, |layer| layer != 0)),
    },
    Kind {
        endings: &["wav"],
        types: &["audio/wav", "audio/x-wav", "audio/vnd.wave"],
        body: Body::Begins(|it| is_riff(it, b"WAVE")),
    },
    Kind {
        endings: &["flac"],
        types: &["audio/flac", "audio/x-flac"],
        body: Body::Begins(|it| it.starts_with(b"fLaC")),
    },
    Kind {
        endings: &["ogg", "oga", "opus"],
        types: &["audio/ogg", "audio/opus"],
        body: Body::Begins(|it| it.starts_with(b"OggS")),
    },
    Kind {
        endings: &["m4a"],
        types: &["audio/mp4", "audio/x-m4a"],
        body: BOXES,
    },
    Kind {
        endings: &["aac"],
        types: &["audio/aac"],
        body: Body::Begins(|it| it.starts_with(b"ADIF") || is_frame(it, |layer| layer == 0)),
    },
    Kind {
        endings: &["mp4", "m4v"],
        types: &["video/mp4"],
        body: BOXES,
    },
    Kind {
        endings: &["mov"],
        types: &["video/quicktime"],
        body: Body::Begins(|it| {
            matches!(&it[4..8], b"ftyp" | b"moov" | b"wide" | b"mdat" | b"free")
        }),
    },
    Kind {
        endings: &["mkv"],
        types: &["video/x-matroska"],
        body: EBML,
    },
    Kind {
        endings: &["webm"],
        types: &["video/webm"],
        body: EBML,
    },
    Kind {
        endings: &["avi"],
        types: &["video/x-msvideo"],
        body: Body::Begins(|it| is_riff(it, b"AVI ")),
    },
];

/// Whether a frame of MPEG's sound comes first, whose layer is one of these. AAC's is 0.
fn is_frame(start: &[u8; START], is_layer: fn(u8) -> bool) -> bool {
    start[0] == 0xFF && start[1] >= 0xE0 && is_layer(start[1] >> 1 & 3)
}

fn is_riff(start: &[u8; START], of: &[u8; 4]) -> bool {
    start.starts_with(b"RIFF") && &start[8..12] == of
}

/// Whether a file of this name and media type may be opened, before anybody has its bytes. Case doesn't count, nor a media
/// type's parameters. The bytes may still say otherwise once they are here.
pub fn may_open(name: &str, media_type: &str) -> bool {
    named(name, media_type).is_some()
}

fn named(name: &str, media_type: &str) -> Option<&'static Kind> {
    let essence = media_type.split(';').next()?.trim();
    let (_, ending) = name.rsplit_once('.')?;
    let has = |list: &[&str], it: &str| list.iter().any(|one| one.eq_ignore_ascii_case(it));
    let mut allowed = ALLOWED.iter();
    allowed.find(|kind| has(kind.endings, ending) && has(kind.types, essence))
}

/// What a file turned out to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// What its name and its media type say, and that is allowed.
    Allowed,
    /// A document that says that it holds a macro.
    Macro,
    /// Something else, or of no kind that is allowed.
    Other,
}

impl Found {
    fn allowed_if(is_it: bool) -> Self {
        if is_it { Self::Allowed } else { Self::Other }
    }
}

/// What is in `file`, which has this name and this media type. It fails only where the file can't be read.
pub(crate) fn look(name: &str, media_type: &str, mut file: impl Read + Seek) -> io::Result<Found> {
    let Some(kind) = named(name, media_type) else {
        return Ok(Found::Other);
    };
    let mut start = Vec::with_capacity(START);
    file.by_ref().take(START as u64).read_to_end(&mut start)?;
    start.resize(START, 0);
    let mut head = [0; START];
    head.copy_from_slice(&start);
    if let Body::Begins(is_it) = kind.body {
        return Ok(Found::allowed_if(is_it(&head)));
    }
    // One with something before the archive is another kind too, whose bytes come first.
    if !head.starts_with(b"PK\x03\x04") {
        return Ok(Found::Other);
    }
    file.seek(SeekFrom::Start(0))?;
    // What can't be read as an archive isn't one. Should the disk fail here, the file isn't opened either.
    Ok(match kind.body {
        Body::Office(main) => office(file, main),
        Body::Named(name) => Found::allowed_if(is_named(file, name).unwrap_or(false)),
        Body::Begins(_) => Found::Other,
    })
}

/// How much is read of what an office document says it holds. One of a hundred slides has 30 KB.
const LISTED: u64 = 1 << 20;

/// The most bytes that are read of an archive, for all that is looked at in it. Most of that is its directory, in which a
/// part takes some 100 bytes, so this is some 50,000 parts. It bounds the time: none of it is held but a [`BLOCK`].
const READ: u64 = 5 << 20;

/// How much of the directory is held at once. A part whose name and notes are longer than this isn't read, nor its archive.
const BLOCK: usize = 1 << 16;

/// An archive's file, and how many bytes may yet be read of it. Past that each read fails.
struct Bounded<R>(RefCell<(R, u64)>);

impl<R: Read + Seek> ReaderAt for Bounded<R> {
    fn read_at(&self, into: &mut [u8], at: u64) -> io::Result<usize> {
        let (file, left) = &mut *self.0.borrow_mut();
        if *left == 0 && !into.is_empty() {
            return Err(io::Error::other("more is read of it than may be"));
        }
        file.seek(SeekFrom::Start(at))?;
        let read = file.take(*left).read(into)?;
        *left -= read as u64;
        Ok(read)
    }
}

/// What the part `name` of an archive holds, where there is one of that name, whose case doesn't count, and it is no longer
/// than `most`. None where `is_refused` says so of any part.
///
/// The archive's directory is the one that the end of the file tells of, and has to lie right before that end. So there is
/// one place where it can be, whichever of its three numbers a program goes by.
fn part_of<R: Read + Seek>(
    mut file: R,
    name: &str,
    most: u64,
    is_refused: impl Fn(&ZipFileHeaderRecord<'_>) -> bool,
) -> Option<Vec<u8>> {
    /// The end's length, without a comment.
    const END: usize = 22;
    let from = file.seek(SeekFrom::End(0)).ok()?.checked_sub(END as u64)?;
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut end = [0; END];
    file.read_exact(&mut end).ok()?;
    let u32_at = |at: usize| Some(u64::from(u32::from_le_bytes(*end[at..].first_chunk()?)));
    let (size, start) = (u32_at(12)?, u32_at(16)?);
    // A number at its most calls for the larger record, for more than 65,534 parts or 4 GB.
    let is_large =
        end[8..10] == [0xFF; 2] || end[10..12] == [0xFF; 2] || size.max(start) == u32::MAX.into();
    if is_large || start + size != from {
        return None;
    }

    let mut block = vec![0; BLOCK];
    let file = Bounded(RefCell::new((file, READ)));
    let locator = ZipLocator::new().max_search_space(END as u64);
    let archive = locator.locate_in_reader(file, &mut block, from + END as u64);
    let archive = archive.ok()?;
    let (mut parts, mut count, mut found) = (archive.entries(&mut block), 0, None);
    while let Some(part) = parts.next_entry().ok()? {
        count += 1;
        let is_it = part
            .file_path()
            .as_ref()
            .eq_ignore_ascii_case(name.as_bytes());
        let is_second = is_it && found.is_some();
        if is_second || is_refused(&part) {
            return None;
        }
        if is_it {
            found = Some((part.wayfinder(), part.compression_method()));
        }
    }
    if count != archive.entries_hint() {
        return None;
    }
    let (way, method) = found?;
    let part = archive.get_entry(way).ok()?;
    let mut held = Vec::new();
    let read = match method {
        CompressionMethod::STORE => part
            .verifying_reader(part.reader())
            .take(most + 1)
            .read_to_end(&mut held),
        CompressionMethod::DEFLATE => part
            .verifying_reader(DeflateDecoder::new(part.reader()))
            .take(most + 1)
            .read_to_end(&mut held),
        _ => return None,
    };
    (read.ok()? as u64 <= most).then_some(held)
}

/// What an office document is: allowed where the list of its parts has a main one of the type `main`, and no macros.
fn office(file: impl Read + Seek, main: &str) -> Found {
    // Where the list says nothing of it, a program might still find it.
    let has_macro = Cell::new(false);
    let is_macro = |part: &ZipFileHeaderRecord<'_>| {
        let is_it = has_ignoring_case(part.file_path().as_ref(), b"vbaproject");
        has_macro.set(has_macro.get() || is_it);
        is_it
    };
    let list = part_of(file, "[Content_Types].xml", LISTED, is_macro);
    if has_macro.get() {
        return Found::Macro;
    }
    let Some(list) = list.and_then(|it| String::from_utf8(it).ok()) else {
        return Found::Other;
    };
    let list = list.to_ascii_lowercase();
    let has = |words: [&str; 2]| words.iter().any(|it| list.contains(it));
    if has(["macroenabled", "vbaproject"]) {
        return Found::Macro;
    }
    // A letter written by its number, or a comment, could hide one type or show another.
    let main = format!("\"{}\"", main.to_ascii_lowercase());
    Found::allowed_if(!has(["&#", "<!"]) && list.contains(&main))
}

/// Whether an archive's first part is the one that names its type, not packed, as its standard asks, with this name in it.
fn is_named(file: impl Read + Seek, name: &str) -> Option<bool> {
    // The one that lies first has to be this, so any other that says it lies there is refused with it.
    let is_out_of_place = |part: &ZipFileHeaderRecord<'_>| {
        let is_it = part.file_path().as_ref() == b"mimetype";
        let is_first = part.local_header_offset() == 0;
        is_it != is_first || is_it && part.compression_method() != CompressionMethod::STORE
    };
    let found = part_of(file, "mimetype", name.len() as u64 + 2, is_out_of_place)?;
    Some(found.trim_ascii_end() == name.as_bytes())
}

fn has_ignoring_case(text: &[u8], word: &[u8]) -> bool {
    text.windows(word.len())
        .any(|it| it.eq_ignore_ascii_case(word))
}
