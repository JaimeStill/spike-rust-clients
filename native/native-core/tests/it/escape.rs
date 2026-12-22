//! Text inside a URL, there and back.

use native_core::escape::{escape, unescape};

#[test]
fn every_character_survives_and_none_can_end_its_part_of_the_url() {
    let text: String = (0..=0x2FF)
        .filter_map(char::from_u32)
        .chain(['‰', '📡'])
        .collect();
    let escaped = escape(&text);
    let is_safe = |c: char| c.is_ascii_alphanumeric() || "-._~%".contains(c);
    assert!(escaped.chars().all(is_safe), "{escaped}");
    assert_eq!(unescape(&escaped), Some(text));
    assert_eq!(unescape("a+b é"), Some("a+b é".to_owned()));
}

#[test]
fn what_was_not_escaped_right_is_not_read() {
    for text in ["%", "%2", "a%2g", "%-1", "%+1", "%FF", "%C3"] {
        assert_eq!(unescape(text), None, "{text}");
    }
}
