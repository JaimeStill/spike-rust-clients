//! What a selection copies, and what becomes of it as messages grow.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_markdown::{At, Conversation, Grain, Selection, Speaker};

const ANSWER: &str = include_str!("../../../../bakeoff/fixture/answer.md");

fn conversation(answers: &[&str]) -> Conversation {
    let mut conversation = Conversation::default();
    for answer in answers {
        let message = conversation.add(Speaker::Answer);
        conversation.push(message, answer);
    }
    conversation
}

fn copied(conversation: &Conversation, selection: &Selection) -> String {
    let range = selection.range(conversation);
    range.map_or_else(String::new, |range| conversation.copy(range))
}

/// The place before the bar in some words, which stand in one text.
fn at(conversation: &Conversation, words: &str) -> At {
    let bar = words.find('|').unwrap();
    let words = words.replace('|', "");
    for (message, said) in conversation.messages().iter().enumerate() {
        for (block, content) in said.blocks().iter().enumerate() {
            for (text, letters) in content.texts().enumerate() {
                if let Some(start) = letters.as_str().find(&words) {
                    return At {
                        message,
                        block,
                        text,
                        offset: start + bar,
                    };
                }
            }
        }
    }
    panic!("no '{words}'")
}

fn between(conversation: &Conversation, from: &str, to: &str) -> String {
    let (from, to) = (at(conversation, from), at(conversation, to));
    let mut selection = Selection::new(conversation, from, from, Grain::Letter).unwrap();
    selection.extend(conversation, to, to);
    copied(conversation, &selection)
}

#[test]
fn parts_stay_apart_and_an_end_without_letters_adds_nothing() {
    let conversation = conversation(&[ANSWER, ANSWER]);
    let cases = [
        (
            "Ware|house",
            "Not sta|ted",
            "house\t7 years\tInvoice\nCustoms\t5 years\tNot sta",
        ),
        ("of deli|very.", "|What each", "very."),
        ("|What each", "of deli|very.", "very."),
        ("of delivery.|", "|What each", ""),
        ("damaged go|ods", "It inc|ludes", "ods.\n  • It inc"),
        ("FROM ship|ments", "WHERE| del", "ments\nWHERE"),
        (
            "carr|ier agreement counts",
            "The wa|rehouse",
            "ier agreement counts from the date of delivery.\n2. The wa",
        ),
    ];
    for (from, to, expected) in cases {
        assert_eq!(between(&conversation, from, to), expected, "{from} to {to}");
    }
}

#[test]
fn everything_spans_messages() {
    let conversation = conversation(&["a\n\n***", "", "***\n\nb"]);
    let all = Selection::all(&conversation).unwrap();
    assert_eq!(copied(&conversation, &all), "a\n\nb");
    let nothing = Conversation::default();
    assert_eq!(Selection::all(&nothing), None);
}

#[test]
fn an_empty_cell_keeps_its_column() {
    let conversation = conversation(&["| a | b | c |\n|---|---|---|\n| x | | z |"]);
    assert_eq!(between(&conversation, "|a", "z|"), "a\tb\tc\nx\t\tz");
}

#[test]
fn a_second_and_a_third_press_take_a_word_and_a_passage() {
    let conversation = conversation(&[ANSWER]);
    let take = |words: &str, grain| {
        let at = at(&conversation, words);
        let selection = Selection::new(&conversation, at, at, grain).unwrap();
        copied(&conversation, &selection)
    };
    assert_eq!(take("mini|mum", Grain::Word), "minimum");
    assert_eq!(take("|minimum", Grain::Word), "minimum");
    assert_eq!(take("7 y|ears", Grain::Passage), "7 years");
    let code = take("FROM sh|ip", Grain::Passage);
    assert!(code.starts_with("SELECT id") && code.ends_with("or scroll"));
}

#[test]
fn only_a_plain_click_offers_its_passage() {
    let conversation = conversation(&[ANSWER]);
    let (here, there) = (
        at(&conversation, "It ex|cludes"),
        at(&conversation, "carr|ier"),
    );
    let mut selection = Selection::new(&conversation, here, here, Grain::Letter).unwrap();
    assert_eq!(selection.range(&conversation), None);
    let clicked = selection.clicked(&conversation).unwrap();
    assert_eq!(
        copied(&conversation, &clicked),
        "It excludes damaged goods."
    );
    selection.extend(&conversation, there, there);
    selection.extend(&conversation, here, here);
    assert_eq!(selection.range(&conversation), None);
    assert_eq!(selection.clicked(&conversation), None, "it was dragged");
}

#[test]
fn a_selection_stays_on_its_letters_as_the_answer_grows() {
    let mut conversation = Conversation::default();
    let message = conversation.add(Speaker::Answer);
    let (first, rest) = ANSWER.split_at(ANSWER.find("starts*").unwrap());
    conversation.push(message, first);
    let (from, to) = (at(&conversation, "mini|mum"), at(&conversation, "when| it"));
    let mut selection = Selection::new(&conversation, from, from, Grain::Letter).unwrap();
    selection.extend(&conversation, to, to);
    assert_eq!(
        copied(&conversation, &selection),
        "mum period but differ on *when"
    );
    conversation.push(message, rest);
    assert_eq!(
        copied(&conversation, &selection),
        "mum period but differ on when"
    );
}

/// What is asked of a text is asked by its number, for each text that is copied: an answer that looked at each text
/// before it took 16 seconds to copy a table of 232,000 cells.
#[test]
fn each_text_of_a_block_is_found_by_its_number() {
    let table = "- | a | b |\n  |---|---|\n  | c | |\n  | | d |\n\n```\none\n\nthree\n```\n\n# Head\n\n***\n\n![i](j)";
    let conversation = conversation(&[ANSWER, table]);
    for said in conversation.messages() {
        for block in said.blocks() {
            let all: Vec<_> = block.texts().collect();
            let found: Vec<_> = (0..all.len()).filter_map(|at| block.text(at)).collect();
            assert_eq!(found, all);
            assert_eq!(block.count(), all.len());
            assert_eq!(block.text(all.len()), None);
        }
    }
}
