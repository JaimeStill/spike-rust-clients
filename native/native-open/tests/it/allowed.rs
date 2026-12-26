//! What is allowed, over names, media types and bytes that agree and that don't.

use crate::files::{
    DOCM_MAIN, DOCX, EPUB, Folder, ODT, PPTX, XLSX, archive, listed, main_of, named, office,
};
use native_fixture::desktop::{BOUND, Desktop};
use native_open::kind::may_open;
use native_open::opener::{Answer, Opener};
use std::sync::mpsc;

const COMPOUND: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1 the rest of it";
const BOXES: &[u8] = b"\0\0\0\x18ftypisom\0\0\0\0";
const EBML: &[u8] = b"\x1A\x45\xDF\xA3 the rest";

/// A file of each kind that is allowed: its name, its media type and its bytes.
fn allowed() -> Vec<(&'static str, &'static str, Vec<u8>)> {
    vec![
        ("a.docx", DOCX, office(&main_of(DOCX))),
        ("a.xlsx", XLSX, office(&main_of(XLSX))),
        ("a.pptx", PPTX, office(&main_of(PPTX))),
        ("a.doc", "application/msword", COMPOUND.into()),
        ("a.xls", "application/vnd.ms-excel", COMPOUND.into()),
        ("a.ppt", "application/vnd.ms-powerpoint", COMPOUND.into()),
        ("a.odt", ODT, named(ODT)),
        (
            "a.ods",
            "application/vnd.oasis.opendocument.spreadsheet",
            named("application/vnd.oasis.opendocument.spreadsheet"),
        ),
        (
            "a.odp",
            "application/vnd.oasis.opendocument.presentation",
            named("application/vnd.oasis.opendocument.presentation"),
        ),
        ("a.rtf", "application/rtf", b"{\\rtf1 a}".into()),
        ("a.pdf", "application/pdf", b"%PDF-1.7".into()),
        ("a.epub", EPUB, named(EPUB)),
        ("a.png", "image/png", b"\x89PNG\r\n\x1A\n".into()),
        ("a.jpg", "image/jpeg", b"\xFF\xD8\xFF\xE0".into()),
        ("a.gif", "image/gif", b"GIF89a".into()),
        ("a.webp", "image/webp", b"RIFF\0\0\0\0WEBP".into()),
        ("a.tiff", "image/tiff", b"II*\0".into()),
        ("a.bmp", "image/bmp", b"BM\0\0".into()),
        ("a.heic", "image/heic", BOXES.into()),
        ("a.mp3", "audio/mpeg", b"ID3\x04".into()),
        ("a.wav", "audio/wav", b"RIFF\0\0\0\0WAVE".into()),
        ("a.flac", "audio/flac", b"fLaC".into()),
        ("a.ogg", "audio/ogg", b"OggS".into()),
        ("a.m4a", "audio/mp4", BOXES.into()),
        ("a.aac", "audio/aac", b"\xFF\xF1\x50".into()),
        ("a.mp4", "video/mp4", BOXES.into()),
        ("a.mov", "video/quicktime", b"\0\0\0\x08wide".into()),
        ("a.mkv", "video/x-matroska", EBML.into()),
        ("a.webm", "video/webm", EBML.into()),
        ("a.avi", "video/x-msvideo", b"RIFF\0\0\0\0AVI ".into()),
    ]
}

/// What an opener on a bus of the test's own says of a file, and whether the bus was reached.
fn asked(folder: &Folder, name: &str, media_type: &str, bytes: &[u8]) -> Result<(), Answer> {
    let desktop = Desktop::new(true);
    let file = folder.file(name, bytes);
    let (tell, told) = mpsc::channel();
    let opener = Opener::over(&desktop.address);
    let opening = opener.open(&file, media_type, move |it| _ = tell.send(it));
    if let Ok(answer) = told.try_recv() {
        assert!(!desktop.was_reached(), "{name}, {media_type}");
        return Err(answer);
    }
    let asked = desktop.asked.recv_timeout(BOUND).unwrap();
    assert!(
        asked.bytes == bytes,
        "{name}: all of it, from its beginning"
    );
    drop(opening);
    Ok(())
}

