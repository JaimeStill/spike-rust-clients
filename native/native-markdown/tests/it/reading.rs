//! A document that is read whole, a step at a time, is the one that arrives, can be stopped, and holds no more than it may.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::cutting::{Random, random_text};
use native_markdown::{At, Citations, Content, Conversation, Document, Form, Speaker, Unread};
use std::cell::Cell;
use std::sync::Arc;

const FORMS: [Form; 5] = [
    Form::Plain,
    Form::Code,
    Form::File,
    Form::Lines,
    Form::Markdown,
];

fn read(form: Form, text: &str) -> Document {
    Document::read_all(form, text.to_owned(), usize::MAX, || true).unwrap()
}

fn arrived(form: Form, text: &str) -> Conversation {
    let mut conversation = Conversation::default();
    conversation.add(Speaker::Nobody);
    let content = Content {
        speaker: Speaker::Nobody,
        title: None,
        text: (form, text),
        citations: &Citations::default(),
    };
    conversation.set(0, &content);
    conversation
}

/// Checks that a text reads as it does when it is set.
fn is_the_same(form: Form, text: &str) {
    let arrived = arrived(form, text);
    let own = arrived.messages()[0].blocks();
    let mut shown = Conversation::default();
    shown.add(Speaker::Nobody);
    shown.show(0, Arc::new(read(form, text)));
    let read = shown.messages()[0].blocks();
    let first = own.iter().zip(read).position(|(own, read)| own != read);
    assert_eq!((first, read.len()), (None, own.len()), "{form:?}");
    for block in 0..own.len() {
        let at = At {
            message: 0,
            block,
            text: 0,
            offset: 0,
        };
        assert_eq!(shown.pieces(at), arrived.pieces(at), "{form:?}");
    }
    assert!(shown.links(0, 0) == arrived.links(0, 0), "{form:?}");
}

/// A text of several steps: most blocks are short, and some are longer than a step.
fn long_text(random: &mut Random) -> String {
    let mut text = String::new();
    let mut last = String::new();
    for part in 0..120 {
        text += &random_text(random);
        text += ["\n\n", "\n", "\n```\n\n", "\n\n# A heading\n\n"][random.below(4)];
        if random.below(4) == 0 {
            text += &format!("[a link][label {part}] and\n\n");
            // Defined right there, or only at the end.
            let to = [&mut text, &mut last].into_iter().nth(random.below(2));
            *to.unwrap() += &format!("[Label  {part}]: /to/{part}\n\n");
        }
    }
    text + "\n\n" + &last
}

#[test]
fn what_is_read_in_steps_is_what_arrives() {
    let mut random = Random(0xace);
    let text = long_text(&mut random);
    assert!(text.len() > 700_000);
    for form in FORMS {
        is_the_same(form, &text);
    }
}

/// Where no block ends in a step, and where a step ends just where a block, a line or the text does.
#[test]
fn a_step_that_settles_nothing_is_taken_again_longer() {
    let rows = "| 1 | 2 |\n".repeat(70_000);
    let step = 256 << 10;
    for text in [
        String::new(),
        "\n".to_owned(),
        "a line\n".repeat(120_000),
        "a line\n".repeat(120_000) + "last",
        "word ".repeat(120_000),
        "x".repeat(600_000),
        format!("| a | b |\n|---|---|\n{rows}\nAfter.\n"),
        "- an item\n".repeat(60_000),
        // A label that is defined steps after the link that uses it.
        format!(
            "[a link][label]\n\n{}[Label]: /to\n",
            "Some words.\n\n".repeat(60_000)
        ),
        format!("{}\n", "y".repeat(step - 1)),
        format!("{}\n\nnext\n", "y".repeat(step - 1)),
        format!("{}\n    code\n", "y".repeat(step - 1)),
        format!("{}\n===\n", "y".repeat(step - 1)),
    ] {
        for form in FORMS {
            is_the_same(form, &text);
        }
    }
}

#[test]
fn a_document_that_nobody_wants_any_more_is_not_read_on() {
    let text = "Some words.\n\n".repeat(100_000);
    let asked = Cell::new(0);
    let is_wanted = || {
        asked.set(asked.get() + 1);
        asked.get() < 3
    };
    for form in [Form::File, Form::Markdown] {
        asked.set(0);
        let read = Document::read_all(form, text.clone(), usize::MAX, is_wanted);
        assert_eq!((read.err(), asked.get()), (Some(Unread::Stopped), 3));
    }
}

