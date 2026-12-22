//! A request as data: what a write carries so that sending it again is safe, and who may send what.

use native_core::error::Error;
use native_core::problem::Problem;
use native_core::request::{
    Access, Base, EntityTag, IDEMPOTENCY_KEY, IF_MATCH, IdempotencyKey, Verb, Write,
};

#[test]
fn a_key_names_its_run_and_its_write_and_no_other() {
    let key = IdempotencyKey::new(0xAB, 7);
    // A Structured Field String, as the draft requires: in quotes.
    assert_eq!(key.as_str(), "\"000000000000000000000000000000ab-7\"");
    assert_eq!(key, IdempotencyKey::new(0xAB, 7));
    assert_ne!(key, IdempotencyKey::new(0xAB, 8));
    assert_ne!(key, IdempotencyKey::new(0xAC, 7));
    assert_ne!(IdempotencyKey::new(1, 23), IdempotencyKey::new(12, 3));
}

#[test]
fn a_write_carries_its_key_and_its_version_only_when_it_has_one() {
    let key = IdempotencyKey::new(1, 2);
    let write = Write::new(key.clone());
    assert_eq!(write.headers(), [(IDEMPOTENCY_KEY, key.as_str())]);
    let tag = EntityTag::parse("\"v3\"").unwrap();
    let write = write.expecting(Some(tag));
    assert_eq!(
        write.headers(),
        [(IDEMPOTENCY_KEY, key.as_str()), (IF_MATCH, "\"v3\"")]
    );
    assert_eq!(write.expecting(None).headers().len(), 1);
}

#[test]
fn only_a_strong_entity_tag_is_a_version() {
    for (value, tag) in [
        ("\"abc\"", Some("\"abc\"")),
        (" \"\" ", Some("\"\"")),
        ("\"é\"", Some("\"é\"")),
        ("W/\"abc\"", None),
        ("abc", None),
        ("\"a\"b\"", None),
        ("\"abc", None),
        ("\"a b\"", None),
        ("", None),
    ] {
        let parsed = EntityTag::parse(value);
        assert_eq!(parsed.as_ref().map(EntityTag::as_str), tag, "{value:?}");
    }
}

#[test]
fn a_refusal_for_a_changed_version_is_stale_and_no_other_is() {
    let refusal = |status| Error::Refused(Problem::from_answer(status, "", "", b""));
    assert!(refusal(412).is_stale());
    for status in [409, 400, 428, 500] {
        assert!(!refusal(status).is_stale(), "{status}");
    }
    assert!(!Error::Timeout.is_stale());
}

#[test]
fn a_read_only_access_sends_only_what_reads() {
    for verb in [Verb::Get, Verb::Head] {
        assert!(verb.is_safe());
        assert_eq!(Access::ReadOnly.allows(verb), Ok(()));
    }
    for verb in [Verb::Post, Verb::Put, Verb::Patch, Verb::Delete] {
        assert!(!verb.is_safe());
        assert_eq!(Access::ReadOnly.allows(verb), Err(Error::ReadOnly));
        assert_eq!(Access::ReadWrite.allows(verb), Ok(()));
    }
}

#[test]
fn a_target_is_built_under_its_base_with_every_part_escaped() {
    let base = Base::new("https://Example.COM:443/api/", false).unwrap();
    assert_eq!(base.address(), "https://example.com/api");
    let target = base.target(&["a b", "c/d"], &[("q", "x&y")]).unwrap();
    assert_eq!(target, "https://Example.COM:443/api/a%20b/c%2Fd?q=x%26y");
    for segment in ["", ".", ".."] {
        assert!(matches!(
            base.target(&[segment], &[]),
            Err(Error::Request(_))
        ));
    }
    assert!(Base::new("http://example.com", false).is_err());
    assert!(Base::new("http://127.0.0.1:8080", false).is_ok());
    assert!(Base::new("http://example.com", true).is_ok());
}