#[test]
fn each_kind_on_the_list_is_handed_over() {
    let folder = Folder::new("allowed");
    for (name, media_type, bytes) in allowed() {
        assert!(may_open(name, media_type), "{name}");
        assert_eq!(asked(&folder, name, media_type, &bytes), Ok(()), "{name}");
    }
    let shouted = office(&main_of(DOCX));
    let of = "Application/VND.openxmlformats-officedocument.wordprocessingml.document; a=b";
    assert_eq!(asked(&folder, "A.B.DOCX", of, &shouted), Ok(()));
}

/// Every name with every media type and every file's bytes: only what agrees in all three is handed over.
#[test]
fn a_file_whose_name_type_and_bytes_disagree_reaches_no_opener() {
    /// The kinds that begin alike, which only the name and the media type tell apart.
    fn alike(name: &str) -> &str {
        match name {
            "a.doc" | "a.xls" | "a.ppt" => "compound",
            "a.heic" | "a.m4a" | "a.mp4" => "boxes",
            "a.mkv" | "a.webm" => "ebml",
            name => name,
        }
    }
    let folder = Folder::new("disagree");
    let kinds = allowed();
    let mut opened = 0;
    for (name, _, _) in &kinds {
        for (of, media_type, _) in &kinds {
            for (bytes_of, _, bytes) in &kinds {
                let is_so = name == of && alike(name) == alike(bytes_of);
                // A film of Apple's may begin as one of MP4's.
                let is_so = is_so || (*name, *of, alike(bytes_of)) == ("a.mov", "a.mov", "boxes");
                // One bus for each ask that is refused before it is reached would be slow, and one that is reached has its own.
                if is_so {
                    opened += 1;
                    continue;
                }
                let file = folder.file(name, bytes);
                let (tell, told) = mpsc::channel();
                let nobody = Opener::over("unix:path=/nobody");
                let _opening = nobody.open(&file, media_type, move |it| _ = tell.send(it));
                let said = told.try_recv();
                assert_eq!(
                    said,
                    Ok(Answer::Refused),
                    "{name}, {media_type}, {bytes_of}"
                );
            }
        }
    }
    assert_eq!(opened, 30 + 6 + 6 + 2 + 3);
}

#[test]
fn what_may_run_or_carries_other_files_is_never_opened() {
    let folder = Folder::new("never");
    let zipped = archive(&[("a", b"a")], true);
    let cases: [(&str, &str, &[u8]); 26] = [
        ("a.exe", "application/x-msdownload", b"MZ"),
        ("a.exe", "application/pdf", b"%PDF-1.7"),
        ("a.pdf.exe", "application/pdf", b"%PDF-1.7"),
        ("a.pdf", "application/pdf", b"MZ"),
        ("a.pdf", "application/pdf", b" %PDF-1.7"),
        ("a.pdf", "application/pdf", b""),
        ("a.pdf", "application/octet-stream", b"%PDF-1.7"),
        ("a.pdf", "", b"%PDF-1.7"),
        ("pdf", "application/pdf", b"%PDF-1.7"),
        ("a.pdf ", "application/pdf", b"%PDF-1.7"),
        ("a.desktop", "application/x-desktop", b"[Desktop Entry]"),
        ("a.desktop", "text/plain", b"[Desktop Entry]"),
        ("a.sh", "text/x-shellscript", b"#!/bin/sh"),
        ("a.txt", "text/plain", b"a"),
        ("a.bat", "text/plain", b"del"),
        ("a.lnk", "application/x-ms-shortcut", b"L\0\0\0"),
        ("a.url", "text/plain", b"[InternetShortcut]"),
        ("a.html", "text/html", b"<html>"),
        ("a.svg", "image/svg+xml", b"<svg/>"),
        ("a.png", "image/svg+xml", b"<svg/>"),
        ("a.jar", "application/java-archive", &zipped),
        ("a.zip", "application/zip", &zipped),
        (
            "a.docm",
            "application/vnd.ms-word.document.macroEnabled.12",
            &zipped,
        ),
        ("a.msi", "application/x-msi", COMPOUND),
        ("a.msg", "application/vnd.ms-outlook", COMPOUND),
        ("a.csv", "text/csv", b"=cmd|' /C calc'!A0"),
    ];
    for (name, media_type, bytes) in cases {
        let said = asked(&folder, name, media_type, bytes);
        assert_eq!(said, Err(Answer::Refused), "{name}, {media_type}");
    }
}

