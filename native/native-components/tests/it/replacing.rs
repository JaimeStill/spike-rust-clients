//! A message that says something else, however that comes: what a person was reading, had selected, had the focus on,
//! and had opened stays.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::{self, ANSWER, Id, Transcript, Window, change, frames, open, painted, shown};
use native_components::{Command, LinkKey, Scroll};
use native_markdown::{Citations, Content, Form, Speaker, Title, Tone};
use native_toolkit::contract::{Driver, Ink, Mark};
use native_toolkit::controls::aria::{Action, Role};
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{Point, node_id};

on_each_backend!(
    a_reader_s_place_stays_through_each_change,
    the_line_at_the_top_stays_while_the_block_that_has_it_grows,
    a_selection_over_other_messages_stays_through_each_change,
    a_selection_in_a_message_stays_on_its_letters_or_goes,
    the_focus_and_what_is_open_stay_through_each_change,
    a_message_keeps_what_a_person_did_with_it_wherever_it_comes_to_stand,
    a_message_is_told_by_the_name_it_has_now,
    a_title_folds_a_step_by_key_click_and_tool,
    opening_a_step_moves_nothing_above_it_and_the_end_is_followed_again,
    what_a_person_wrote_stands_at_the_right_in_a_box_as_wide_as_it_needs,
    who_wrote_it_stands_in_its_box_at_the_right,
    what_is_under_way_moves_and_asks_for_frames_only_in_view,
    the_keys_of_a_page_move_a_conversation_and_its_end_follows,
    messages_that_go_take_their_selection_and_controls_along,
    where_a_link_leads_is_told_before_it_is_followed,
    what_stands_behind_code_stays_in_its_line,
);

const SIZE: (f32, f32) = (820.0, 500.0);

/// What a tool is told the messages are called, in order.
fn articles(reading: &impl Driver<Window>) -> Vec<String> {
    reading.told(|heard| {
        let all = heard.nodes.values();
        let lists = all.filter(|it| {
            let first = it.children.first().and_then(|id| heard.nodes.get(id));
            first.is_some_and(|it| it.role == Role::Article)
        });
        let ids = lists.flat_map(|it| &it.children);
        let articles = ids.filter_map(|id| heard.nodes.get(id));
        articles
            .map(|it| it.label.clone().unwrap_or_default())
            .collect()
    })
}

fn title(name: &str, code: &str) -> Title {
    let mut pieces = vec![(Tone::Name, name.to_owned())];
    if !code.is_empty() {
        pieces.push((Tone::Code, code.to_owned()));
    }
    Title {
        pieces,
        folds: !code.is_empty(),
    }
}

fn say(
    transcript: &mut Transcript,
    at: Option<usize>,
    speaker: Speaker,
    text: &str,
    cites: &Citations,
) -> usize {
    let (title, form) = match speaker {
        Speaker::Person => (title("User", ""), Form::Lines),
        Speaker::Step => (title("Function call", "search"), Form::Code),
        _ => (title("Assistant", ""), Form::Markdown),
    };
    let message = at.unwrap_or_else(|| transcript.add(speaker));
    let content = Content {
        speaker,
        title: Some(&title),
        text: (form, text),
        citations: cites,
    };
    transcript.set(message, &content);
    message
}

/// A question, two steps, and an answer that cites, as a session has them: messages 0 to 3 of those it adds.
pub fn session(transcript: &mut Transcript) {
    let none = Citations::default();
    say(
        transcript,
        None,
        Speaker::Person,
        "How long?\nAnd from *when*?\n\n- each",
        &none,
    );
    say(
        transcript,
        None,
        Speaker::Step,
        "{\n  \"query\": \"records\"\n}",
        &none,
    );
    say(transcript, None, Speaker::Step, "[\n  1,\n  2\n]", &none);
    say(transcript, None, Speaker::Answer, CITING, &none);
}

const CITING: &str =
    "Seven years [h1], from the end [h2, h3] of the [contract](/doc/7).\n\nFive for customs.";

fn cited() -> Citations {
    [("h1", "/items/1"), ("h2", "/items/2")]
        .into_iter()
        .collect()
}

