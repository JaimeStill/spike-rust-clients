//! What untrusted content is shown as, and its text made ready to show.

use native_core::content::{
    Kind, Unlaid, decode, format_json, format_json_start, media_type_of, sniff,
};

const LONGEST: usize = 32 << 20;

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

#[test]
fn json_is_laid_out_with_its_order_and_its_numbers_as_they_were() {
    let json = r#" {"z":[1.50,1e400,-0],"a" : { } ,"s":"a\"}, [\\","n":[ ],"z":null}"#;
    let laid_out = r#"{
  "z": [
    1.50,
    1e400,
    -0
  ],
  "a": {},
  "s": "a\"}, [\\",
  "n": [],
  "z": null
}"#;
    assert_eq!(format_json(json, LONGEST).as_deref(), Ok(laid_out));
    assert_eq!(format_json(laid_out, LONGEST).as_deref(), Ok(laid_out));
    assert_eq!(format_json("3", LONGEST).as_deref(), Ok("3"));
    let why = format_json("{\"a\":", LONGEST).unwrap_err();
    assert!(matches!(why, Unlaid::Invalid(_)));
    assert!(why.to_string().starts_with("It isn't JSON: EOF"), "{why}");
}

/// What is nested makes laying it out cost the square of its length, so a small text could fill the memory.
#[test]
fn json_made_to_grow_is_refused() {
    let nested =
        |depth: usize, inner: &str| format!("{}{inner}{}", "[".repeat(depth), "]".repeat(depth));
    assert!(format_json(&nested(128, "1"), LONGEST).is_ok());
    assert!(format_json(&nested(129, "1"), LONGEST).unwrap_err() == Unlaid::TooDeep);
    let deepest = format_json(&nested(1_000_000, "1"), LONGEST);
    assert!(deepest.unwrap_err() == Unlaid::TooDeep);
    let wide = nested(127, &format!("{}1", "1,".repeat(200_000)));
    assert!(format_json(&wide, LONGEST).unwrap_err() == Unlaid::TooLong);
}

/// Wherever a file is cut, and however much of it shows, the beginning is what all of it starts with, so that a reader's
/// place holds. Where all of it can't be laid out, the rest follows as it was sent, and nothing is lost but white space.
#[test]
fn the_beginning_of_json_is_how_all_of_it_begins() {
    let letters = |text: &str| {
        text.chars()
            .filter(|it| !it.is_whitespace())
            .collect::<String>()
    };
    for json in [
        r#" {"z":[1.50,1e400,-0],"a" : { } ,"s":"a\"}, [\\ \u00e9 é","n":[ ],"z":null} "#,
        "[\n\t[], [ ],\r\n{ \"a\"  :  [{}]}, true ]",
        r#""one long line, with {no} [end], and \" in it""#,
        "[1,2,3]",
    ] {
        let whole = format_json(json, LONGEST).unwrap();
        for most in [1, 2, 7, 20, 33, LONGEST] {
            for cut in (0..=json.len()).filter(|cut| json.is_char_boundary(*cut)) {
                let start = format_json_start(&json[..cut], most).unwrap();
                let place = format!("{cut} of {json:?} to {most}: {start:?}");
                assert!(whole.starts_with(&start.text), "{place}");
                assert!(start.text.len() <= most.max(4), "{place}");
                let broken = format!("{json}}}");
                let mixed = start.clone().with_rest(&broken);
                assert!(mixed.starts_with(&start.text), "{place}");
                assert_eq!(letters(&mixed), letters(&broken), "{place}");
            }
        }
    }
}

/// What can't be the beginning of any JSON is told at once, so that all of it is no surprise.
#[test]
fn the_beginning_of_what_is_no_json_says_so() {
    for not in ["{\"a\":1}\n{\"b\":2}\n{\"c\"", "<a>", "[1 2", "{a"] {
        let why = format_json_start(not, LONGEST).unwrap_err();
        assert!(matches!(why, Unlaid::Invalid(_)), "{not}");
    }
    let deep = "[".repeat(200);
    assert_eq!(format_json_start(&deep, LONGEST), Err(Unlaid::TooDeep));
}
