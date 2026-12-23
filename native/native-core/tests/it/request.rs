//! A request as data: what each one says, what a write carries so that sending it again is safe, and who may send what.

use native_core::error::Error;
use native_core::problem::Problem;
use native_core::request::{
    Access, Base, EntityTag, IDEMPOTENCY_KEY, IF_MATCH, IdempotencyKey, Piece, Request, Uploaded,
    Verb, Write,
};

const JSON: (&str, &str) = ("accept", "application/json, application/problem+json");

/// Holds that `request` is this and nothing more: its headers are all it has, in the order they are sent.
#[track_caller]
fn is(request: Request, verb: Verb, headers: &[(&str, &str)], body: &[u8]) {
    assert_eq!(request.verb(), verb);
    assert_eq!(request.target(), "/there");
    assert_eq!(request.headers().collect::<Vec<_>>(), headers);
    assert_eq!(request.into_body(), body);
}

fn there() -> String {
    "/there".to_owned()
}

#[test]
fn a_request_that_reads_says_what_it_takes_for_an_answer() {
    is(Request::get(there()), Verb::Get, &[JSON], b"");
    let any = ("accept", "*/*");
    is(Request::download(there()), Verb::Get, &[any], b"");
    let events = ("accept", "text/event-stream");
    is(Request::events(there(), None), Verb::Get, &[events], b"");
    is(
        Request::events(there(), Some("12")),
        Verb::Get,
        &[events, ("last-event-id", "12")],
        b"",
    );
}

#[test]
fn a_request_that_writes_carries_its_write_and_says_what_its_body_is() {
    let tag = EntityTag::parse("\"v3\"");
    let write = &Write::new(IdempotencyKey::new(0, 1)).expecting(tag);
    let key = (IDEMPOTENCY_KEY, "\"00000000000000000000000000000000-1\"");
    let version = (IF_MATCH, "\"v3\"");
    let typed = ("content-type", "application/json");
    let or_events = (
        "accept",
        "text/event-stream, application/json, application/problem+json",
    );
    let post = |body: Option<&str>| Request::post(there(), &body, write).unwrap();
    let put = |body: Option<&str>| Request::put(there(), &body, write).unwrap();
    let ask = |body: Option<&str>| Request::post_for_events(there(), &body, write).unwrap();
    for (request, verb, accept) in [
        (&post as &dyn Fn(_) -> _, Verb::Post, JSON),
        (&put, Verb::Put, JSON),
        (&ask, Verb::Post, or_events),
    ] {
        let whole = [accept, typed, key, version];
        is(request(Some("a")), verb, &whole, b"\"a\"");
        is(request(None), verb, &[accept, key, version], b"");
    }
    let whole = [JSON, key, version];
    is(Request::delete(there(), write), Verb::Delete, &whole, b"");
}

#[test]
fn a_body_that_is_no_json_makes_no_request() {
    let body = std::collections::HashMap::from([((1, 2), 3)]);
    let write = Write::new(IdempotencyKey::new(0, 1));
    let made = Request::post(there(), &body, &write);
    assert!(matches!(made, Err(Error::Request(_))), "{made:?}");
}

#[test]
fn an_upload_says_what_the_file_is_and_where_each_piece_goes() {
    let file = Uploaded {
        name: "tape é.bin",
        media_type: "audio/flac",
        length: 9,
        digest: "sha-256=:whole:",
    };
    is(
        Request::create_upload(there(), &file),
        Verb::Post,
        &[
            JSON,
            ("upload-complete", "?0"),
            ("upload-length", "9"),
            ("repr-digest", "sha-256=:whole:"),
            ("content-type", "audio/flac"),
            (
                "content-disposition",
                "attachment; filename*=UTF-8''tape%20%C3%A9.bin",
            ),
        ],
        b"",
    );
    for (is_last, complete) in [(false, "?0"), (true, "?1")] {
        let piece = Piece {
            offset: 4,
            is_last,
            digest: "sha-256=:piece:",
            bytes: b"piece".to_vec(),
        };
        is(
            Request::append_upload(there(), piece),
            Verb::Patch,
            &[
                JSON,
                ("content-type", "application/partial-upload"),
                ("upload-offset", "4"),
                ("upload-complete", complete),
                ("content-digest", "sha-256=:piece:"),
            ],
            b"piece",
        );
    }
    is(Request::upload_offset(there()), Verb::Head, &[JSON], b"");
    is(Request::cancel_upload(there()), Verb::Delete, &[JSON], b"");
}

/// What is logged of a request isn't its body. Its target is shown, and a search's words may be in that.
#[test]
fn a_request_shows_how_long_its_body_is_and_not_what_is_in_it() {
    let write = Write::new(IdempotencyKey::new(0, 1));
    let request = Request::post(there(), "secret", &write).unwrap();
    let shown = format!("{request:?}");
    assert!(shown.contains("8 bytes"), "{shown}");
    assert!(!shown.contains("secret"), "{shown}");
}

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