/// Three sessions' worth: the middle one, messages 4 to 7, is what changes.
fn written() -> Transcript {
    let mut transcript = reading::transcript();
    for _ in 0..3 {
        session(&mut transcript);
        let none = Citations::default();
        let last = transcript.conversation().messages().len() - 1;
        say(
            &mut transcript,
            Some(last),
            Speaker::Answer,
            &format!("{CITING}\n\n{ANSWER}"),
            &none,
        );
    }
    transcript
}

type Changes = Box<dyn Fn(&mut Transcript)>;

/// Each way a message changes, made to message 7: a word arrives, a turn commits as other text, a citation resolves,
/// its title goes on, it becomes another speaker's; and a step above it opens.
fn changes() -> Vec<(&'static str, Changes)> {
    let set = |text: String, cites: Citations| {
        Box::new(move |it: &mut Transcript| {
            say(it, Some(7), Speaker::Answer, &text, &cites);
        }) as Changes
    };
    let whole = format!("{CITING}\n\n{ANSWER}");
    vec![
        ("a word", set(format!("{whole} more"), Citations::default())),
        ("a citation", set(whole.clone(), cited())),
        ("a commit", set(format!("Before.\n\n{whole}"), cited())),
        (
            "shorter",
            set("Only this.".to_owned(), Citations::default()),
        ),
        (
            "a refusal",
            Box::new(|it| {
                say(it, Some(7), Speaker::Refusal, "No.", &Citations::default());
            }),
        ),
    ]
}

/// Shows what was asked for, and all that follows from it.
fn rest(reading: &mut impl Driver<Window>) {
    reading.frame();
    reading.rest();
}

fn wake<D: Driver<Window>>(transcript: Transcript) -> D {
    let mut reading: D = open(SIZE, transcript);
    rest(&mut reading);
    reading
}

/// A link of message 11, which no change here touches.
const LATER: Id = Id::Link(LinkKey {
    message: 11,
    source: 47,
});

/// Each line of a text, by its number.
type Each = fn(usize) -> String;

/// In a block of code, a paragraph, and a table whose first column takes more room as it goes on, so that every row wraps
/// anew.
fn the_line_at_the_top_stays_while_the_block_that_has_it_grows<D: Driver<Window>>() {
    let shapes: [(&str, Each); 3] = [
        ("```\n", |at| format!("line {at};\n")),
        ("", |at| format!("words {at}; ")),
        ("|a|b|\n|-|-|\n", |at| {
            let wide = if at > 60 { 30 } else { 3 };
            format!(
                "|cell {at}; {}|{}|\n",
                "w".repeat(wide),
                "and more ".repeat(20)
            )
        }),
    ];
    for (head, line) in shapes {
        let text = |count| head.to_owned() + &(0..count).map(line).collect::<String>();
        let count = if head.is_empty() { 700 } else { 60 };
        let mut transcript = reading::transcript();
        let none = Citations::default();
        say(&mut transcript, None, Speaker::Answer, &text(count), &none);
        let mut reading: D = wake(transcript);
        reading.point(Point::new(300.0, 200.0));
        // The end is in view still, and isn't followed.
        reading.wheel(reading::fingers(77.0));
        rest(&mut reading);
        let first = |reading: &D| {
            let painted = painted(reading);
            let line = painted.lines.iter().find(|line| line.rect.bottom > 0.0);
            let line = line.unwrap();
            let words = line.letters.iter().map(|(letter, _)| letter.as_str());
            (words.collect::<String>(), line.rect.top)
        };
        let (words, top) = first(&reading);
        for more in [1, 7, 40, 300] {
            let transcript = &mut change(&mut reading).transcript;
            say(
                transcript,
                Some(0),
                Speaker::Answer,
                &text(count + more),
                &none,
            );
            rest(&mut reading);
            let (now, at) = first(&reading);
            assert!(
                now.starts_with(words.trim_end()),
                "{more} more of {head:?}: {words}, now {now}"
            );
            assert!(
                (at - top).abs() < 1.5,
                "{more} more of {head:?}: {words} at {top}, now {at}"
            );
        }
    }
}

