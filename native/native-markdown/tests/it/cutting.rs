//! A long block is cut into pieces, and what is asked of it gives what it would whole.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_markdown::{
    At, Block, Citations, Content, Conversation, Form, Grain, Joint, Kind, Selection, Speaker,
};
use unicode_segmentation::UnicodeSegmentation as _;

/// The longest that stays together, with the word that a cut waits for, and the most lines.
const MOST: usize = 4096;
const OVER: usize = 256;
const TOGETHER: usize = 32;

fn said(form: Form, text: &str) -> Conversation {
    let mut conversation = Conversation::default();
    conversation.add(Speaker::Answer);
    set(&mut conversation, form, text);
    conversation
}

fn set(conversation: &mut Conversation, form: Form, text: &str) -> native_markdown::Change {
    let citations: Citations = [("h1", "/one")].into_iter().collect();
    let content = Content {
        speaker: Speaker::Answer,
        title: None,
        text: (form, text),
        citations: &citations,
    };
    conversation.set(0, &content)
}

fn blocks(conversation: &Conversation) -> &[Block] {
    conversation.messages()[0].blocks()
}

fn copied(conversation: &Conversation) -> String {
    conversation.copy(conversation.ends().unwrap())
}

fn letters(block: &Block) -> usize {
    block.texts().map(|text| text.as_str().len()).sum()
}

fn at(block: usize, offset: usize) -> At {
    At {
        message: 0,
        block,
        text: 0,
        offset,
    }
}

/// What a press of a grain selects at a place.
fn pressed(conversation: &Conversation, at: At, grain: Grain) -> String {
    let selection = Selection::new(conversation, at, at, grain).unwrap();
    conversation.copy(selection.range(conversation).unwrap())
}

/// Words without a line break, each its own number.
fn words(bytes: usize) -> String {
    let words = (0..).map(|number| format!("word{number} "));
    let mut text = String::new();
    for word in words {
        if text.len() + word.len() > bytes {
            break;
        }
        text += &word;
    }
    text + "end"
}

/// Checks the pieces of the one block of a message, and returns how many there are.
fn check(conversation: &Conversation) -> usize {
    let blocks = blocks(conversation);
    for (number, block) in blocks.iter().enumerate() {
        assert_eq!(block.piece.number, number);
        let before = number.checked_sub(1).map(|it| blocks[it].piece.after);
        assert_eq!(block.piece.before, before.unwrap_or_default());
        let is_last = number + 1 == blocks.len();
        assert_eq!(block.piece.after == Joint::Apart, is_last, "{number}");
        assert!(letters(block) > 0 || block.count() > 0);
    }
    blocks.len()
}

#[test]
fn what_is_no_longer_than_the_longest_is_one() {
    let line = "a".repeat(MOST);
    let lines = "a line\n".repeat(TOGETHER);
    let table = format!("|a|b|\n|-|-|\n{}", "|c|d|\n".repeat(TOGETHER - 1));
    for (form, text) in [
        (Form::Plain, line.as_str()),
        (Form::File, &line),
        (Form::File, &lines),
        (Form::Code, &lines),
        (Form::Markdown, &table),
        (Form::Markdown, &words(MOST - 3)),
    ] {
        let conversation = said(form, text);
        assert_eq!(check(&conversation), 1, "{form:?}");
    }
}

/// Whatever is in it: what is copied is the text itself, and no piece is longer than it may be.
#[test]
fn a_cut_adds_nothing_to_what_is_copied_and_takes_nothing_away() {
    let spaces = format!("{}{}b", "a ".repeat(2040), " ".repeat(5000));
    let breaks = format!("{}{}b", "a ".repeat(2040), "\n".repeat(5000));
    let mixed = "one two\n\n  three\tfour \u{a0}five\r\n".repeat(700);
    for text in [
        words(20_000),
        "x".repeat(20_000),
        "東京倉庫の記録".repeat(1000),
        "שלום עולם ".repeat(1500),
        "e\u{301}\u{302}".repeat(4000),
        "👩‍👩‍👧‍👦".repeat(1000),
        "🇳🇱🇧🇪".repeat(1300),
        spaces,
        breaks,
        mixed,
        "a line of a file\n".repeat(900),
        "\n".repeat(9000),
    ] {
        for form in [Form::Plain, Form::Code, Form::File] {
            let conversation = said(form, &text);
            let name: String = text.chars().take(12).collect();
            assert!(check(&conversation) > 1, "{form:?} {name}");
            let whole = if form == Form::Plain {
                &*text
            } else {
                text.strip_suffix('\n').unwrap_or(&text)
            };
            assert_eq!(copied(&conversation), whole, "{form:?} {name}");
            for block in blocks(&conversation) {
                assert!(letters(block) <= MOST + OVER, "{form:?} {name}");
                assert!(form == Form::Plain || block.count() <= TOGETHER);
            }
        }
    }
}