/// Whatever its shape, for each has its own ratio of what it holds to its length.
#[test]
fn a_document_holds_no_more_than_it_may() {
    let table = "| a | b | c | d |\n|---|---|---|---|\n".to_owned();
    for (form, text) in [
        (Form::File, "\n".repeat(1 << 20)),
        (Form::File, "a line\n".repeat(150_000)),
        (Form::Markdown, "a *word* and\n\n".repeat(80_000)),
        (Form::Markdown, "- a\n".repeat(1 << 18)),
        (
            Form::Markdown,
            table + &"| 1 | 2 | 3 | 4 |\n".repeat(50_000),
        ),
    ] {
        let whole = read(form, &text);
        let weight = whole.weight();
        assert!(weight > 10 * text.len(), "{weight}");
        let most = |most| Document::read_all(form, text.clone(), most, || true);
        assert_eq!(most(weight / 2).err(), Some(Unread::TooMuch));
    }
    // What the parser alone would hold is bounded before it holds it.
    let marks = "*".repeat(1 << 20);
    let read = Document::read_all(Form::Markdown, marks, 64 << 20, || true);
    assert_eq!(read.err(), Some(Unread::TooMuch));
}

/// All of a long table is one step, which asks too, so that who waits for the next text isn't kept waiting by this one.
#[test]
fn a_stop_is_heard_within_one_block() {
    let table = "|a|b|\n|-|-|\n".to_owned() + &"|1|2|\n".repeat(30_000);
    let read = |most: usize| {
        let asked = Cell::new(0);
        let ask = || {
            asked.set(asked.get() + 1);
            asked.get() <= most
        };
        let read = Document::read_all(Form::Markdown, table.clone(), usize::MAX, ask);
        (read.map(|_| ()), asked.get())
    };
    let (whole, asks) = read(usize::MAX);
    assert_eq!(whole, Ok(()));
    assert!(asks > 100, "{asks}");
    for most in [1, 2, asks / 2, asks - 1] {
        assert_eq!(read(most), (Err(Unread::Stopped), most + 1));
    }
}

mod stress {
    #[test]
    #[ignore = "long, in release"]
    fn many_long_texts_read_in_steps_are_what_arrives() {
        let mut random = super::Random(0xfade);
        for _ in 0..60 {
            let text = super::long_text(&mut random);
            for form in super::FORMS {
                super::is_the_same(form, &text);
            }
        }
    }

    /// The longest that a stop waits, in one block that is as long as is read.
    #[test]
    #[ignore = "a measure, in release"]
    fn a_stop_in_one_long_block_is_heard_soon() {
        use native_markdown::{Document, Form};
        use std::cell::Cell;
        use std::time::{Duration, Instant};
        const LONG: usize = 31 << 20;
        let of = |head: &str, row: &str, end: &str, long: usize| {
            head.to_owned() + &row.repeat(long / row.len()) + end
        };
        let table = "| 1017 | copper lantern | harbour | 48211 | the winter signal record |\n";
        for (what, form, text) in [
            (
                "a table",
                Form::Markdown,
                of("|a|b|c|d|e|\n|-|-|-|-|-|\n", table, "", 11 << 20),
            ),
            (
                "a dense table",
                Form::Markdown,
                of("|a|b|\n|-|-|\n", "|1|2|\n", "", 3 << 20),
            ),
            (
                "a paragraph",
                Form::Markdown,
                of("", "a word and more\n", "", LONG),
            ),
            (
                "marks",
                Form::Markdown,
                of("", "*a* `b` [c](d) ", "", 2 << 20),
            ),
            (
                "open marks",
                Form::Markdown,
                of("", "*a _b [c ", "", 1 << 20),
            ),
            (
                "code",
                Form::Markdown,
                of("```\n", "a line of some code\n", "```\n", LONG / 2),
            ),
            ("a list", Form::Markdown, of("", "- a\n", "", 1 << 20)),
            (
                "a quote",
                Form::Markdown,
                of("", "> some words\n", "", 1 << 20),
            ),
            (
                "lines",
                Form::File,
                of("", "a line of some code\n", "", LONG),
            ),
            ("one line", Form::File, of("", "a word and more ", "", LONG)),
        ] {
            let (last, most) = (Cell::new(Instant::now()), Cell::new(Duration::ZERO));
            let asks = Cell::new(0);
            let ask = || {
                most.set(most.get().max(last.get().elapsed()));
                last.set(Instant::now());
                asks.set(asks.get() + 1);
                true
            };
            let began = Instant::now();
            let read = Document::read_all(form, text, 512 << 20, ask);
            let took = began.elapsed();
            ask();
            let (most, asks) = (most.get(), asks.get());
            eprintln!("{what}: {most:?} at most between {asks} asks, {took:?} in all");
            // The parser finds a text's blocks in one go, and this is what that takes for the longest there is.
            assert!(most < Duration::from_millis(500), "{what}: {most:?}");
            drop(read);
        }
    }
}