fn a_reader_s_place_stays_through_each_change<D: Driver<Window>>() {
    for (name, change_it) in changes() {
        // At the start, up from the end within the last message, and within the one that changes itself, but where
        // what is read there goes.
        for up in [f32::MAX, 300.0, 900.0] {
            if up == 900.0 && matches!(name, "shorter" | "a refusal") {
                continue;
            }
            let mut reading: D = wake(written());
            reading.point(Point::new(300.0, 200.0));
            reading.wheel(reading::fingers(up.min(1.0e7)));
            rest(&mut reading);
            let line = |reading: &D| {
                let lines = painted(reading).lines.into_iter();
                let mut lines = lines.map(|it| (it.words(), it.rect.top));
                lines.find(|(_, top)| *top > 0.0).unwrap()
            };
            let before = line(&reading);
            change_it(&mut change(&mut reading).transcript);
            rest(&mut reading);
            let after = line(&reading);
            assert_eq!(before.0, after.0, "{name}, {up} up");
            let moved = (before.1 - after.1).abs();
            assert!(moved < 1.5, "{name}, {up} up: {before:?} {after:?}");
        }
    }
}

fn a_selection_over_other_messages_stays_through_each_change<D: Driver<Window>>() {
    for (name, change_it) in changes() {
        let mut reading: D = wake(written());
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::Start));
        rest(&mut reading);
        let seen = painted(&reading);
        let (from, to) = (seen.find("How |long?"), seen.find("Five for cus|toms."));
        reading.drag(from, to);
        let selected = shown(&reading).transcript.selected().unwrap();
        assert!(
            selected.starts_with("long?") && selected.ends_with("Five for cus"),
            "{selected}"
        );
        change_it(&mut change(&mut reading).transcript);
        rest(&mut reading);
        assert_eq!(
            shown(&reading).transcript.selected(),
            Some(selected),
            "{name}"
        );
    }
}

fn a_selection_in_a_message_stays_on_its_letters_or_goes<D: Driver<Window>>() {
    for (name, change_it) in changes() {
        let mut transcript = reading::transcript();
        let none = Citations::default();
        for _ in 0..7 {
            say(&mut transcript, None, Speaker::Answer, "One.", &none);
        }
        let last = say(
            &mut transcript,
            None,
            Speaker::Answer,
            &format!("{CITING}\n\n{ANSWER}"),
            &none,
        );
        assert_eq!(last, 7);
        let mut reading: D = open((SIZE.0, 900.0), transcript);
        rest(&mut reading);
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::Start));
        rest(&mut reading);
        let seen = painted(&reading);
        let (from, to) = (seen.find("Seven |years"), seen.find("Five f|or customs."));
        reading.drag(from, to);
        let selected = shown(&reading).transcript.selected();
        assert!(selected.is_some());
        change_it(&mut change(&mut reading).transcript);
        rest(&mut reading);
        let stays = matches!(name, "a word" | "a citation");
        let expected = selected.filter(|_| stays);
        assert_eq!(shown(&reading).transcript.selected(), expected, "{name}");
    }
}

fn the_focus_and_what_is_open_stay_through_each_change<D: Driver<Window>>() {
    for (name, change_it) in changes() {
        let mut reading: D = wake(written());
        for message in [5, 9] {
            change(&mut reading).asked.push(Command::Fold(message));
        }
        rest(&mut reading);
        let later = shown(&reading).transcript.conversation().links(11, 0)[0].source;
        assert_eq!(
            LATER,
            Id::Link(LinkKey {
                message: 11,
                source: later
            })
        );
        for id in [LATER, Id::Fold(6)] {
            reading.ask(Action::Focus, node_id(&id));
            rest(&mut reading);
            assert_eq!(reading.app().focus(), Some(&id));
            change_it(&mut change(&mut reading).transcript);
            rest(&mut reading);
            assert_eq!(reading.app().focus(), Some(&id), "{name}");
            let messages = shown(&reading).transcript.conversation().messages();
            let are_open: Vec<_> = [5, 6, 9].map(|it| messages[it].is_open()).into();
            assert_eq!(are_open, [Some(true), Some(false), Some(true)], "{name}");
        }
        // A step that says something else itself stays open too.
        let step = &mut change(&mut reading).transcript;
        say(step, Some(5), Speaker::Step, "{}", &Citations::default());
        let is_open = step.conversation().messages()[5].is_open();
        assert_eq!(is_open, Some(true), "{name}");
    }
}