/// A cut falls between two words where there are any, and never within a letter of several code points.
#[test]
fn a_cut_falls_at_the_end_of_a_word_or_else_between_two_letters() {
    // The space with an accent on it stands where the first cut is looked for.
    let accent = format!(
        "{}{}",
        "x".repeat(9),
        "one two\u{20}\u{301}three ".repeat(900)
    );
    for text in [
        accent,
        "one two, three ".repeat(1000),
        "one two\u{20}\u{301}three ".repeat(900),
        "e\u{301}".repeat(9000),
        "👩‍👩‍👧‍👦".repeat(1000),
    ] {
        let conversation = said(Form::Plain, &text);
        let mut ends = Vec::new();
        let mut end = 0;
        for block in blocks(&conversation) {
            end += letters(block);
            ends.push(end);
        }
        let whole: Vec<usize> = if text.contains(' ') {
            let starts = text.match_indices(' ').map(|(at, _)| at + 1);
            starts.chain([text.len()]).collect()
        } else {
            let starts = text.grapheme_indices(true).map(|(at, _)| at);
            starts.chain([text.len()]).collect()
        };
        assert!(ends.iter().all(|end| whole.contains(end)), "{ends:?}");
        let letters: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).collect();
        let is_letter = |end: &usize| *end == text.len() || letters.contains(end);
        assert!(ends.iter().all(is_letter), "{ends:?}");
    }
    // One letter alone may be longer than a piece.
    let marked = format!("a{} b", "\u{301}".repeat(9000));
    assert_eq!(copied(&said(Form::Plain, &marked)), marked);
}

#[test]
fn a_press_on_a_word_or_a_passage_takes_it_whole_across_a_cut() {
    let word = "x".repeat(20_000);
    let text = format!("one {word} two");
    let conversation = said(Form::Plain, &text);
    let count = check(&conversation);
    for block in 0..count - 1 {
        assert_eq!(pressed(&conversation, at(block, 10), Grain::Word), word);
        assert_eq!(pressed(&conversation, at(block, 10), Grain::Passage), text);
    }
    let conversation = said(Form::Plain, &words(9000));
    let second = blocks(&conversation)[1].texts().next().unwrap().as_str();
    let first = second.split(' ').next().unwrap();
    assert_eq!(pressed(&conversation, at(1, 0), Grain::Word), first);

    let code = "let a = 1;\n".repeat(100);
    let conversation = said(Form::Code, &code);
    assert_eq!(check(&conversation), 4);
    assert_eq!(
        pressed(&conversation, at(2, 0), Grain::Passage),
        code.trim_end()
    );
    let file = format!("one\n{word}\ntwo");
    let conversation = said(Form::File, &file);
    assert_eq!(pressed(&conversation, at(2, 0), Grain::Passage), word);
    assert_eq!(pressed(&conversation, at(0, 0), Grain::Passage), "one");
}

/// Both parts of a link that a cut falls in are one link, which is judged and told by all of its words, and so are both
/// parts of what is bold and of code.
#[test]
fn a_link_that_a_cut_falls_in_is_one() {
    let before = words(MOST - 20);
    let text = format!(
        "{before} **[a link of *many* `words and more` words](https://a.example/) bold [h1]** and [h1] {}",
        words(6000)
    );
    let conversation = said(Form::Markdown, &text);
    assert!(check(&conversation) > 1);
    let links = conversation.links(0, 0);
    assert_eq!(links.len(), 3);
    assert_eq!(links[0].words, "a link of many words and more words");
    assert_eq!((links[0].at.block, links[0].rest.len()), (0, 1));
    let (rest, end) = links[0].rest[0];
    let parts = [(links[0].at, links[0].end), (rest, end)];
    let parts = parts.map(|(at, end)| {
        let letters = conversation.text(at).unwrap().as_str();
        letters[at.offset..end].to_owned()
    });
    assert_eq!(parts.concat(), links[0].words);
    assert!(parts.iter().all(|part| !part.is_empty()), "{parts:?}");
    assert_eq!(conversation.links(0, 1).len(), 2, "it starts before");
    // The last link of the second is after what is bold.
    let spans = |block: usize| conversation.text(at(block, 0)).unwrap().spans();
    let (first, second) = (spans(0), spans(1));
    let (last, second) = second.split_last().unwrap();
    let is_bold = |it: &(_, native_markdown::Look)| it.1.strong;
    assert!(!is_bold(last) && first.iter().chain(second).all(is_bold));
    let is_code = |it: &(_, native_markdown::Look)| it.1.code;
    assert!(first.iter().chain(second).any(is_code));
}

