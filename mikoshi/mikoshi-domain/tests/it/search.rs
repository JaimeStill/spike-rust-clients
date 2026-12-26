//! Search: what it sends, what it makes of the answer, and which conditions a refusal names.

use std::num::NonZeroU16;

use crate::support::{
    DIGEST, PDF, ROOT, SHARE, Service, answer, conditions, hit, occurrence, problem, search,
    snippet,
};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_domain::search::{Conditions, Query, Reason, Search, Searches, Semantic};
use native_core::error::Error as ServiceError;

const OTHER: &str = "01a28f0b-4c9b-7a07-a0f3-a64b98984d88";

#[test]
fn a_search_is_sent_with_its_conditions_and_size() {
    let service = Service::answering([(200, answer(&[], r#"{"ran":true}"#))]);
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
            "GET /api/contexts/{ROOT}/search?q=a%20%26%20b&size=5&created_at%5Bge%5D=2026-01-01T00%3A00%3A00Z&route%5Bin%5D=audio%2Cvideo&route%5Bin%5D=text&kind%5Bnotnull%5D="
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
    let service = Service::answering([(200, answer(&hits, r#"{"ran":true}"#))]);
    let search = search("text", &[]);
    let answer = service
        .wait(Searches::new(service.client()).run(&search))
        .unwrap();
    let (pdf, other) = (PDF.parse().unwrap(), OTHER.parse().unwrap());
    assert_eq!(answer.semantic, Semantic::Ran);
    let first = answer.hits[0].as_ref().unwrap();
    assert_eq!((first.ranks.lexical, first.ranks.semantic), (None, Some(1)));
    let source = &first.occurrences[1].source;
    assert!(matches!(source, SourceKind::Unknown(word) if word.as_str() == "hologram"));
    assert_eq!(answer.items(), [pdf, other]);
    let gone = Error::Invalid("gone".into());
    let names = [(other, Ok("b.pdf".to_owned())), (pdf, Err(gone))];
    let matches: Vec<_> = answer
        .matches(&search.query, &names)
        .found
        .into_iter()
        .map(|found| (found.item, found.name, found.snippet))
        .collect();
    let named = Some("b.pdf".to_owned());
    assert_eq!(
        matches,
        [
            (pdf, None, "first text".into()),
            (other, named.clone(), "first text".into()),
            (other, named, "second".into())
        ]
    );
}

/// A person is told of a match by what the file holds itself, if the text is in that too, and what isn't the file's is never
/// said to be.
#[test]
fn a_match_says_which_source_of_its_item_the_text_is_from() {
    for (sources, place, whose) in [
        (
            &["metadata", "output"][..],
            "in content",
            "As Mikoshi read it in this file.",
        ),
        (
            &["vision", "transcript"],
            "in transcript",
            "As Mikoshi heard it in this file.",
        ),
        (
            &["metadata", "vision"],
            "in description",
            "As Mikoshi describes it.",
        ),
        (
            &["hologram", "metadata"],
            "in details",
            "From what Mikoshi keeps about this file.",
        ),
        (
            &["hologram"],
            "in index",
            "From what Mikoshi has on this file.",
        ),
    ] {
        // Another item's own is no matter.
        let own = sources.iter().map(|it| occurrence(PDF, it));
        let all: Vec<_> = [occurrence(OTHER, "output")]
            .into_iter()
            .chain(own)
            .collect();
        let sent = answer(&[hit("text", &all)], r#"{"ran":true}"#);
        let service = Service::answering([(200, sent)]);
        let search = search("text", &[]);
        let answer = service.wait(Searches::new(service.client()).run(&search));
        let found = answer.unwrap().matches(&search.query, &[]).found;
        let source = &found[1].source;
        assert_eq!((source.place(), source.whose()), (place, whose));
    }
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
            "tired".to_owned().into(),
            "doesn't know",
        ),
        (r#"{"ran":false}"#, String::new().into(), "doesn't know"),
    ] {
        let service = Service::answering([(200, answer(&[], sent))]);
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
        let service = Service::answering([problem(400, &detail, "")]);
        let refused = service.wait(Searches::new(service.client()).run(&search("a", &params)));
        assert_eq!(
            refused,
            Err(Error::Conditions {
                refused: expected,
                detail: format!("T: {detail}")
            })
        );
    }
    // One that its value was no good for is named as it was sent.
    let detail = "query route[in]=\"b\": no";
    let service = Service::answering([problem(400, detail, "")]);
    let refused = service.wait(Searches::new(service.client()).run(&search("a", &params)));
    let named = Err(Error::Conditions {
        refused: vec![1, 3],
        detail: format!("T: {detail}"),
    });
    assert_eq!(refused, named);
    for (status, detail) in [
        (400, "query subroute[in]=\"b\": no"),
        (400, "query my_route[in]=\"b\": no"),
        (400, "filter[5]: none such"),
        (400, "bad size"),
        (404, "filter[0]"),
    ] {
        let service = Service::answering([problem(status, detail, "")]);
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
fn a_snippet_keeps_a_cut_where_the_only_space_ends_the_query() {
    let query = "q".repeat(160);
    let text = format!("{}{query} {}", "a".repeat(100), "b".repeat(100));
    let shown = snippet(&text, &query);
    assert!(shown.ends_with("b…"), "{shown}");
}

#[test]
fn a_search_survives_the_trip_through_its_parameters() {
    let params = [
        ("type[eq]", "file"),
        ("route[in]", "a,b"),
        ("kind[null]", ""),
    ];
    let mut first = search("a & b", &params);
    first.size = NonZeroU16::new(5);
    for search in [first, search("é", &[])] {
        let sent = search.to_params();
        let read = sent.iter().map(|(name, text)| (&**name, &**text));
        assert_eq!(Search::from_params(search.context, read), Ok(search));
    }
}

#[test]
fn parameters_that_are_no_search_are_refused() {
    for params in [
        &[][..],
        &[("q", " ")],
        &[("q", "a"), ("q", "b")],
        &[("q", "a"), ("size", "0")],
        &[("q", "a"), ("size", "5"), ("size", "5")],
        &[("q", "a"), ("colour", "red")],
        &[("q", "a"), ("type[eq]", "mail")],
    ] {
        let read = Search::from_params(ContextId::ROOT, params.iter().copied());
        assert!(
            matches!(read, Err(Error::Invalid(_))),
            "{params:?}: {read:?}"
        );
    }
    let twice = [("route[eq]", "a"), ("q", "a"), ("route[eq]", "b")];
    match Search::from_params(ContextId::ROOT, twice) {
        Err(Error::Conditions { refused, .. }) => assert_eq!(refused, [1]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_hit_that_breaks_a_promise_costs_its_own_row() {
    let whole = hit("whole", &[occurrence(PDF, "output")]);
    let broken = whole.replace(r#""score":0.0163,"#, "");
    let service = Service::answering([(200, answer(&[broken, whole], r#"{"ran":true}"#))]);
    let answer = service.wait(Searches::new(service.client()).run(&search("a", &[])));
    let answer = answer.unwrap();
    let digest = DIGEST.parse().unwrap();
    assert!(
        matches!(&answer.hits[..], [Err(broken), Ok(_)] if broken.id == Some(digest)),
        "{answer:?}"
    );
    let matches = answer.matches(&Query::new("a").unwrap(), &[]);
    assert_eq!(matches.found.len(), 1);
    assert_eq!(answer.hits[0], Err(matches.unreadable[0].clone()));
    assert_eq!(matches.unreadable.len(), 1);
}

#[test]
fn an_unknown_context_is_the_services_own_refusal() {
    let service = Service::answering([problem(404, "the context does not exist", "")]);
    let mut search = search("a", &[]);
    search.context = SHARE.parse().unwrap();
    let refused = service
        .wait(Searches::new(service.client()).run(&search))
        .unwrap_err();
    assert_eq!(refused.to_string(), "T: the context does not exist.");
}

#[allow(dead_code, reason = "it compiles only while a search can be spawned")]
fn a_search_is_send(searches: &Searches, search: &Search) {
    fn send(_: impl Send) {}
    send(searches.run(search));
}

/// The service says no limit to how many items a text is in, and each match has its item's name read.
#[test]
fn a_text_in_very_many_items_gives_the_first_matches_and_counts_them_all() {
    let ids: Vec<String> = (0..150)
        .map(|at| format!("01a28f0b-4c9b-7a07-a0f3-{at:012}"))
        .collect();
    let occurrences: Vec<String> = ids.iter().map(|id| occurrence(id, "output")).collect();
    let hits = [hit("one", &occurrences), hit("two", &occurrences)];
    let service = Service::answering([(200, answer(&hits, r#"{"ran":true}"#))]);
    let answer = service.wait(Searches::new(service.client()).run(&search("a", &[])));
    let answer = answer.unwrap();
    let matches = answer.matches(&Query::new("a").unwrap(), &[]);
    assert_eq!((matches.found.len(), matches.total), (200, 300));
    // The names read are those of the matches, each once.
    let items = answer.items();
    assert_eq!(items.len(), 150);
    assert!(matches.found.iter().all(|it| items.contains(&it.item)));
}
