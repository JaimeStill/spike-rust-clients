//! A message that says something else: what changes of it, and what stays where it was.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_markdown::{
    At, Citations, Content, Conversation, Form, Grain, Kind, Selection, Speaker, Title, Tone,
};

fn title(words: &str, folds: bool) -> Title {
    Title {
        pieces: vec![(Tone::Name, words.to_owned())],
        folds,
    }
}

fn cited() -> Citations {
    [("h1", "/one"), ("h11", "/eleven")].into_iter().collect()
}

fn answer<'a>(text: &'a str, citations: &'a Citations) -> Content<'a> {
    Content {
        speaker: Speaker::Answer,
        title: None,
        text: (Form::Markdown, text),
        citations,
    }
}

/// The links of a message: the words of each, and where it leads.
fn links(conversation: &Conversation, message: usize) -> Vec<(String, String)> {
    let links = conversation.links(message, 0).into_iter();
    links
        .map(|link| (link.words, link.target.to_string()))
        .collect()
}

fn select(conversation: &Conversation, from: At, to: At) -> Selection {
    let mut selection = Selection::new(conversation, from, from, Grain::Letter).unwrap();
    selection.extend(conversation, to, to);
    selection
}

fn at(message: usize, block: usize, offset: usize) -> At {
    At {
        message,
        block,
        text: 0,
        offset,
    }
}

#[test]
fn a_known_handle_in_brackets_is_a_link_and_the_letters_stay() {
    let mut conversation = Conversation::default();
    conversation.add(Speaker::Answer);
    let text = "# On [h1]\n\nIt is *so [h1, h9,h11]*, not `[h1]` or [h9] or h1.\n\n| [h11] |\n|--|\n| [h1](to:here) |\n\n    [h1]";
    conversation.set(0, &answer(text, &Citations::default()));
    let before = conversation.copy(conversation.ends().unwrap());
    assert_eq!(
        links(&conversation, 0),
        [("h1".to_owned(), "to:here".to_owned())]
    );
    let change = conversation.set(0, &answer(text, &cited()));
    assert_eq!((change.from, change.kept), (0, 4));
    assert_eq!(conversation.copy(conversation.ends().unwrap()), before);
    let pair = |(words, target): (&str, &str)| (words.to_owned(), target.to_owned());
    let expected = [
        ("h1", "/one"),
        ("h1", "/one"),
        ("h11", "/eleven"),
        ("h11", "/eleven"),
        ("h1", "to:here"),
    ];
    assert_eq!(links(&conversation, 0), expected.map(pair));
    let Kind::Paragraph(second) = &conversation.messages()[0].blocks()[1].kind else {
        panic!("a paragraph")
    };
    let linked = second
        .spans()
        .iter()
        .filter(|(_, look)| look.link.is_some());
    let linked: Vec<_> = linked
        .map(|(range, look)| (&second.as_str()[range.clone()], look.emphasis))
        .collect();
    assert_eq!(linked, [("h1", true), ("h11", true)]);
}

/// A piece at a time or at once, the same blocks come out, with the citations known before, amid, or after.
#[test]
fn a_citation_that_resolves_late_reads_as_if_it_had_been_known() {
    let text = "One [h1].\n\n- two [h11, h1]\n- three\n\nFour [h1] and [five](to:here).";
    let mut whole = Conversation::default();
    whole.add(Speaker::Answer);
    whole.set(0, &answer(text, &cited()));
    assert!(links(&whole, 0).len() > 3, "its citations are links");
    for known in 0..=text.len() {
        let mut conversation = Conversation::default();
        conversation.add(Speaker::Answer);
        for end in (0..=text.len()).step_by(3).chain([text.len()]) {
            let citations = if end < known {
                Citations::default()
            } else {
                cited()
            };
            conversation.set(0, &answer(&text[..end], &citations));
        }
        conversation.set(0, &answer(text, &cited()));
        assert_eq!(
            whole.messages()[0].blocks(),
            conversation.messages()[0].blocks()
        );
    }
}

#[test]
fn a_replaced_message_says_which_blocks_changed() {
    let mut conversation = Conversation::default();
    conversation.add(Speaker::Answer);
    let none = Citations::default();
    let named = title("Assistant", false);
    // What it says, whether it has a title, the first block that changed, and how many at the end show what they did.
    let steps = [
        ("one\n\ntwo\n\nthree", false, (0, 0)),
        ("one\n\ntwo\n\nthree", false, (3, 0)),
        ("one\n\n2\n\nthree", false, (1, 1)),
        ("zero\n\none\n\n2\n\nthree", false, (0, 3)),
        ("zero\n\none\n\n2\n\nthree", true, (0, 4)),
        ("zero\n\none\n\n2\n\nthree and more", true, (4, 0)),
        ("one\n\n2\n\nthree and more", true, (1, 3)),
    ];
    for (text, has_title, expected) in steps {
        let content = Content {
            title: has_title.then_some(&named),
            ..answer(text, &none)
        };
        let change = conversation.set(0, &content);
        assert_eq!((change.from, change.kept), expected, "{text}");
    }
    assert_eq!(conversation.messages()[0].blocks().len(), 4);
}