/// Messages come and go by their keys, each before the ones that a person reads, has open, selected, and is at.
fn a_message_keeps_what_a_person_did_with_it_wherever_it_comes_to_stand<D: Driver<Window>>() {
    let cases: [(&str, &[u64]); 5] = [
        ("one went", &[0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11]),
        ("the first went", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
        (
            "others came",
            &[90, 0, 1, 2, 3, 4, 91, 92, 5, 6, 7, 8, 9, 10, 11],
        ),
        (
            "some came where some went",
            &[0, 1, 90, 91, 92, 5, 6, 7, 8, 9, 10, 11],
        ),
        ("the last went", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]),
    ];
    for (name, keys) in cases {
        let mut reading: D = wake(written());
        change(&mut reading).asked.push(Command::Fold(5));
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::Start));
        rest(&mut reading);
        reading.ask(Action::Focus, node_id(&Id::Fold(5)));
        rest(&mut reading);
        reading.point(Point::new(300.0, 200.0));
        let place = |reading: &D| {
            let all = reading.app().places();
            let mut own = all.filter(|(id, ..)| **id == Id::Fold(5));
            own.next().map(|it| it.1.top)
        };
        // It stands at the top, so that all that comes and goes before it is out of view.
        let top = place(&reading).unwrap();
        reading.wheel(reading::fingers(5.0 - top));
        rest(&mut reading);
        let seen = painted(&reading);
        // It is open, and what is selected in it stands on the screen.
        let (from, to) = (seen.find("\"que|ry\""), seen.find("\"rec|ords\""));
        reading.drag(from, to);
        reading.ask(Action::Focus, node_id(&Id::Fold(5)));
        rest(&mut reading);
        let (before, selected) = (place(&reading), shown(&reading).transcript.selected());
        assert!(
            before.is_some() && selected.is_some(),
            "{before:?} {selected:?}"
        );
        let none = Citations::default();
        let transcript = &mut change(&mut reading).transcript;
        transcript.arrange(0, keys);
        for (index, key) in keys.iter().enumerate().filter(|(_, key)| **key >= 90) {
            let said = format!("New {key}.");
            say(transcript, Some(index), Speaker::Answer, &said, &none);
        }
        rest(&mut reading);
        let messages = shown(&reading).transcript.conversation().messages();
        let now: Vec<u64> = messages.iter().map(|it| it.key).collect();
        assert_eq!(now, keys, "{name}");
        let open = messages.iter().filter(|it| it.is_open() == Some(true));
        assert_eq!(open.map(|it| it.key).collect::<Vec<_>>(), [5], "{name}");
        assert_eq!(reading.app().focus(), Some(&Id::Fold(5)), "{name}");
        assert_eq!(shown(&reading).transcript.selected(), selected, "{name}");
        let after = place(&reading);
        let moved = before
            .zip(after)
            .map(|(before, after)| (before - after).abs());
        assert!(
            moved.is_some_and(|it| it < 1.5),
            "{name}: {before:?} {after:?}"
        );
        // Each link leads from the message it is in.
        let links = messages.iter().enumerate();
        for (index, message) in links.filter(|(_, it)| it.speaker == Speaker::Answer) {
            for link in shown(&reading).transcript.conversation().links(index, 0) {
                let id = Id::Link(LinkKey {
                    message: message.key,
                    source: link.source,
                });
                let control = native_toolkit::App::page(reading.app()).find(&id);
                assert_eq!(control.map(|it| it.name), Some(link.words), "{name}");
            }
        }
    }
}

/// Each title is one line, so that a message whose title changes, or that another comes to stand before, takes the place
/// and the height that one had.
fn a_message_is_told_by_the_name_it_has_now<D: Driver<Window>>() {
    let calls = |transcript: &mut Transcript, names: &[&str]| {
        for (index, name) in names.iter().enumerate() {
            let content = Content {
                speaker: Speaker::Step,
                title: Some(&title("Call", name)),
                text: (Form::Code, "{}"),
                citations: &Citations::default(),
            };
            transcript.set(index, &content);
        }
    };
    let mut transcript = reading::transcript();
    transcript.arrange(0, &[1, 2, 3]);
    calls(&mut transcript, &["one", "two", "three now"]);
    let mut reading: D = wake(transcript);
    rest(&mut reading);
    assert_eq!(
        articles(&reading),
        ["Call one", "Call two", "Call three now"]
    );
    let transcript = &mut change(&mut reading).transcript;
    calls(transcript, &["one", "two", "three"]);
    rest(&mut reading);
    assert_eq!(articles(&reading), ["Call one", "Call two", "Call three"]);
    let transcript = &mut change(&mut reading).transcript;
    transcript.arrange(0, &[1, 9, 2, 3]);
    calls(transcript, &["one", "new", "two", "three"]);
    rest(&mut reading);
    let now = ["Call one", "Call new", "Call two", "Call three"];
    assert_eq!(articles(&reading), now);
}

