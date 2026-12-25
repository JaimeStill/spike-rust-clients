//! What an answer was saved as, found by its text and its turn.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::chat::{id, share};
use crate::support::{DIGEST, SHARE, Service, page, problem};
use mikoshi_domain::chat::Sessions;
use mikoshi_domain::chat::turn::{Part, Turn};
use mikoshi_domain::error::Error;
use mikoshi_domain::items::Item;
use mikoshi_fixture::answers::item;
use mikoshi_fixture::chat::{
    Held, OTHER, SESSION, answered, asked, called, numbered, returned, transcript, turn,
};

/// The digest of `a ghost, twice`, by `sha256sum`.
const GHOST: &str = "2674b7c7a0adcdec9c7e5914139d765c6b7f824bcd05d0780b38605f109a2157";

/// An analysis of that text, made at this second.
fn analysis(number: u32, second: u32, origin: &str) -> String {
    let made = item(&numbered(number), &format!("a{number}"));
    let made = made
        .replace(DIGEST, GHOST)
        .replace("28.618877Z", &format!("{second}Z"));
    let made = made.replace(r#""type":"file""#, r#""type":"analysis""#);
    made.replacen('{', &format!(r#"{{"origin":{origin},"#), 1)
}

fn of_turn(session: &str, seq: u32) -> String {
    format!(
        r#"{{"context_id":"{SHARE}","session_id":"{session}","model":"m","citations":[],"turn_seq":{seq},"system_prompt":"s","messages":["why?"]}}"#
    )
}

/// What of turn 2 is found among `held`, whose items the service lists `size` to a page, and the lines it was asked by.
fn found(held: Vec<(u32, String)>, size: usize) -> (Result<Vec<Item>, Error>, Vec<String>) {
    let said = Held {
        turns: vec![
            turn(1, &[asked("a"), answered("a ghost")]),
            turn(
                2,
                &[
                    asked("where?"),
                    answered("a ghost"),
                    called("c", "search", "{}"),
                    returned("c", "{}"),
                    // Two pieces, and a refusal that isn't part of what is saved.
                    r#"{"type":"message","role":"assistant","content":[{"type":"output_text","text":", "},{"type":"refusal","refusal":"no"},{"type":"output_text","text":"twice"}]}"#.to_owned(),
                ],
            ),
        ],
        ..Held::default()
    };
    let service = Service::routed(move |request| {
        let path = request.line.split_once("/api/").unwrap().1;
        if path.starts_with("contexts/") {
            return (200, transcript(SESSION, &said));
        }
        if let Some(query) = path.strip_prefix("items?") {
            let start = query.split('&').find_map(|it| it.strip_prefix("cursor="));
            let start: usize = start.map_or(0, |it| it.parse().unwrap());
            let rows: Vec<String> = held.iter().skip(start).map(|it| it.1.clone()).collect();
            let next = start + size;
            if rows.len() <= size {
                return (200, page(&rows));
            }
            let more = format!(r#""more":true,"next":"{next}""#);
            return (200, page(&rows[..size]).replace(r#""more":false"#, &more));
        }
        let id = path.strip_prefix("items/").unwrap();
        let own = held.iter().find(|(number, _)| numbered(*number) == id);
        own.map_or_else(|| problem(404, "gone", ""), |(_, json)| (200, json.clone()))
    });
    let sessions = Sessions::new(service.client());
    let saved = service.wait(sessions.saved_as(share(), id(), 2));
    (
        saved,
        service.arrived().into_iter().map(|it| it.line).collect(),
    )
}

#[test]
fn an_answer_that_was_saved_is_found_by_its_text_and_its_turn() {
    let held = vec![
        (1, analysis(1, 30, &of_turn(SESSION, 2))),
        (2, analysis(2, 40, &of_turn(SESSION, 1))),
        (3, analysis(3, 50, &of_turn(OTHER, 2))),
        // A file of the same text, which has no origin to read.
        (4, item(&numbered(4), "copy").replace(DIGEST, GHOST)),
        (5, analysis(5, 45, &of_turn(SESSION, 2))),
        (6, analysis(6, 55, &of_turn(SESSION, 3))),
    ];
    let (saved, lines) = found(held, 2);
    let names: Vec<String> = saved.unwrap().into_iter().map(|it| it.name).collect();
    assert_eq!(names, ["a5", "a1"], "the newest first");
    assert_eq!(lines[1], format!("GET /api/items?sha256={GHOST}"));
    assert_eq!(lines.len(), 1 + 3 + 5, "the file isn't read: {lines:?}");
    assert_eq!(found(Vec::new(), 2).0.unwrap(), []);
}

#[test]
fn what_cannot_be_told_is_no_answer() {
    let failed = |held, size| found(held, size).0.unwrap_err().to_string();
    let unreadable = "An analysis of the same text can't be read.";
    assert_eq!(failed(vec![(1, analysis(1, 30, "7"))], 2), unreadable);
    let odd = of_turn(SESSION, 2).replace(r#""system_prompt":"s","#, "");
    assert_eq!(failed(vec![(1, analysis(1, 30, &odd))], 2), unreadable);
    let broken = analysis(1, 30, &of_turn(SESSION, 2)).replace(r#""size":745752,"#, "");
    assert!(failed(vec![(1, broken)], 2).starts_with("Can't read "));
    let many = |count| {
        (1..=count)
            .map(|it| (it, analysis(it, 30, &of_turn(OTHER, 1))))
            .collect()
    };
    let too_many = "Too many items hold the same text to look through.";
    assert_eq!(failed(many(11), 1), too_many, "more pages than are read");
    assert_eq!(failed(many(51), 60), too_many, "more than are read");
    assert_eq!(found(many(50), 60).0.unwrap(), []);
}

#[test]
fn a_turn_that_is_not_there_is_no_answer() {
    let held = Held {
        turns: vec![turn(1, &[asked("a"), answered("b")])],
        ..Held::default()
    };
    let service = Service::answering([(200, transcript(SESSION, &held))]);
    let sessions = Sessions::new(service.client());
    let missing = service
        .wait(sessions.saved_as(share(), id(), 2))
        .unwrap_err();
    assert_eq!(missing.to_string(), "The session has no turn 2.");
}

/// What the client can't read may be a part of what was saved, so the digest of the rest would say that nothing was.
#[test]
fn a_turn_that_cannot_be_read_whole_is_no_answer() {
    let odd = r#"{"type":"message","role":"assistant"}"#.to_owned();
    for own in [turn(2, &[answered("b"), odd]), r#"{"seq":2}"#.to_owned()] {
        let held = Held {
            turns: vec![own],
            ..Held::default()
        };
        let service = Service::answering([(200, transcript(SESSION, &held))]);
        let sessions = Sessions::new(service.client());
        let read = service.wait(sessions.saved_as(share(), id(), 2));
        let said = read.unwrap_err().to_string();
        assert_eq!(said, "This client can't read turn 2.");
    }
}

/// The service saves no refusal, so it is held apart from what is said.
#[test]
fn a_refusal_is_no_answer() {
    let read = |pieces: &str| -> Turn {
        let said = format!(r#"{{"type":"message","role":"assistant","content":[{pieces}]}}"#);
        serde_json::from_str(&turn(1, &[said])).unwrap()
    };
    let refused = r#"{"type":"refusal","refusal":"no"}"#;
    let said = r#"{"type":"output_text","text":"one "}"#;
    assert!(!read(refused).has_answer());
    let both = read(&format!("{said},{refused},{said}"));
    assert!(both.has_answer());
    assert_eq!(both.answer().collect::<String>(), "one one ");
    let part = both.parts[0].as_ref().unwrap();
    assert!(matches!(part, Part::Said { refusal: Some(refusal), .. } if refusal == "no"));
}

/// A turn is told from the others by how its answer begins, in plain words on one line, however it is marked up.
#[test]
fn an_answer_begins_in_plain_words_and_says_where_it_is_cut() {
    let begins = |said: &str, most| {
        let items = [asked("What?"), answered(said)];
        let turn: Turn = serde_json::from_str(&turn(1, &items)).unwrap();
        turn.beginning(most)
    };
    let said = "# Kept\n\nFor **seven** [years](https://example.com).\n\n- No more";
    assert_eq!(begins(said, 80), "Kept For seven years. \u{2022} No more");
    assert_eq!(begins(said, 8), "Kept For\u{2026}");
    assert_eq!(begins("\u{e9}\u{e9}\u{e9}", 3), "\u{e9}\u{e9}\u{e9}");
}