#[test]
fn a_folded_message_shows_its_title_alone_and_stays_as_a_person_left_it() {
    let mut conversation = Conversation::default();
    conversation.add(Speaker::Step);
    conversation.add(Speaker::Answer);
    let none = Citations::default();
    let named = title("Function call", true);
    let step = |text| Content {
        speaker: Speaker::Step,
        title: Some(&named),
        text: (Form::Code, text),
        citations: &none,
    };
    conversation.set(0, &step("{\n}"));
    conversation.set(1, &answer("Said.", &none));
    let shown = |it: &Conversation| it.messages()[0].blocks().len();
    assert_eq!(shown(&conversation), 1);
    assert_eq!(conversation.copy(conversation.ends().unwrap()), "Said.");
    assert!(conversation.fold(0));
    assert_eq!(shown(&conversation), 2);
    assert_eq!(conversation.set(0, &step("{\n  1\n}")).from, 1);
    assert_eq!(shown(&conversation), 2);
    assert_eq!(
        conversation.copy(conversation.ends().unwrap()),
        "{\n  1\n}\n\nSaid."
    );
    assert!(conversation.fold(0));
    assert_eq!(conversation.set(0, &step("{\n  2\n}")).from, 1);
    assert_eq!(shown(&conversation), 1);
    assert!(!conversation.fold(1), "an answer doesn't fold");
    assert!(!conversation.fold(2), "there is none");
}

/// The rule of a selection whose message is replaced: it stays where the same letters stand before each end, and is
/// let go where they don't.
#[test]
fn a_selection_stays_on_its_letters_or_goes() {
    let none = Citations::default();
    let cases = [
        // The same letters, though the source has moved.
        ("one two\n\nthree four", Some("two\n\nthree")),
        ("one two\n\n*three* four, and more", Some("two\n\nthree")),
        ("one two, and\n\nthree four", Some("two, and\n\nthree")),
        ("One two\n\nthree four", None),
        ("one two\n\nThree four", None),
        ("one two", None),
        ("", None),
    ];
    for (text, expected) in cases {
        let mut conversation = Conversation::default();
        conversation.add(Speaker::Answer);
        conversation.set(0, &answer("one **two**\n\nthree four", &none));
        let selection = select(&conversation, at(0, 0, 4), at(0, 1, 5));
        let stood = selection.stand(&conversation, 0);
        assert!(!conversation.is_grown_by(0, &answer(text, &none)));
        conversation.set(0, &answer(text, &none));
        let after = selection.after(stood, &conversation);
        let copied = after.map(|it| conversation.copy(it.range(&conversation).unwrap()));
        assert_eq!(copied.as_deref(), expected, "{text}");
    }
}

#[test]
fn a_selection_over_other_messages_stays_when_one_between_them_is_replaced() {
    let none = Citations::default();
    let mut conversation = Conversation::default();
    for text in ["one", "two", "three"] {
        let message = conversation.add(Speaker::Answer);
        conversation.set(message, &answer(text, &none));
    }
    let selection = select(&conversation, at(0, 0, 1), at(2, 0, 2));
    let stood = selection.stand(&conversation, 1);
    conversation.set(1, &answer("another", &none));
    let after = selection.after(stood, &conversation).unwrap();
    assert_eq!(after, selection);
    let range = after.range(&conversation).unwrap();
    assert_eq!(conversation.copy(range), "ne\n\nanother\n\nth");
    assert_eq!(selection.moved(2, 1, 0), None);
    assert_eq!(selection.moved(3, 1, 0), Some(selection));
    // One goes from between its ends, and two come before it: it is on the same letters.
    conversation.remove(1..2);
    let after = selection.moved(1, 1, 0).unwrap();
    conversation.insert(0, 7, Speaker::Answer);
    conversation.insert(1, 8, Speaker::Answer);
    let after = after.moved(0, 0, 2).unwrap();
    assert_eq!(
        conversation.copy(after.range(&conversation).unwrap()),
        "ne\n\nth"
    );
}

#[test]
fn a_persons_lines_end_where_they_ended_them() {
    let mut conversation = Conversation::default();
    conversation.add(Speaker::Person);
    let none = Citations::default();
    let content = Content {
        speaker: Speaker::Person,
        text: (Form::Lines, "one\ntwo\n\n- `three`"),
        ..answer("", &none)
    };
    conversation.set(0, &content);
    let copied = conversation.copy(conversation.ends().unwrap());
    assert_eq!(copied, "one\ntwo\n\n• three");
}

#[test]
fn a_file_s_lines_come_in_parts_and_are_copied_as_they_were() {
    let none = Citations::default();
    let lines = (0..101).map(|line| match line % 3 {
        0 => String::new(),
        _ => format!("{}# {line} ``` | *is* |", " ".repeat(line % 5)),
    });
    let file = lines.collect::<Vec<_>>().join("\n");
    let mut conversation = Conversation::default();
    conversation.add(Speaker::Answer);
    let content = Content {
        speaker: Speaker::Answer,
        title: None,
        text: (Form::File, &file),
        citations: &none,
    };
    conversation.set(0, &content);
    let blocks = conversation.messages()[0].blocks();
    let most = blocks.iter().map(|block| block.texts().count()).max();
    assert!(most.is_some_and(|most| most < 50), "{most:?}");
    // The first line is blank, and all of it is selected from its start.
    assert_eq!(conversation.copy(conversation.ends().unwrap()), file);
}