fn a_title_folds_a_step_by_key_click_and_tool<D: Driver<Window>>() {
    let mut transcript = reading::transcript();
    session(&mut transcript);
    let mut reading: D = wake(transcript);
    let is_open = |reading: &D| shown(reading).transcript.conversation().messages()[1].is_open();
    let told = |reading: &D| {
        reading.told(|heard| {
            let node = &heard.nodes[&node_id(&Id::Fold(1))];
            (node.role, node.label.clone(), node.expanded)
        })
    };
    let label = Some("Function call search".to_owned());
    assert_eq!(told(&reading), (Role::Button, label.clone(), Some(false)));
    let has_body = |reading: &D| {
        painted(reading)
            .lines
            .iter()
            .any(|it| it.words().contains("records"))
    };
    assert!(!has_body(&reading));
    // By a click on its words, as on a link's.
    let place = |reading: &D| {
        let all = reading.app().places();
        let mut own = all.filter(|(id, ..)| **id == Id::Fold(1));
        own.next().unwrap().1.center()
    };
    let at = place(&reading);
    reading.click(at);
    rest(&mut reading);
    assert_eq!((is_open(&reading), has_body(&reading)), (Some(true), true));
    assert_eq!(told(&reading), (Role::Button, label, Some(true)));
    // By a tool.
    reading.ask(Action::Click, node_id(&Id::Fold(1)));
    rest(&mut reading);
    assert_eq!(
        (is_open(&reading), has_body(&reading)),
        (Some(false), false)
    );
    // By the keyboard: the conversation has the focus at first, and its controls follow it.
    let mut transcript = reading::transcript();
    session(&mut transcript);
    let mut reading: D = wake(transcript);
    assert_eq!(reading.app().focus(), Some(&Id::Whole));
    reading.tab(false);
    reading.frame();
    assert_eq!(reading.app().focus(), Some(&Id::Fold(1)));
    for expected in [Some(true), Some(false)] {
        reading.press(Key::Enter, Modifiers::NONE);
        rest(&mut reading);
        assert_eq!(is_open(&reading), expected);
        assert_eq!(reading.app().focus(), Some(&Id::Fold(1)));
    }
}

fn opening_a_step_moves_nothing_above_it_and_the_end_is_followed_again<D: Driver<Window>>() {
    let none = Citations::default();
    let mut transcript = written();
    let long: String = (0..60).map(|line| format!("line {line}\n")).collect();
    let step = say(&mut transcript, None, Speaker::Step, &long, &none);
    let last = say(&mut transcript, None, Speaker::Answer, "Done.", &none);
    let mut reading: D = wake(transcript);
    let top = |reading: &D| {
        let all = reading.app().places();
        let mut own = all.filter(|(id, ..)| **id == Id::Fold(step as u64));
        own.next().map(|it| it.1.top)
    };
    let sees = |reading: &D, words: &str| {
        painted(reading)
            .lines
            .iter()
            .any(|it| it.words() == words && it.rect.top < SIZE.1)
    };
    let before = top(&reading);
    change(&mut reading).asked.push(Command::Fold(step as u64));
    rest(&mut reading);
    assert_eq!(top(&reading), before);
    assert!(!sees(&reading, "Done."));
    // Nothing that arrives moves it, since its end isn't in view.
    say(
        &mut change(&mut reading).transcript,
        Some(last),
        Speaker::Answer,
        "Done, really.",
        &none,
    );
    rest(&mut reading);
    assert_eq!(top(&reading), before);
    change(&mut reading).asked.push(Command::Fold(step as u64));
    rest(&mut reading);
    let more = "Done, really.\n\n".to_owned() + &"And on.\n\n".repeat(30) + "The end.";
    say(
        &mut change(&mut reading).transcript,
        Some(last),
        Speaker::Answer,
        &more,
        &none,
    );
    rest(&mut reading);
    assert!(sees(&reading, "The end."), "it follows the end again");
}

