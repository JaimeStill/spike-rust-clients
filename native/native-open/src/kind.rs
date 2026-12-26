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

/// The most bytes that are read of an archive, for all that is looked at in it. Most of that is its directory, which
/// `ZipArchive` holds in memory whole. A part takes some 100 bytes there, so this is some 50,000 parts.
const READ: u64 = 5 << 20;

/// A file of which no more than so many bytes are read, whoever reads and whatever the file says of its own lengths. Past
/// that each read fails.
struct Bounded<R> {
    file: R,
    left: u64,
}

impl<R: Read> Read for Bounded<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 && !into.is_empty() {
            return Err(io::Error::other("more is read of it than may be"));
        }
        let most = usize::try_from(self.left).unwrap_or(usize::MAX);
        let most = most.min(into.len());
        let read = self.file.read(&mut into[..most])?;
        self.left -= read as u64;
        Ok(read)
    }
}

impl<R: Seek> Seek for Bounded<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}

/// The archive, where it is the one that the last end of the file tells of: that end is the last of the file, without a
/// comment, and the directory lies right before it, at the place and in the length that it tells, on this one disk.
///
/// `ZipArchive` may turn to an earlier end for reasons of its own, and a document that holds another has one. So what it
/// read is held against the last end once it is open: from the same place it reads the same parts, and as many, unless two
/// have one name. The person's program looks from behind too, and takes that one.
///
/// Before it reads a directory it makes room for as many parts as it is told of: 65,535 at the most, but for the larger
/// record, for more than those or for 4 GB. So an archive with the place of such a record in reach isn't opened.
fn opened<R: Read + Seek>(mut file: R) -> Option<ZipArchive<Bounded<R>>> {
    /// The end without a comment.
    const END: usize = 22;
    /// The place of the larger record, which lies before an end, an end with the longest comment, and some bytes more that
    /// `ZipArchive` looks at.
    const REACH: u64 = (20 + END + (1 << 16) + 4) as u64;
    let length = file.seek(SeekFrom::End(0)).ok()?;
    let from = length.saturating_sub(REACH);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut last = Vec::new();
    file.by_ref().take(REACH).read_to_end(&mut last).ok()?;
    let end: &[u8; END] = last.last_chunk()?;
    if !end.starts_with(b"PK\x05\x06") || last.windows(4).any(|it| it == b"PK\x06\x07") {
        return None;
    }
    let u32_at = |at: usize| Some(u64::from(u32::from_le_bytes(*end[at..].first_chunk()?)));
    let (size, start) = (u32_at(12)?, u32_at(16)?);
    let is_one_disk = end[4..8] == [0; 4] && end[8..10] == end[10..12];
    if !is_one_disk || start + size + END as u64 != length {
        return None;
    }
    let parts = usize::from(u16::from_le_bytes([end[10], end[11]]));
    file.seek(SeekFrom::Start(0)).ok()?;
    let archive = ZipArchive::new(Bounded { file, left: READ }).ok()?;
    let is_it = archive.central_directory_start() == start && archive.len() == parts;
    is_it.then_some(archive)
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
