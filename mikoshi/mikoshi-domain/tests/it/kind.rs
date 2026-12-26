//! What untrusted content is shown as.

use mikoshi_domain::content::kind::{Called, Kind, decode, media_type_of, name_of, sniff};

#[test]
fn the_media_type_says_what_it_is_shown_as() {
    for (media_type, kind) in [
        ("text/plain", Kind::Text),
        ("Text/Markdown; charset=utf-8", Kind::Markdown),
        (" application/json ;x=y", Kind::Json),
        ("application/ld+json", Kind::Json),
        ("application/atom+xml", Kind::Text),
        ("application/x-yaml", Kind::Text),
        ("image/png", Kind::Image),
        ("image/svg+xml", Kind::Text),
        ("application/pdf", Kind::Pdf),
        ("audio/flac", Kind::Audio),
        ("video/mp4", Kind::Video),
        ("application/octet-stream", Kind::Unknown),
        ("application/zip", Kind::Closed),
        (media_type_of("a.docx"), Kind::Closed),
        (media_type_of("a.xlsx"), Kind::Closed),
        (media_type_of("a.pptx"), Kind::Closed),
        (media_type_of("a.odt"), Kind::Closed),
        (
            "application/vnd.oasis.opendocument.text-flat-xml",
            Kind::Unknown,
        ),
        (media_type_of("a.epub"), Kind::Closed),
        ("application/vnd.ms-outlook", Kind::Closed),
        ("application/vnd.ms-outlook-pst", Kind::Closed),
        ("application/onenote", Kind::Closed),
        // Each may be read as a text, an Excel file since a CSV can come as one.
        (media_type_of("a.xls"), Kind::Unknown),
        (media_type_of("a.rtf"), Kind::Unknown),
        (media_type_of("a.eml"), Kind::Unknown),
        ("", Kind::Unknown),
        ("text", Kind::Text),
        ("pdf", Kind::Unknown),
    ] {
        assert_eq!(Kind::of(media_type), kind, "{media_type:?}");
    }
}

#[test]
fn a_name_only_suggests_a_type() {
    for (name, media_type) in [
        ("tape.FLAC", "audio/flac"),
        ("notes.tar.md", "text/markdown"),
        ("README", "application/octet-stream"),
        (".json", "application/json"),
        ("a.", "application/octet-stream"),
        ("a.pdf\r\nx: y", "application/octet-stream"),
    ] {
        assert_eq!(media_type_of(name), media_type, "{name:?}");
    }
}

/// Each type that a name suggests has words, but for the one that says nothing; and so do those that look like them.
#[test]
fn a_kind_is_called_by_its_name_where_there_is_one() {
    for (media_type, one, many) in [
        (media_type_of("a.docx"), "Word document", "Word documents"),
        (
            " Application/MSWord ; x=y",
            "Word document",
            "Word documents",
        ),
        ("video/mp4", "MP4 video", "MP4 videos"),
        ("application/pdf", "PDF document", "PDF documents"),
        (
            "application/vnd.ms-outlook",
            "Outlook message",
            "Outlook messages",
        ),
        (
            "application/vnd.ms-outlook-pst",
            "Outlook data file",
            "Outlook data files",
        ),
        ("application/onenote", "OneNote section", "OneNote sections"),
        ("image/heif", "HEIC picture", "HEIC pictures"),
    ] {
        let called = Called::of(media_type).map(|it| (it.one, it.many));
        assert_eq!(called, Some((one, many)), "{media_type:?}");
    }
    let endings = "txt md csv html json xml yaml pdf rtf doc docx xls xlsx ppt pptx odt epub zip eml png jpg gif webp tiff \
                   bmp heic svg mp3 wav flac ogg m4a aac mp4 mov mkv webm avi";
    for ending in endings.split_whitespace() {
        let media_type = media_type_of(&format!("a.{ending}"));
        assert!(Called::of(media_type).is_some(), "{ending}: {media_type}");
    }
    for media_type in [
        "application/octet-stream",
        "application/x-odd",
        "video/x-odd",
        "",
    ] {
        assert_eq!(Called::of(media_type), None, "{media_type:?}");
    }
}

/// A media type comes from outside: what hides in one shows, and it is cut where it is longer than a line.
#[test]
fn a_kind_without_words_shows_its_media_type_and_no_more_than_a_line_of_it() {
    let long = "x".repeat(500);
    let cut = format!("{}\u{2026}", "x".repeat(80));
    for (media_type, shown) in [
        ("application/pdf", "PDF document"),
        ("application/x-odd", "application/x-odd"),
        ("a/b\u{202e}c\nd", "a/b\u{fffd}c\u{fffd}d"),
        (&long, &cut),
        (&long[..80], &long[..80]),
        ("", ""),
    ] {
        assert_eq!(name_of(media_type), shown);
    }
}

/// Every cut of a text with characters of each length shows the characters that are whole.
#[test]
fn a_character_cut_at_the_end_is_left_out() {
    let text = "aé神😀\tz";
    for cut in 0..=text.len() {
        let whole = (0..=cut).rev().find(|&at| text.is_char_boundary(at));
        let expected = &text[..whole.unwrap_or(0)];
        let bytes = &text.as_bytes()[..cut];
        assert_eq!(decode(bytes, false), expected, "{cut}");
        assert_eq!(sniff(bytes, false).as_deref(), Some(expected), "{cut}");
        let is_cut = expected.len() < cut;
        assert_eq!(sniff(bytes, true).is_none(), is_cut, "{cut}");
        assert_eq!(decode(bytes, true).contains('\u{FFFD}'), is_cut, "{cut}");
        let spoiled = [b"\xFF", bytes].concat();
        assert_eq!(
            decode(&spoiled, false),
            format!("\u{FFFD}{expected}"),
            "{cut}"
        );
    }
    assert_eq!(decode(b"\xEF\xBB\xBFa", true), "a");
}

#[test]
fn what_holds_control_characters_is_not_text() {
    assert_eq!(
        sniff(b"a\tb\r\n\x0c", true).as_deref(),
        Some("a\tb\r\n\x0c")
    );
    for bytes in [&b"a\0b"[..], b"\x1b[31m", b"\x89PNG\r\n\x1a\n", b"\xFF\xFE"] {
        assert_eq!(sniff(bytes, true), None, "{bytes:?}");
        assert_eq!(sniff(bytes, false), None, "{bytes:?}");
    }
}
