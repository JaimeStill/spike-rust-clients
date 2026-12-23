//! What untrusted content is shown as.

use mikoshi_domain::content::kind::{Kind, decode, media_type_of, sniff};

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
        ("application/zip", Kind::Unknown),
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
