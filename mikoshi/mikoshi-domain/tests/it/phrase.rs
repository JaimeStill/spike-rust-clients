//! Where a query's words stand in a text.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use mikoshi_domain::phrase::Phrase;
use mikoshi_domain::search::Query;

/// The text with each place in brackets.
fn marked(query: &str, text: &str) -> String {
    let mut shown = text.to_owned();
    let phrase = Phrase::new(&Query::new(query).unwrap());
    for place in phrase.places_in(text).into_iter().rev() {
        shown.insert(place.end, ']');
        shown.insert(place.start, '[');
    }
    shown
}

#[test]
fn a_phrase_is_marked_wherever_it_stands_whole_in_capitals_or_not() {
    for (query, text) in [
        ("ghost", "[Ghost]-tape, [ghost]s, and a host"),
        // Its words together, with one space between them, and not each alone.
        ("  quiet \n harbor ", "the [Quiet Harbor], quiet, harbor"),
        ("quiet harbor", "a harbor, quiet"),
        // Code, whose signs are letters as any other.
        ("fn(a, b)", "call [fn(a, b)] or fn(a,b)"),
        (".*", "a[.*]b.c*"),
        // An accent is part of its letter, and a capital has one too.
        ("café", "[CAFÉ], [café], cafe"),
        // Two small letters of one capital, and the sign for kelvins, whose small letter is a k.
        ("ΟΔΟΣ", "[οδος]"),
        ("5 k", "[5 \u{212a}]"),
        ("東京", "[東京]倉庫、[東京]"),
        ("שלום", "אבא [שלום] לך"),
        ("🙂", "a [🙂]"),
        // No place is in another.
        ("aa", "[aa][aa]a"),
        ("longer than it", "short"),
        ("a", ""),
    ] {
        let plain = text.replace(['[', ']'], "");
        assert_eq!(marked(query, &plain), text, "{query}");
    }
}