/// Every piece of a table says how many rows are above it, and has the cells its width follows from.
#[test]
fn a_table_is_cut_between_its_rows() {
    let rows: String = (0..100).map(|row| format!("| {row} | cell |\n")).collect();
    let text = format!("| n | what |\n|--:|---|\n{rows}| 7 | the longest of all |\n\nAfter.");
    let conversation = said(Form::Markdown, &text);
    let blocks = blocks(&conversation);
    let (tables, after) = blocks.split_at(blocks.len() - 1);
    let mut count = 0;
    let mut whole = None;
    for block in tables {
        let Kind::Table {
            rows,
            above,
            longest,
            ..
        } = &block.kind
        else {
            panic!("{:?}", block.kind);
        };
        assert_eq!(*above, count);
        count += rows.len();
        let longest = longest.as_ref().unwrap();
        assert!(
            longest[1]
                .iter()
                .any(|it| it.as_str() == "the longest of all")
        );
        assert_eq!(whole.get_or_insert(longest), &longest);
    }
    assert_eq!((tables.len(), count), (4, 102));
    assert_eq!(after[0].piece.number, 0);
    let copied = copied(&conversation);
    let lines: Vec<&str> = copied.lines().collect();
    assert_eq!(lines[..3], ["n\twhat", "0\tcell", "1\tcell"]);
    assert_eq!(lines[101..], ["7\tthe longest of all", "", "After."]);
}

/// Only its first piece is marked, and all are as far in as that.
#[test]
fn what_goes_on_in_a_list_or_a_quote_stays_in_it() {
    let text = format!("- one\n- {}\n\n> {}\n", words(6000), words(6000));
    let conversation = said(Form::Markdown, &text);
    let found: Vec<_> = blocks(&conversation)
        .iter()
        .map(|it| (it.marker.is_some(), it.depth, it.quotes, it.piece.number))
        .collect();
    let list = [(true, 1, 0, 0), (true, 1, 0, 0), (false, 1, 0, 1)];
    let quote = [(false, 0, 1, 0), (false, 0, 1, 1)];
    assert_eq!(found, [&list[..], &quote[..]].concat());
    let copied = copied(&conversation);
    assert_eq!(
        copied,
        format!("• one\n• {}\n\n{}", words(6000), words(6000))
    );
}

/// What arrives goes on from what is there: a piece that has one after it is never another again, and a spot stays at
/// its letter.
#[test]
fn what_has_arrived_stays_where_it_is_as_more_does() {
    for (form, text) in [
        (Form::Plain, words(14_000)),
        (Form::Markdown, words(14_000)),
        (
            Form::Markdown,
            format!("```\n{}", "let a = 1;\n".repeat(90)),
        ),
        (Form::Markdown, "東京倉庫".repeat(1100)),
    ] {
        let mut conversation = said(form, "");
        let mut settled: Vec<String> = Vec::new();
        let mut arrived = 0;
        let pieces: Vec<&str> = text.split_inclusive(' ').collect();
        let pieces = if pieces.len() > 1 {
            pieces
        } else {
            text.graphemes(true).collect()
        };
        for piece in pieces {
            let was = blocks(&conversation).to_vec();
            arrived += piece.len();
            let change = set(&mut conversation, form, &text[..arrived]);
            let now = blocks(&conversation);
            assert_eq!(was[..change.from], now[..change.from]);
            assert!(
                change.from + 2 >= was.len(),
                "{} of {}",
                change.from,
                was.len()
            );
            let done = &now[..now.len().saturating_sub(1)];
            let done: Vec<String> = done
                .iter()
                .map(|it| format!("{:?}", it.texts().collect::<Vec<_>>()))
                .collect();
            assert!(done.starts_with(&settled), "at {arrived}");
            settled = done;
        }
        assert!(settled.len() > 1);
    }
}

/// A place is found again on either side of a cut, and where the source writes a letter otherwise.
#[test]
fn a_spot_is_found_at_its_letter_in_every_piece() {
    let text = format!("{}&amp; {}", words(MOST - 6), "a &lt; b\n".repeat(900));
    let conversation = said(Form::Markdown, &text);
    assert!(check(&conversation) > 2);
    for (number, block) in blocks(&conversation).iter().enumerate() {
        let letters = block.texts().next().unwrap().as_str();
        for (offset, _) in letters.char_indices().step_by(7) {
            let there = at(number, offset);
            let found = conversation.find(conversation.spot(there).unwrap());
            assert_eq!(found, Some(there));
        }
    }
}