fn what_a_person_wrote_stands_at_the_right_in_a_box_as_wide_as_it_needs<D: Driver<Window>>() {
    let none = Citations::default();
    let mut transcript = reading::transcript();
    say(&mut transcript, None, Speaker::Person, "Short.", &none);
    say(
        &mut transcript,
        None,
        Speaker::Person,
        &"A long question. ".repeat(40),
        &none,
    );
    say(&mut transcript, None, Speaker::Answer, "Yes.", &none);
    let reading: D = wake(transcript);
    let raised = shown(&reading).theme.bg.raised;
    let screen = reading.screen();
    let boxes = screen.iter().filter_map(|out| match &out.what {
        Ink::Fill(rect, color) if *color == raised => Some(*rect),
        _ => None,
    });
    let boxes: Vec<_> = boxes.collect();
    let [short, long] = boxes[..] else {
        panic!("{boxes:?}");
    };
    let left = painted(&reading).find("|Yes.").x;
    let room = short.right - left;
    assert!((short.right - long.right).abs() < 1.0);
    assert!(short.width() < 0.2 * room, "{short:?}");
    assert!(
        long.width() <= 0.85 * room + 1.0 && long.width() > 0.7 * room,
        "{long:?}"
    );
    let word = painted(&reading).find("|Short.");
    assert!(short.contains(word), "{word:?} in {short:?}");
}

/// The box is as wide as what is in it, the title too, whatever of it is in view.
fn who_wrote_it_stands_in_its_box_at_the_right<D: Driver<Window>>() {
    let none = Citations::default();
    let boxes = |text: &str| {
        let mut transcript = reading::transcript();
        let filler = "And on.\n\n".repeat(30);
        say(&mut transcript, None, Speaker::Answer, &filler, &none);
        let message = transcript.add(Speaker::Person);
        let content = Content {
            speaker: Speaker::Person,
            title: Some(&title("Call", "")),
            text: (Form::Lines, text),
            citations: &none,
        };
        transcript.set(message, &content);
        say(&mut transcript, None, Speaker::Answer, &filler, &none);
        let mut reading: D = wake(transcript);
        reading.tab(false);
        reading.press(Key::Home, Modifiers::NONE);
        rest(&mut reading);
        let raised = shown(&reading).theme.bg.raised;
        let mut seen = Vec::new();
        for _ in 0..200 {
            let screen = reading.screen();
            let found = screen.iter().find_map(|out| match &out.what {
                Ink::Fill(rect, color) if *color == raised => Some(*rect),
                _ => None,
            });
            let mut marks = reading.app().marks().iter();
            let name = marks.find_map(|mark| match mark {
                Mark::Text(it) if it.text == "Call" => Some(it.rect),
                _ => None,
            });
            seen.extend(found.map(|rect| (rect, name)));
            reading.press(Key::Down, Modifiers::NONE);
            rest(&mut reading);
        }
        seen
    };
    for text in ["I", "A longer question than its title is, by far."] {
        let seen = boxes(text);
        assert!(seen.len() > 5, "it came into view: {}", seen.len());
        assert!(
            seen.iter().any(|(_, name)| name.is_some()),
            "with its title"
        );
        let (first, _) = seen[0];
        for (rect, name) in &seen {
            let same = (rect.left - first.left).abs() + (rect.right - first.right).abs();
            assert!(same < 0.5, "{text}: {rect:?}, not {first:?}");
            if let Some(name) = name {
                assert!(name.left >= rect.left + 8.0, "{name:?} in {rect:?}");
                let side = rect.right - name.right;
                assert!((15.0..18.0).contains(&side), "{name:?} in {rect:?}");
                assert!(name.top >= rect.top && name.bottom <= rect.bottom);
            }
        }
    }
}

