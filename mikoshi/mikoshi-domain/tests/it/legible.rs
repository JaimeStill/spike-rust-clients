//! What an agent wrote for a tool, set out for a person to read, with what hides or turns letters made to show.

use mikoshi_domain::hidden::{is_hidden, marked, marked_strictly};
use mikoshi_domain::legible::{first, json, plain};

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
    // The end of a line and the empty pattern of Braille are no spaces to Unicode.
    let turned = "cod\u{202E}exe\u{200B}\n\u{E0061}\u{2028}\u{2800}\u{3164}";
    let shown = format!("cod\u{FFFD}exe{}", "\u{FFFD}".repeat(6));
    for marked in [marked, marked_strictly] {
        assert_eq!(marked(joined), joined);
        assert_eq!(marked(turned), shown);
    }
}

/// Every space that Unicode has. macOS itself puts a narrow one in a screenshot's name, and a tool's is no such name.
#[test]
fn a_space_of_any_width_is_a_space_in_a_name_and_marked_where_a_disguise_matters() {
    let screenshot = |space| format!("Screenshot 2026-12-24 at 3.15.02{space}PM.png");
    let wide = "\u{A0}\u{1680}\u{202F}\u{205F}\u{3000}";
    for space in wide.chars().chain('\u{2000}'..='\u{200A}') {
        let name = screenshot(space);
        assert_eq!(marked(&name), screenshot(' '), "{space:?}");
        assert_eq!(marked_strictly(&name), screenshot('\u{FFFD}'), "{space:?}");
    }
    assert_eq!(marked_strictly(&screenshot(' ')), screenshot(' '));
    // They count together in a run, whichever they are.
    let run = |count| {
        "\u{202F} \u{3000}"
            .chars()
            .cycle()
            .take(count)
            .collect::<String>()
    };
    let name = |space: &str| format!("a{space}b");
    assert_eq!(marked(&name(&run(16))), name(&" ".repeat(16)));
    assert_eq!(marked(&name(&run(17))), name("\u{FFFD}"));
}

/// Every class that Unicode has for what shows nothing, by one or two of each.
#[test]
fn what_shows_nothing_is_hidden_whatever_its_class() {
    let classes = [
        ("a control character", "\u{0}\n\u{7F}\u{85}"),
        (
            "a format character",
            "\u{AD}\u{61C}\u{70F}\u{110BD}\u{13430}\u{1D173}",
        ),
        ("the end of a line or a paragraph", "\u{2028}\u{2029}"),
        (
            "a space that isn't the common one",
            "\u{A0}\u{1680}\u{2003}\u{202F}\u{3000}",
        ),
        (
            "one to be ignored where it can't be shown",
            "\u{34F}\u{115F}\u{17B4}\u{180B}\u{2065}\u{3164}\u{FE0F}\u{FFA0}\u{FFF0}\u{E0FFF}",
        ),
        ("the empty pattern of Braille", "\u{2800}"),
    ];
    for (what, letters) in classes {
        for letter in letters.chars() {
            assert!(is_hidden(letter), "{what}: {letter:?}");
        }
    }
    for letter in " a\u{e9}\u{5d0}\u{4e00}\u{1F47B}\u{2801}\u{301}\u{FFFD}".chars() {
        assert!(!is_hidden(letter), "{letter:?}");
    }
}

/// Spaces without end put what follows them at the start of a line, where it reads as the client's own words.
#[test]
fn a_long_run_of_spaces_shows_by_how_many_they_are() {
    let few = " ".repeat(16);
    let many = " ".repeat(17);
    let counted = "\\u0020{17}";
    let word = |space: &str| format!("\"on{space}The main agent\"");
    assert_eq!(json(&word(&few)).unwrap(), word(&few));
    assert_eq!(json(&word(&many)).unwrap(), word(counted));
    let text = |space: &str| format!("on{space}The main agent{space}");
    assert_eq!(plain(&text(&few)), text(&few));
    assert_eq!(plain(&text(&many)), text(counted));
    let code = format!("if so:\n{many}then\n{many}that");
    assert_eq!(plain(&code), code, "it sets the line in");
    for marked in [marked, marked_strictly] {
        assert_eq!(marked(&text(&few)), text(&few));
        assert_eq!(marked(&text(&many)), text("\u{FFFD}"));
    }
}

/// A letter is what a person takes for one, and none is cut from its accent or its family.
#[test]
fn the_first_letters_are_whole_and_the_rest_is_counted_as_a_person_counts_it() {
    let text = "e\u{301}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{202e}ab";
    assert_eq!(first(text, 1), Some(("e\u{301}", 4)));
    let (two, left) = first(text, 2).unwrap();
    assert_eq!((two.chars().count(), left), (7, 3));
    assert_eq!(first(text, 4).unwrap().1, 1);
    assert_eq!((first(text, 5), first("", 0)), (None, None));
}
