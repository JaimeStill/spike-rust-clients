//! What a person is told of an error, and what is kept for who looks closer.

use mikoshi_domain::error::{Error, Lack, sentence};
use mikoshi_domain::items::IngestState;
use native_core::error::{Distrust, Error as ServiceError, Unlogged};
use native_core::problem::Problem;

fn problem(json: &str) -> Problem {
    Problem::from_answer(409, "Conflict", "application/problem+json", json.as_bytes())
}

/// Each with raw words that a person isn't to meet, and whether they are kept.
fn everything() -> Vec<(ServiceError, bool)> {
    let raw = || "tcp connect: os error 111 (0x6f)".to_owned();
    let page = Problem::from_answer(
        504,
        "Gateway Timeout",
        "text/html",
        b"<html>os error</html>",
    );
    let decode = ServiceError::Decode {
        status: 200,
        detail: raw(),
    };
    vec![
        (ServiceError::Network(raw()), true),
        (
            ServiceError::Untrusted {
                why: Distrust::UnknownAuthority,
                detail: Unlogged(raw()),
            },
            true,
        ),
        (ServiceError::Setup(raw()), true),
        (ServiceError::Request(raw()), true),
        (ServiceError::Corrupt(raw()), true),
        (ServiceError::TooLarge { limit: 7 }, true),
        (decode, true),
        (ServiceError::ReadOnly, false),
        (ServiceError::Refused(page), false),
        (ServiceError::UnknownCursor(raw()), false),
        (ServiceError::UnknownUpload, false),
        (
            ServiceError::File("the file can't be read".to_owned()),
            false,
        ),
        (ServiceError::FileChanged, false),
        (ServiceError::Timeout, false),
        (ServiceError::Ended, false),
    ]
}

fn is_sentence(text: &str) -> bool {
    text.starts_with(char::is_uppercase) && text.ends_with('.') && !text.contains("..")
}

#[test]
fn every_error_of_the_service_is_a_sentence_without_the_librarys_words() {
    for (error, is_kept) in everything() {
        let error = Error::Service(error);
        let told = error.to_string();
        assert!(is_sentence(&told), "{told}");
        assert!(!told.contains("os error"), "{told}");
        let technical = error.technical();
        assert_eq!(technical.is_some(), is_kept, "{error:?}");
        assert_ne!(technical, Some(told));
    }
    let lost = Error::Service(ServiceError::Network("os error 111".to_owned()));
    assert!(lost.technical().unwrap().contains("os error 111"));
}

#[test]
fn every_error_of_our_own_is_a_sentence() {
    for (error, told) in [
        (
            Error::Invalid("a name can't be empty".to_owned()),
            "A name can't be empty.",
        ),
        (
            Error::Unconfirmed { descendants: 1 },
            "The context has 1 descendant.",
        ),
        (
            Error::Unconfirmed { descendants: 3 },
            "The context has 3 descendants.",
        ),
        (
            Error::NotRetryable {
                state: IngestState::Completed,
            },
            "An ingest that is completed can't be retried.",
        ),
        (
            Error::Conditions {
                refused: vec![0],
                detail: "filter[0]: no such kind".to_owned(),
            },
            "Filter[0]: no such kind.",
        ),
        (
            Error::Lacks(Lack::Conversations),
            "This server can't list the chats of all contexts. It is older than this client.",
        ),
        (
            Error::Lacks(Lack::FindSaid),
            "This server can't find a chat by what was said in it. It is older than this client.",
        ),
        (
            Error::Lacks(Lack::RenameSession),
            "This server can't rename a chat. It is older than this client.",
        ),
        (
            Error::Lacks(Lack::DeleteSession),
            "This server can't delete a chat. It is older than this client.",
        ),
        (
            Error::Lacks(Lack::Story),
            "This server can't tell what happened to an item. It is older than this client.",
        ),
    ] {
        assert_eq!(error.to_string(), told);
        assert_eq!(error.technical(), None);
    }
}

/// As the web client shows it: the title, and after it the detail.
#[test]
fn the_services_own_words_are_shown_as_it_says_them() {
    for (json, told) in [
        (
            r#"{"title":"Conflict","detail":"a is taken"}"#,
            "Conflict: a is taken.",
        ),
        (
            r#"{"title":"Conflict","detail":"Is it there?"}"#,
            "Conflict: Is it there?",
        ),
        (r#"{"title":"Conflict","instance":"/api"}"#, "Conflict."),
    ] {
        let error = Error::Service(ServiceError::Refused(problem(json)));
        assert_eq!(error.to_string(), told);
    }
    let bare = Problem::from_answer(502, "Bad Gateway", "text/html", b"");
    let bare = Error::Service(ServiceError::Refused(bare));
    let told = "The service answered with an error: HTTP 502, Bad Gateway.";
    assert_eq!(bare.to_string(), told);
}

#[test]
fn a_sentence_gets_a_capital_and_a_stop_and_stays_as_it_is_with_them() {
    for (text, told) in [
        ("", ""),
        (" the file is gone ", "The file is gone."),
        ("The file is gone.", "The file is gone."),
        ("is it?", "Is it?"),
        ("wait\u{2026}", "Wait\u{2026}"),
        ("mcp_server is off", "mcp_server is off."),
        ("he said \"no.\"", "He said \"no.\""),
        ("élan is out", "Élan is out."),
    ] {
        assert_eq!(sentence(text), told);
        assert_eq!(sentence(told), told);
    }
}