fn what_is_under_way_moves_and_asks_for_frames_only_in_view<D: Driver<Window>>() {
    let mut transcript = written();
    let title = Title {
        pieces: vec![
            (Tone::Name, "Assistant".to_owned()),
            (Tone::Busy, "Streaming".to_owned()),
        ],
        folds: false,
    };
    let message = transcript.add(Speaker::Answer);
    let none = Citations::default();
    let content = Content {
        speaker: Speaker::Answer,
        title: Some(&title),
        text: (Form::Markdown, ""),
        citations: &none,
    };
    transcript.set(message, &content);
    let mut reading: D = open(SIZE, transcript);
    frames(&mut reading, 60);
    let wakes = |reading: &D| {
        reading
            .wakes()
            .is_some_and(|it| it < std::time::Duration::from_secs(1))
    };
    assert!(wakes(&reading));
    let accent = shown(&reading).theme.accent.solid.parts();
    let dots = |reading: &D| {
        let screen = reading.screen().into_iter();
        let dots = screen.filter(|out| match &out.what {
            // It fades and comes back, and a faint one is read back with its color rounded.
            Ink::Fill(rect, color) => {
                let mut each = color.parts().into_iter().zip(accent).take(3);
                rect.width() < 12.0 && each.all(|(one, own)| one.abs_diff(own) < 6)
            }
            _ => false,
        });
        dots.count()
    };
    assert_eq!(dots(&reading), 1);
    change(&mut reading)
        .asked
        .push(Command::Scroll(Scroll::Start));
    frames(&mut reading, 60);
    assert!(!wakes(&reading), "what isn't seen costs nothing");
}

fn the_keys_of_a_page_move_a_conversation_and_its_end_follows<D: Driver<Window>>() {
    let mut reading: D = wake(written());
    assert_eq!(reading.app().focus(), Some(&Id::Whole));
    let first = |reading: &D| painted(reading).lines[0].words();
    let end = first(&reading);
    reading.press(Key::Home, Modifiers::NONE);
    rest(&mut reading);
    assert_eq!(first(&reading), "User");
    let start = first(&reading);
    reading.press(Key::PageDown, Modifiers::NONE);
    rest(&mut reading);
    assert_ne!(first(&reading), start);
    reading.press(Key::End, Modifiers::NONE);
    rest(&mut reading);
    assert_eq!(first(&reading), end);
    // The end stays in view as more arrives.
    let none = Citations::default();
    let more = "More.\n\n".repeat(30) + "The last of it.";
    say(
        &mut change(&mut reading).transcript,
        None,
        Speaker::Answer,
        &more,
        &none,
    );
    rest(&mut reading);
    let lines = painted(&reading).lines;
    assert!(
        lines
            .iter()
            .any(|it| it.words() == "The last of it." && it.rect.top < SIZE.1)
    );
}

fn messages_that_go_take_their_selection_and_controls_along<D: Driver<Window>>() {
    let mut reading: D = wake(written());
    let seen = painted(&reading);
    let at = seen.find("|The warehouse text");
    reading.drag(at, at.moved(60.0, 0.0));
    assert!(shown(&reading).transcript.selected().is_some());
    change(&mut reading).transcript.truncate(9);
    rest(&mut reading);
    let transcript = &shown(&reading).transcript;
    assert_eq!(transcript.selected(), None);
    assert_eq!(transcript.conversation().messages().len(), 9);
    // The one that stays last shows whole, with every control told and none of those that went.
    assert!(
        painted(&reading)
            .lines
            .iter()
            .any(|it| it.words().contains("each"))
    );
    let has = |id: Id| reading.told(|heard| heard.nodes.contains_key(&node_id(&id)));
    assert!(has(Id::Fold(6)) && !reading.app().places().any(|(id, ..)| *id == Id::Fold(9)));
    let gone = native_toolkit::App::page(reading.app()).find(&Id::Fold(9));
    assert!(gone.is_none(), "Tab would come to it");
    // Messages that come after are new ones, and not selected.
    session(&mut change(&mut reading).transcript);
    rest(&mut reading);
    assert_eq!(shown(&reading).transcript.selected(), None);
}

/// The fill behind a code span is a little wider than its letters, and no wider than the text's own room, wherever the
/// lines break (issue 101).
fn what_stands_behind_code_stays_in_its_line<D: Driver<Window>>() {
    use native_toolkit::contract::Mark;
    let text =
        "`one` then `several words of code that break over a line or two or three` and `last`";
    let mut tried = 0;
    for width in 300..340 {
        let mut transcript = reading::transcript();
        let message = transcript.add(Speaker::Answer);
        transcript.push(message, text);
        let window = open::<D>((width as f32, 400.0), transcript);
        let marks = window.app().marks();
        let ground = shown(&window).theme.bg.raised;
        let texts = marks.iter().filter_map(|mark| match mark {
            Mark::Text(text) if text.text == text.text.trim() && text.text.contains("several") => {
                Some(text)
            }
            _ => None,
        });
        let Some(room) = texts.map(|it| it.rect).next() else {
            panic!("at {width}: the words aren't painted");
        };
        for mark in marks {
            if let Mark::Fill(rect, color) = mark
                && *color == ground
            {
                tried += 1;
                assert!(
                    rect.left >= room.left - 0.5,
                    "at {width}: {rect:?} in {room:?}"
                );
                let most = room.right + shown(&window).theme.space.xs3;
                assert!(rect.right <= most, "at {width}: {rect:?} in {room:?}");
                assert!(rect.width() > 1.0, "at {width}: an empty box");
            }
        }
    }
    assert!(tried > 80, "{tried} boxes");
}

