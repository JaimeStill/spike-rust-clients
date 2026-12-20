//! Search: what it sends, what it makes of the answer, and which conditions a refusal names.

#[cfg(test)]
mod support;

use std::num::NonZeroU16;

use mikoshi_domain::error::Error;
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_domain::search::{Conditions, Query, Reason, Search, Searches, Semantic};
use native_sdk::error::Error as ServiceError;
use support::{
    PDF, ROOT, SHARE, Service, answer, conditions, hit, occurrence, problem, search, snippet,
};

const OTHER: &str = "01a28f0b-4c9b-7a07-a0f3-a64b98984d88";

#[test]
fn a_search_is_sent_with_its_conditions_and_size() {
    let service = Service::new([(200, answer(&[], r#"{"ran":true}"#))]);
    let params = [
        ("created_at[ge]", "2026-01-01T00:00:00Z"),
        ("route[in]", "audio,video"),
        ("route[in]", "text"),
        ("kind[notnull]", ""),
    ];
    let mut search = search("a & b", &params);
    search.size = NonZeroU16::new(5);
    let answer = service
        .wait(Searches::new(service.client()).run(&search))
        .unwrap();
    assert!(answer.hits.is_empty() && answer.items().is_empty());
    assert_eq!(
        service.line(),
        format!(
            "get /api/contexts/{ROOT}/search?q=a%20%26%20b&size=5&created_at%5bge%5d=2026-01-01t00%3a00%3a00z&route%5bin%5d=audio%2cvideo&route%5bin%5d=text&kind%5bnotnull%5d="
        )
    );
}

#[test]
fn a_hit_is_one_match_for_each_item_it_occurs_in() {
    let hits = [
        hit(
            "first  text",
            &[
                occurrence(PDF, "output"),
                occurrence(OTHER, "hologram"),
                occurrence(PDF, "vision"),
            ],
        ),
        hit("second", &[occurrence(OTHER, "output")]),
    ];
    let service = Service::new([(200, answer(&hits, r#"{"ran":true}"#))]);
    let search = search("text", &[]);
    let answer = service
        .wait(Searches::new(service.client()).run(&search))
        .unwrap();
    let (pdf, other) = (PDF.parse().unwrap(), OTHER.parse().unwrap());
    assert_eq!(answer.semantic, Semantic::Ran);
    assert_eq!(
        (answer.hits[0].ranks.lexical, answer.hits[0].ranks.semantic),
        (None, Some(1))
    );
    let source = &answer.hits[0].occurrences[1].source;
    assert_eq!(source, &SourceKind::Unknown("hologram".into()));
    assert_eq!(answer.items(), [pdf, other]);
    let matches: Vec<_> = answer
        .matches(&search.query)
        .into_iter()
        .map(|found| (found.item, found.snippet))
        .collect();
    assert_eq!(
        matches,
        [
            (pdf, "first text".into()),
            (other, "first text".into()),
            (other, "second".into())
        ]
    );
}

#[test]
fn a_search_by_words_alone_says_why() {
    for (sent, reason, phrase) in [
        (
            r#"{"ran":false,"reason":"no_endpoint"}"#,
            Reason::NoEndpoint,
            "no embedding endpoint",
        ),
        (
            r#"{"ran":false,"reason":"tired"}"#,
            Reason::Unknown("tired".into()),
            "doesn't know",
        ),
        (
            r#"{"ran":false}"#,
            Reason::Unknown(String::new()),
            "doesn't know",
        ),
    ] {
        let service = Service::new([(200, answer(&[], sent))]);
        let answer = service.wait(Searches::new(service.client()).run(&search("a", &[])));
        assert!(reason.to_string().contains(phrase), "{reason}");
        assert_eq!(answer.unwrap().semantic, Semantic::LexicalOnly(reason));
    }
}

#[test]
fn a_refusal_names_conditions_in_the_order_they_were_given() {
    let params = [
        ("type[eq]", "file"),
        ("route[in]", "a"),
        ("source[eq]", "output"),
        ("route[in]", "b"),
        ("duration[gt]", "1"),
        ("duration[eq]", "1"),
    ];
    for (named, expected) in [
        (0, vec![5]),
        (1, vec![4]),
        (2, vec![1, 3]),
        (3, vec![2]),
        (4, vec![0]),
    ] {
        let detail = format!("invalid search request: filter[{named}]: no");
        let service = Service::new([problem(400, &detail, "")]);
        let refused = service.wait(Searches::new(service.client()).run(&search("a", &params)));
        assert_eq!(
            refused,
            Err(Error::Conditions {
                refused: expected,
                detail
            })
        );
    }
    for (status, detail) in [
        (400, "filter[5]: none such"),
        (400, "bad size"),
        (404, "filter[0]"),
    ] {
        let service = Service::new([problem(status, detail, "")]);
        let refused = service.wait(Searches::new(service.client()).run(&search("a", &params)));
        assert!(
            matches!(refused, Err(Error::Service(ServiceError::Refused(_)))),
            "{refused:?}"
        );
    }
}

#[test]
fn what_the_service_would_refuse_is_not_made() {
    assert!(matches!(Query::new(" \n"), Err(Error::Invalid(_))));
    let repeated = conditions(&[("route[eq]", "a"), ("route[ne]", "b"), ("route[eq]", "c")]);
    match Conditions::new(repeated) {
        Err(Error::Conditions { refused, .. }) => assert_eq!(refused, [2]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_snippet_shows_the_query_and_cuts_between_words() {
    let filler = "lorem ipsum ".repeat(50);
    let text = format!("{filler}the Quiet\n Harbor plan {filler}");
    let shown = snippet(&text, "quiet harbor");
    assert!(shown.contains("the Quiet Harbor plan"), "{shown}");
    let inner = shown
        .strip_prefix('…')
        .and_then(|s| s.strip_suffix('…'))
        .unwrap();
    for word in inner.split(' ') {
        assert!(
            ["lorem", "ipsum", "the", "Quiet", "Harbor", "plan"].contains(&word),
            "{shown}"
        );
    }
    assert!(inner.chars().count() <= 200);
}

#[test]
fn a_snippet_never_fails_whatever_the_text_and_query() {
    let long = "é".repeat(450);
    let spaced = "ab ".repeat(150);
    for text in ["", " ", "a", &long, &spaced] {
        for query in ["a", "é", "zz", &long, &spaced, "b ab"] {
            let shown = snippet(text, query);
            assert!(shown.chars().count() <= 202, "{shown}");
        }
    }
    assert_eq!(
        snippet(&long, "é").chars().filter(|&c| c == 'é').count(),
        200
    );
    assert!(snippet(&spaced, "zz").starts_with("ab"));
    assert!(snippet(&format!("{spaced}end"), "END").ends_with("end"));
}

#[test]
fn an_unknown_context_is_the_services_own_refusal() {
    let service = Service::new([problem(404, "the context does not exist", "")]);
    let mut search = search("a", &[]);
    search.context = SHARE.parse().unwrap();
    let refused = service
        .wait(Searches::new(service.client()).run(&search))
        .unwrap_err();
    assert_eq!(refused.to_string(), "the context does not exist");
}

#[allow(dead_code, reason = "it compiles only while a search can be spawned")]
fn a_search_is_send(searches: &Searches, search: &Search) {
    fn send(_: impl Send) {}
    send(searches.run(search));
}
