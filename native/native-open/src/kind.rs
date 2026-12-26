//! What may be opened by another program: a list of what is allowed, and nothing else.
//!
//! A file comes from anybody who may upload one, and so do its name and its media type. A system picks the program by the
//! name, so a name that lies would have it run what a person took for a document. So three have to agree: the name's
//! ending, the media type, and what the bytes themselves begin with or hold.

use std::io::{self, Read, Seek, SeekFrom};
use zip::ZipArchive;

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

/// Whether what is in `file` is what its name and its media type say, and that is allowed. It fails only where the file
/// can't be read.
pub(crate) fn is_allowed(
    name: &str,
    media_type: &str,
    mut file: impl Read + Seek,
) -> io::Result<bool> {
    let Some(kind) = named(name, media_type) else {
        return Ok(false);
    };
    let mut start = Vec::with_capacity(START);
    file.by_ref().take(START as u64).read_to_end(&mut start)?;
    start.resize(START, 0);
    let mut head = [0; START];
    head.copy_from_slice(&start);
    if let Body::Begins(is_it) = kind.body {
        return Ok(is_it(&head));
    }
    // One with something before the archive is another kind too, whose bytes come first.
    if !head.starts_with(b"PK\x03\x04") {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(0))?;
    // What can't be read as an archive isn't one. Should the disk fail here, the file isn't opened either.
    Ok(match kind.body {
        Body::Office(main) => is_office(file, main),
        Body::Named(name) => is_named(file, name),
        Body::Begins(_) => None,
    }
    .unwrap_or(false))
}

/// How much is read of what an office document says it holds. One of a hundred slides has 30 KB.
const LISTED: u64 = 1 << 20;

/// How long an archive's directory may be, which lists its parts and is held in memory. A part takes some 100 bytes of it, so
/// this is some 40,000 parts.
const DIRECTORY: u64 = 4 << 20;

/// The archive, where its directory is no longer than [`DIRECTORY`]: `ZipArchive` holds all of it, whatever its length, and
/// makes room for as many parts as it is told of.
///
/// So its end is read first, and has to be such that there is one directory to find and this is it: nothing after its record,
/// no comment, none of the larger records for more than 65,534 parts or 4 GB, and the directory right before it.
fn opened<R: Read + Seek>(mut file: R) -> Option<ZipArchive<R>> {
    /// The locator of the larger record, and the record.
    const END: usize = 20 + 22;
    let length = file.seek(SeekFrom::End(0)).ok()?;
    let from = length.checked_sub(END as u64)?;
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut end = [0; END];
    file.read_exact(&mut end).ok()?;
    let (before, record) = end.split_at(20);
    let u16_at = |at: usize| u16::from_le_bytes([record[at], record[at + 1]]);
    let u32_at = |at: usize| u64::from(u16_at(at)) | u64::from(u16_at(at + 2)) << 16;
    let (parts, size, start, comment) = (u16_at(10), u32_at(12), u32_at(16), u16_at(20));
    let is_plain = record.starts_with(b"PK\x05\x06")
        && !before.starts_with(b"PK\x06\x07")
        && comment == 0
        && parts != u16::MAX
        && start + size + record.len() as u64 == length;
    if !is_plain || size > DIRECTORY {
        return None;
    }
    file.seek(SeekFrom::Start(0)).ok()?;
    ZipArchive::new(file).ok()
}

/// Whether an office document's list of its parts has a main one of the type `main`, and no macros.
fn is_office(file: impl Read + Seek, main: &str) -> Option<bool> {
    let mut archive = opened(file)?;
    // Where the list says nothing of it, a program might still find it.
    let is_macro = |it: &[u8]| has_ignoring_case(it, b"vbaproject");
    if archive.file_names_raw().any(is_macro) {
        return Some(false);
    }
    let part = archive.by_name("[Content_Types].xml").ok()?;
    let mut list = String::new();
    part.take(LISTED + 1).read_to_string(&mut list).ok()?;
    let list = list.to_ascii_lowercase();
    // A letter written by its number, or a comment, could hide one type or show another.
    let hides = ["&#", "<!", "macroenabled", "vbaproject"];
    let is_whole = list.len() as u64 <= LISTED;
    let is_plain = is_whole && !hides.iter().any(|it| list.contains(it));
    let main = format!("\"{}\"", main.to_ascii_lowercase());
    Some(is_plain && list.contains(&main))
}

/// Whether an archive's first part is the one that names its type, not packed, as its standard asks, with this name in it.
fn is_named(file: impl Read + Seek, name: &str) -> Option<bool> {
    let mut archive = opened(file)?;
    let part = archive.by_name("mimetype").ok()?;
    if part.header_start() != 0 || part.compression() != zip::CompressionMethod::Stored {
        return Some(false);
    }
    let mut found = Vec::new();
    let most = name.len() as u64 + 2;
    part.take(most).read_to_end(&mut found).ok()?;
    Some(found.trim_ascii_end() == name.as_bytes())
}

fn has_ignoring_case(text: &[u8], word: &[u8]) -> bool {
    text.windows(word.len())
        .any(|it| it.eq_ignore_ascii_case(word))
}