fn where_a_link_leads_is_told_before_it_is_followed<D: Driver<Window>>() {
    let mut transcript = reading::transcript();
    let none = Citations::default();
    say(
        &mut transcript,
        None,
        Speaker::Answer,
        "See [the page](https://example.com/page).",
        &none,
    );
    let mut reading: D = wake(transcript);
    let tells = |reading: &D| {
        let marks = reading.app().marks().iter();
        let mut texts = marks.filter_map(|mark| match mark {
            native_toolkit::contract::Mark::Text(text) => Some(text.text.clone()),
            _ => None,
        });
        texts.any(|text| text == "https://example.com/page")
    };
    assert!(!tells(&reading));
    let at = painted(&reading).find("the p|age");
    reading.point(at);
    frames(&mut reading, 60);
    assert!(tells(&reading));
    assert!(shown(&reading).opened.is_empty());
    reading.click(at);
    assert_eq!(shown(&reading).opened, ["https://example.com/page"]);
}

/// How long a word takes that streams into a long session: a stress test (STANDARDS C10), run in release.
mod stress {
    use super::{ANSWER, Citations, Speaker, Window, change, open, say, session};
    use native_toolkit::Budget;
    use native_toolkit::contract::Driver;
    use native_toolkit::contract::time_limit;
    use std::time::{Duration, Instant};

    #[test]
    #[ignore = "a measure, in release"]
    fn a_word_costs_the_same_in_a_session_of_200_turns_on_egui() {
        a_word_costs_the_same::<native_egui::testing::Contract<_>>();
    }

    #[test]
    #[ignore = "a measure, in release"]
    fn a_word_costs_the_same_in_a_session_of_200_turns_on_headless() {
        a_word_costs_the_same::<native_headless::Window<_>>();
    }

    /// What a frame of the interface may take of a screen's 8.3 ms at 120 Hz.
    const FRAME: Duration = Duration::from_millis(4);

    fn a_word_costs_the_same<D: Driver<Window>>() {
        let mut short = None;
        for turns in [2, 200] {
            let mut transcript = crate::reading::transcript();
            let none = Citations::default();
            for _ in 0..turns {
                session(&mut transcript);
                let last = transcript.conversation().messages().len() - 1;
                say(&mut transcript, Some(last), Speaker::Answer, ANSWER, &none);
            }
            let mut reading: D = open((900.0, 700.0), transcript);
            // Until every row is measured, a few in each frame.
            for _ in 0..5000 {
                reading.frame();
            }
            assert!(reading.is_resting());
            reading.set_budget(Budget::default());
            let last = change(&mut reading).transcript.add(Speaker::Answer);
            let mut text = String::new();
            let mut took = Vec::new();
            for word in ANSWER.repeat(2).split_inclusive(' ') {
                text.push_str(word);
                let start = Instant::now();
                say(
                    &mut change(&mut reading).transcript,
                    Some(last),
                    Speaker::Answer,
                    &text,
                    &none,
                );
                let set = start.elapsed();
                reading.frame();
                took.push(set + reading.app().took());
            }
            took.sort();
            let at = |part: usize| took[(took.len() - 1) * part / 100];
            eprintln!(
                "{turns} turns: median {:?}, 95th {:?}, most {:?}",
                at(50),
                at(95),
                at(100)
            );
            assert!(at(95) <= time_limit(FRAME), "{turns} turns: {:?}", at(95));
            // What is left that grows with a session is a walk over its rows, of a few instructions each.
            let short = *short.get_or_insert(at(50));
            assert!(at(50) <= 4 * short, "{:?} from {short:?}", at(50));
        }
    }
}