/// A Word document with macros that is called one without them, in each way that says so and in some that hide it.
#[test]
fn an_office_document_with_macros_is_refused_whatever_it_is_called() {
    let folder = Folder::new("macros");
    let main = main_of(DOCX);
    let document = ("word/document.xml", &b"<w/>"[..]);
    let of = |list: &[u8], more: &str| {
        archive(
            &[("[Content_Types].xml", list), document, (more, b"a")],
            true,
        )
    };
    let binary = r#"<Default Extension="bin" ContentType="application/vnd.ms-office.vbaProject"/>"#;
    let hidden = "application/vnd.ms-word.document.&#109;acroEnabled.main+xml";
    let comment = format!("<!-- \"{main}\" -->");
    let plain = listed(&main, "");
    let long = format!("<!--{}-->", " ".repeat(1 << 20)).replace("<!", "<x");
    let cases = [
        ("its main part", office(DOCM_MAIN)),
        ("a type beside", of(&listed(&main, binary), "a")),
        ("a part alone", of(&plain, "word/vbaProject.bin")),
        ("a part in capitals", of(&plain, "word/VBAPROJECT.BIN")),
        (
            "both of them",
            of(&listed(DOCM_MAIN, binary), "word/vbaProject.bin"),
        ),
        ("a letter by its number", of(&listed(&main, hidden), "a")),
        ("a comment", of(&listed(hidden, &comment), "a")),
        ("a comment alone", of(&listed(DOCM_MAIN, &comment), "a")),
        ("no list", archive(&[document], true)),
        ("a list too long", of(&listed(&main, &long), "a")),
        ("another document's", office(&main_of(XLSX))),
        ("no archive", b"PK\x03\x04 and nothing".into()),
    ];
    // What says plainly that it holds one is told apart from what may only hide it.
    let plainly = [
        "its main part",
        "a type beside",
        "a part alone",
        "a part in capitals",
        "both of them",
        "a comment alone",
    ];
    for (what, bytes) in cases {
        let said = asked(&folder, "a.docx", DOCX, &bytes);
        let why = if plainly.contains(&what) {
            Answer::Macro
        } else {
            Answer::Refused
        };
        assert_eq!(said, Err(why), "{what}");
    }
    // The same without any of it is handed over.
    assert_eq!(asked(&folder, "a.docx", DOCX, &of(&plain, "a")), Ok(()));
    // Something before the archive is what a program may take it for.
    let mut before = b"MZ".to_vec();
    before.extend(of(&plain, "a"));
    let said = asked(&folder, "a.docx", DOCX, &before);
    assert_eq!(said, Err(Answer::Refused));
}

/// An archive's directory with these parts more in it, each of `length` bytes: only the directory has them, so it is quickly
/// made and nothing else is long.
fn with_parts(bytes: &[u8], parts: usize, length: usize) -> Vec<u8> {
    let (body, end) = bytes.split_at(bytes.len() - 22);
    let mut file = body.to_vec();
    let name = length - 46;
    for part in 0..parts {
        let mut entry = vec![b'a'; length];
        entry[..46].fill(0);
        entry[..6].copy_from_slice(b"PK\x01\x02\x14\0");
        entry[6..8].copy_from_slice(&[20, 0]);
        entry[28..30].copy_from_slice(&u16::try_from(name).unwrap().to_le_bytes());
        // Where it lies, which is not where the first one does.
        entry[42] = 1;
        entry[46..54].copy_from_slice(format!("{part:08}").as_bytes());
        file.extend(entry);
    }
    let count = u16::from_le_bytes([end[10], end[11]]) + u16::try_from(parts).unwrap();
    let size = u32::from_le_bytes(end[12..16].try_into().unwrap());
    let size = size + u32::try_from(parts * length).unwrap();
    let mut end = end.to_vec();
    end[8..10].copy_from_slice(&count.to_le_bytes());
    end[10..12].copy_from_slice(&count.to_le_bytes());
    end[12..16].copy_from_slice(&size.to_le_bytes());
    file.extend(end);
    file
}

/// The same with one part more, and an end that tells of as many as before.
fn with_parts_untold(bytes: &[u8]) -> Vec<u8> {
    let mut file = with_parts(bytes, 1, 100);
    let at = file.len() - 22 + 8;
    file[at] -= 1;
    file[at + 2] -= 1;
    file
}

