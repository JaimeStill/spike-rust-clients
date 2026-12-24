//! What an agent wrote for a tool, set out for a person to read, with what hides or turns letters made to show.

use mikoshi_domain::hidden::{is_hidden, marked};
use mikoshi_domain::legible::{json, plain};

#[test]
fn json_is_set_out_with_everything_that_was_written() {
    for (written, shown) in [
        ("{}", "{}"),
        (" [ ] ", "[]"),
        (
            r#"{"b":1.0,"a":[1e9,{"c":null}],"b":"twice"}"#,
            "{\n  \"b\": 1.0,\n  \"a\": [\n    1e9,\n    {\n      \"c\": null\n    }\n  ],\n  \"b\": \"twice\"\n}",
        ),
        (r#"{"a:b":"{,}\"[\\"}"#, "{\n  \"a:b\": \"{,}\\\"[\\\\\"\n}"),
        // A letter by its number shows as itself, and a line that ends within a word doesn't end the line.
        (r#""\u0064elete\n\tall""#, "\"delete\\n\\tall\""),
        (r#""caf\u00e9 \ud83d\udc7b""#, "\"caf\u{e9} \u{1F47B}\""),
        // Half of a pair is no letter.
        (r#"["\ud800x"]"#, "[\n  \"\\ud800x\"\n]"),
    ] {
        assert_eq!(json(written).as_deref(), Some(shown), "{written}");
    }
    let deep = "[".repeat(2000) + &"]".repeat(2000);
    let deep = json(&deep[1950..2050]).unwrap();
    assert!(deep.len() < 100 * 80, "{}", deep.len());
    for other in ["", "{", "delete it", "{} {}"] {
        assert_eq!(json(other), None, "{other}");
    }
}

#[test]
fn what_hides_or_turns_letters_shows_by_its_number() {
    let tag = '\u{E0061}';
    for hidden in [
        '\u{202E}', '\u{200B}', '\u{200D}', '\u{FE0F}', '\u{AD}', '\u{0}', tag,
    ] {
        assert!(is_hidden(hidden));
        let written = format!("{{\"cod{hidden}\":\"a{hidden}b\"}}");
        // JSON itself takes no control character as it is.
        let written = written.replace('\0', "\\u0000");
        let shown = json(&written).unwrap();
        assert!(!shown.contains(hidden), "{shown:?}");
        let mut units = [0; 2];
        let number = |unit: &mut u16| format!("\\u{unit:04x}");
        let number: String = hidden
            .encode_utf16(&mut units)
            .iter_mut()
            .map(number)
            .collect();
        assert_eq!(shown, format!("{{\n  \"cod{number}\": \"a{number}b\"\n}}"));
        let raw = format!("a{hidden}\nb");
        assert_eq!(plain(&raw), format!("a{number}\nb"));
    }
    assert_eq!(plain("two\nlines\tand \u{e9}"), "two\nlines\tand \u{e9}");
}

#[test]
fn a_name_keeps_what_joins_its_letters_and_marks_the_rest() {
    let joined = "\u{1F469}\u{200D}\u{1F4BB}\u{FE0F}";
    assert_eq!(marked(joined), joined);
    let turned = "cod\u{202E}exe\u{200B}\n\u{E0061}";
    assert_eq!(marked(turned), "cod\u{FFFD}exe\u{FFFD}\u{FFFD}\u{FFFD}");
}