/// Of a directory that is too long no more is read than may be, whatever is told of its length.
#[test]
fn an_archive_with_a_directory_too_long_isn_t_read() {
    let folder = Folder::new("directory");
    for (name, media_type, bytes) in archives() {
        let long = |parts| with_parts(&bytes, parts, 60_000);
        assert_eq!(asked(&folder, name, media_type, &long(85)), Ok(()));
        let mut short = long(90);
        let at = short.len() - 22 + 12;
        short[at..at + 4].copy_from_slice(&1000_u32.to_le_bytes());
        for bytes in [long(90), short] {
            let said = asked(&folder, name, media_type, &bytes);
            assert_eq!(said, Err(Answer::Refused), "{name}");
        }
    }
}

fn archives() -> [(&'static str, &'static str, Vec<u8>); 2] {
    [
        ("a.docx", DOCX, office(&main_of(DOCX))),
        ("a.odt", ODT, named(ODT)),
    ]
}

/// What is looked at is what the last end tells of, and nothing else is opened: each of these holds an allowed document that
/// a reader may find.
#[test]
fn an_archive_is_read_by_its_last_end_alone() {
    let folder = Folder::new("ends");
    for (name, media_type, bytes) in archives() {
        let end = bytes.len() - 22;
        let changed = |at: usize, to: &[u8]| {
            let mut bytes = bytes.clone();
            bytes[end + at..end + at + to.len()].copy_from_slice(to);
            bytes
        };
        // The larger record and its place, as the last part's comment, where a reader looks for it. It tells of the same
        // archive's directory, but for a part that is before it.
        let start = u32::from_le_bytes(bytes[end + 16..end + 20].try_into().unwrap());
        let mut record = [
            &b"PK\x06\x06"[..],
            &44_u64.to_le_bytes(),
            &[45, 0, 45, 0],
            &[0; 8],
        ]
        .concat();
        for number in [0, 0, 0, u64::from(start) - 1] {
            record.extend(number.to_le_bytes());
        }
        record.extend(b"PK\x06\x07\0\0\0\0");
        record.extend((end as u64).to_le_bytes());
        record.extend(1_u32.to_le_bytes());
        let mut located = bytes.clone();
        located.splice(end..end, record.iter().copied());
        let mut as_comment = located.clone();
        let last = bytes
            .windows(4)
            .rposition(|it| it == b"PK\x01\x02")
            .unwrap();
        as_comment[last + 32] = 76;
        as_comment[end + 76 + 12] += 76;
        // It counts only where one of the end's own numbers is at its most. Here that is how many parts there are, and the
        // record, which lies between the directory and the end, tells of this very document.
        let mut called_for = located.clone();
        let size = (called_for.len() - 22) as u32 - start;
        for (at, number) in [(24, 2), (32, 2), (40, size), (48, start)] {
            called_for[end + at..end + at + 4].copy_from_slice(&number.to_le_bytes());
        }
        let at = called_for.len() - 22;
        called_for[at + 8..at + 12].fill(0xFF);
        called_for[at + 12..at + 16].copy_from_slice(&size.to_le_bytes());
        let said = asked(&folder, name, media_type, &as_comment);
        assert_eq!(said, Ok(()), "{name}");
        // A second end after the whole, with these fields: the number of this disk, of the directory's, the parts here and
        // in all, the directory's length and place, and how long a comment is to come.
        let ended = |disks: [u8; 2], parts: [u8; 2], size: usize, comment: u8| {
            let start = u32::try_from(bytes.len() - size).unwrap();
            let size = u32::try_from(size).unwrap();
            let mut file = bytes.clone();
            file.extend(b"PK\x05\x06");
            file.extend([disks[0], 0, disks[1], 0, parts[0], 0, parts[1], 0]);
            file.extend(size.to_le_bytes());
            file.extend(start.to_le_bytes());
            file.extend([comment, 0]);
            file
        };
        let as_many = [bytes[end + 10]; 2];
        // Its numbers are right and it is no end, so a reader goes back to the one before.
        let mut unmarked = ended([0; 2], as_many, 0, 0);
        unmarked[bytes.len()] = b'p';
        let cases = [
            (
                "as many parts and no directory",
                ended([0; 2], as_many, 0, 0),
            ),
            (
                "as many, none in its directory",
                ended([0; 2], as_many, 22, 0),
            ),
            ("the numbers of an end without its mark", unmarked),
            ("of nothing", ended([0; 2], [0; 2], 0, 0)),
            ("another disk", ended([1, 0], [0; 2], 0, 0)),
            ("another disk's directory", ended([0, 1], [0; 2], 0, 0)),
            ("two counts", ended([0; 2], [0, 1], 0, 0)),
            ("a part and no directory", ended([0; 2], [1; 2], 0, 0)),
            ("no part in its directory", ended([0; 2], [1; 2], 22, 0)),
            ("a comment to come", ended([0; 2], [0; 2], 0, 1)),
            ("a comment", [&changed(20, &[1, 0])[..], b"a"].concat()),
            ("something after it", [&bytes[..], b"a"].concat()),
            ("a length that isn't so", changed(12, &[1, 0, 0, 0])),
            ("a place that isn't so", changed(16, &[1, 0, 0, 0])),
            ("the larger record's place", located),
            ("the larger record, which its end calls for", called_for),
            ("a part more than its end tells", with_parts_untold(&bytes)),
            ("no end", bytes[..end].to_vec()),
            ("cut", bytes[..30].to_vec()),
        ];
        for (what, bytes) in cases {
            let said = asked(&folder, name, media_type, &bytes);
            assert_eq!(said, Err(Answer::Refused), "{name}: {what}");
        }
    }
    // A part that says it lies where the one lies that names the type.
    let mut first = with_parts(&named(ODT), 1, 100);
    let at = first.len() - 22 - 100 + 42;
    first[at] = 0;
    assert_eq!(asked(&folder, "a.odt", ODT, &first), Err(Answer::Refused));
    // As a document with a chart holds the chart's table.
    let within = office(&main_of(XLSX));
    let list = listed(&main_of(DOCX), "");
    let parts = [("[Content_Types].xml", &*list), ("word/a.xlsx", &within)];
    let holds = archive(&parts, false);
    assert_eq!(asked(&folder, "a.docx", DOCX, &holds), Ok(()));
    // Two lists of what it holds: a program may go by the other, and case doesn't count.
    let macros = listed(DOCM_MAIN, "");
    for other in ["[Content_Types].xm_", "[CONTENT_TYPES].xm_"] {
        let mut lists = archive(&[(other, &macros), parts[0]], false);
        // Its last letter, in the directory, where no two may be alike as it is made.
        let name = other.as_bytes();
        let at = lists
            .windows(name.len())
            .rposition(|it| it == name)
            .unwrap();
        lists[at + name.len() - 1] = b'l';
        let said = asked(&folder, "a.docx", DOCX, &lists);
        assert_eq!(said, Err(Answer::Refused), "{other}");
    }
    let mut twice = archive(&[parts[0], ("b", b"b"), ("c", b"c")], false);
    let last = twice
        .windows(4)
        .rposition(|it| it == b"PK\x01\x02")
        .unwrap();
    twice[last + 46] = b'b';
    // Two of any other name are nothing to what is looked for.
    assert_eq!(asked(&folder, "a.docx", DOCX, &twice), Ok(()));
    // The same, where the last end tells of two parts and is another disk's, and the whole three stand in an earlier end,
    // which is the last part's comment. A reader that turns to that one has two names, from the same place.
    let (mut two, mut three) = (twice.clone(), twice.split_off(twice.len() - 22));
    two[last + 32] = 22;
    three[4..6].copy_from_slice(&[0, 0]);
    let mut end = two.split_off(two.len() - 22);
    end[4..12].copy_from_slice(&[1, 0, 0, 0, 2, 0, 2, 0]);
    end[12] += 22;
    let mut unmarked = end.clone();
    (unmarked[0], unmarked[4]) = (b'p', 0);
    for end in [end, unmarked] {
        let hidden = [&two[..], &three, &end].concat();
        let said = asked(&folder, "a.docx", DOCX, &hidden);
        assert_eq!(said, Err(Answer::Refused));
    }
}

#[test]
fn an_archive_that_names_itself_does_so_first_and_plainly() {
    let folder = Folder::new("named");
    let kind = ODT.as_bytes();
    let longer = format!("{ODT}-master");
    let cases = [
        (
            "not first",
            archive(&[("a", b"a"), ("mimetype", kind)], false),
        ),
        ("packed", archive(&[("mimetype", kind)], true)),
        ("not at all", archive(&[("a", b"a")], false)),
        ("as another", named(&longer)),
    ];
    for (what, bytes) in cases {
        let said = asked(&folder, "a.odt", ODT, &bytes);
        assert_eq!(said, Err(Answer::Refused), "{what}");
    }
    let ended = format!("{ODT}\n");
    assert_eq!(asked(&folder, "a.odt", ODT, &named(&ended)), Ok(()));
}
