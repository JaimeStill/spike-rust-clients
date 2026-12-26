//! A copy of an item's file in another program, as a person opens it: from the card, and over a picture or the pages of a PDF.
//! What the system says is made up here, so nothing is opened.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Shown, open_at, rest, says, start, state};
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::copy::{Answer, Handed, Step};
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::pdf::{Pdf, Size};
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{SHARE, item};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer as Read, Heard, Listen, Request, Source};
use mikoshi_state::settings::TextSize;
use native_contract::{Driver, WITHIN};
use native_core::error::Error as ServiceError;
use native_interface::{Key, Modifiers};
use native_surface::Rect;
use std::fs::File;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const SIZE: u64 = 48_228_201;
const OPEN: Id = Id::View(InView::OpenCopy);
const SAVE: Id = Id::View(InView::Save);
const CARD: Id = Id::Region(Region::Card);
const COPIED: Id = Id::Region(Region::Copied);
const SIZES: [(f32, f32); 3] = [(1280.0, 720.0), (390.0, 844.0), (320.0, 844.0)];
const BEFORE: &str = "Opens a copy in another program. Changes there don't come back to Mikoshi.";
const OPENED: &str = "Your system took the copy. Changes there don't come back to Mikoshi.";

/// The files, each by its name and its type.
const WORD: (&str, &str) = (
    "harbor-plan.docx",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
);
const PICTURE: (&str, &str) = ("harbor.png", "image/png");
const PAPER: (&str, &str) = ("bill.pdf", "application/pdf");
const LOG: (&str, &str) = ("crane-log.dat", "application/octet-stream");
const TEXT: (&str, &str) = ("keeping.md", "text/markdown");

struct Files(&'static str, &'static str);

type Window = Shown<Files>;

impl support::Service for Files {
    fn answer(&mut self, request: &Request) -> Option<Read> {
        let Request::Item(_) = request else {
            return None;
        };
        let own = item(ITEM, self.0).replace("application/pdf", self.1);
        let mut detail: ItemDetail = serde_json::from_str(&own).unwrap();
        detail.item.size = SIZE;
        Some(Read::Item(Box::new(Ok(detail))))
    }
}

fn shown(file: (&str, &str)) -> Preview {
    match file {
        PICTURE => {
            const DOT: &[u8] = &[
                0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 2, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255,
                0x2c, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 0x44, 0x0a, 0, 0x3b,
            ];
            Preview::Picture(native_picture::read(DOT).unwrap())
        }
        PAPER => {
            // It has to be some file. Nothing reads it.
            let file = File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
            Preview::Pdf(Box::new(Pdf::new(
                file,
                vec![Size::new(800.0, 1200.0).unwrap(); 9],
            )))
        }
        TEXT => Preview::Large(Kind::Markdown),
        _ => Preview::Unshown(None),
    }
}

fn opened(file: (&'static str, &'static str), size: (f32, f32), text: TextSize) -> Window {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    let mut begin = start(place, text);
    begin.downloads = Some("/downloads".into());
    let mut window = open_at(begin, Files(file.0, file.1), size);
    give(&mut window, shown(file));
    window
}

/// Its content is read.
fn give(window: &mut Window, it: Preview) {
    let mut listens = state(window).listens().into_iter();
    let content = listens.find(|it| matches!(it.source, Source::Content(..)));
    let state = &mut window.app_mut().app.feed_mut().state;
    state.hear(&content.unwrap(), Heard::Preview(it));
    rest(window);
}

/// The copies that are under way.
fn opens(window: &Window) -> Vec<Listen> {
    let listens = state(window).listens().into_iter();
    let copies = listens.filter(|it| matches!(it.source, Source::Copy(_)));
    copies.collect()
}

fn hear(window: &mut Window, heard: Heard) {
    let listen = opens(window).remove(0);
    let state = &mut window.app_mut().app.feed_mut().state;
    state.hear(&listen, heard);
    window.frame();
}

fn handed(answer: Answer, changed: &[&str]) -> Heard {
    Heard::Handed(Handed {
        answer,
        changed: changed.iter().map(Into::into).collect(),
    })
}

fn press(window: &mut Window) {
    support::go_to(window, &OPEN);
    window.click(support::whole(window, &OPEN).center());
}

/// The card, a picture and a PDF offer it, in every window and size of letters. What may not be opened says nothing of it.
#[test]
fn a_copy_is_offered_of_what_another_program_may_open_and_of_nothing_else() {
    for size in SIZES {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            for file in [WORD, PICTURE, PAPER] {
                let case = format!("{size:?}, {text:?}, {file:?}");
                let mut window = opened(file, size, text);
                support::go_to(&mut window, &OPEN);
                let told = support::words(&window, Region::Copied);
                assert_eq!(told.as_deref(), Some(BEFORE), "{case}");
                assert!(says(&window, "Open a copy"), "{case}");
                assert!(says(&window, BEFORE), "{case}");
                support::apart(&window, &case);
                support::whole(&window, &OPEN);
            }
            for file in [LOG, TEXT] {
                let window = opened(file, size, text);
                assert!(!says(&window, "Open a copy") && !says(&window, BEFORE));
            }
        }
    }
}

/// Where this system opens nothing, as a phone yet, nothing speaks of it, and the card says that a download is the way.
#[test]
fn a_system_that_opens_nothing_is_offered_none() {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    for file in [WORD, PICTURE, PAPER] {
        let mut begin = start(place.clone(), TextSize::default());
        begin.opens_copies = false;
        let mut window = open_at(begin, Files(file.0, file.1), SIZES[1]);
        give(&mut window, shown(file));
        assert!(!says(&window, "Open a copy") && !says(&window, BEFORE));
        assert!(support::is_gone(&window, &OPEN), "{file:?}");
        let command = mikoshi_state::command::Command::OpenCopy(ITEM.parse().unwrap());
        assert!(state(&window).check(&command).is_err());
        let way = says(&window, "Download it to open it in a program that reads it");
        assert_eq!(way, file == WORD);
    }
}

/// It stands beside what opens the stages, over its line of words, wherever both have room.
#[test]
fn over_a_picture_and_pages_it_is_in_the_row_of_the_stages() {
    for size in &SIZES[..2] {
        for file in [PICTURE, PAPER] {
            let window = opened(file, *size, TextSize::default());
            let of = |id: &Id| support::whole(&window, id);
            let (stages, own) = (of(&Id::View(InView::Stages)), of(&OPEN));
            assert_eq!(
                (stages.top, stages.bottom),
                (own.top, own.bottom),
                "{size:?}"
            );
            assert!(own.left > stages.right);
            let words = of(&COPIED);
            assert!(words.left == stages.left && words.top > stages.bottom);
        }
    }
}

/// From the press to the system's answer the button, the download beside it and the card stay as they are, and what is said is
/// where it was. Beneath a card's facts there is nothing else, so nothing else can move.
#[test]
fn nothing_moves_as_a_copy_is_fetched_and_handed_over() {
    for size in SIZES {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            for file in [WORD, PICTURE, PAPER] {
                let case = format!("{size:?}, {text:?}, {file:?}");
                let mut window = opened(file, size, text);
                support::go_to(&mut window, &OPEN);
                // The button's words change, and with them how wide it is. What stands under a pointer at its middle stays it.
                let places = |window: &Window| -> Vec<Rect> {
                    let own = support::extent(window, &OPEN);
                    let line = Rect::new(0.0, own.top, 0.0, own.bottom);
                    let words = Rect::sized(support::extent(window, &COPIED).corner(), 0.0, 0.0);
                    let others = [
                        &CARD,
                        &SAVE,
                        &Id::Region(Region::Pages),
                        &Id::Region(Region::Picture),
                    ];
                    let others = others.map(|id| window.app().extent(id));
                    [line, words]
                        .into_iter()
                        .chain(others.into_iter().flatten())
                        .collect()
                };
                let before = places(&window);
                let at = support::whole(&window, &OPEN).center();
                window.click(at);
                for (heard, name, more) in [
                    (
                        Step::Fetched(9_000),
                        "Stop opening",
                        "Fetching a copy: 9\u{a0}kB of 48.2\u{a0}MB.",
                    ),
                    (
                        Step::Fetched(18_100_000),
                        "Stop opening",
                        "Fetching a copy: 18.1\u{a0}MB of 48.2\u{a0}MB.",
                    ),
                    (
                        Step::Handed,
                        "Stop opening",
                        "Your system has it now, and may ask which program opens it.",
                    ),
                ] {
                    hear(&mut window, Heard::Copy(heard));
                    assert!(says(&window, name) && says(&window, more), "{case}: {more}");
                    assert_eq!(places(&window), before, "{case}: {more}");
                    assert!(
                        support::extent(&window, &OPEN).contains(at),
                        "{case}: {more}"
                    );
                }
                hear(&mut window, handed(Answer::Opened, &[]));
                assert!(
                    says(&window, "Open again") && says(&window, OPENED),
                    "{case}"
                );
                assert_eq!(places(&window), before, "{case}: taken");
                support::apart(&window, &case);
            }
        }
    }
}

/// What is said beneath a picture's facts and over the pages takes one line in a wide window.
#[test]
fn over_a_picture_and_pages_it_says_one_line_in_a_wide_window() {
    for file in [PICTURE, PAPER] {
        let window = opened(file, SIZES[0], TextSize::default());
        let words = support::extent(&window, &COPIED);
        assert!(words.height() < 24.0, "{file:?}: {words:?}");
    }
}

/// The second press of a double click neither stops the copy nor, where the system has answered by then, opens it twice. A press
/// after that does.
#[test]
fn a_double_click_opens_one_copy() {
    let mut window = opened(WORD, SIZES[0], TextSize::default());
    press(&mut window);
    let at = support::whole(&window, &OPEN).center();
    window.click(at);
    assert_eq!(opens(&window).len(), 1, "it is stopped");
    support::let_click_pass(&mut window);
    window.click(at);
    assert_eq!(opens(&window), [], "a press of its own stops it");
    assert!(says(&window, "Open a copy"));

    // Of each the button says another thing, or the same as before: "Open again" the second time that the system took it.
    for answer in [
        Answer::Opened,
        Answer::Opened,
        Answer::Dismissed,
        Answer::Dismissed,
        Answer::NoProgram,
        Answer::Failed("The portal failed.".to_owned()),
        Answer::Failed("The portal failed.".to_owned()),
    ] {
        support::let_click_pass(&mut window);
        window.click(at);
        assert_eq!(opens(&window).len(), 1, "a press of its own opens it");
        hear(&mut window, handed(answer.clone(), &[]));
        // Longer than any press is held for, and still within a double click.
        for _ in 0..WITHIN {
            window.frame();
        }
        window.click(at);
        assert_eq!(opens(&window), [], "it is opened twice after {answer:?}");
    }
}

/// By the keyboard as well a second press at once is for nothing.
#[test]
fn a_second_enter_at_once_stops_no_copy() {
    for (frames, stops) in [(1, false), (10, true)] {
        let mut window = opened(WORD, SIZES[0], TextSize::default());
        support::go_to(&mut window, &OPEN);
        window.press(Key::Enter, Modifiers::NONE);
        window.frame();
        assert_eq!(opens(&window).len(), 1);
        for _ in 0..frames {
            window.frame();
        }
        window.press(Key::Enter, Modifiers::NONE);
        assert_eq!(opens(&window).is_empty(), stops, "{frames} frames");
    }
}

/// Each says why, and what helps. A copy that the person changed before is named by where it lies.
#[test]
fn what_opened_nothing_says_why_and_what_helps() {
    for size in SIZES {
        let failed = "The portal failed.";
        for (heard, said) in [
            (
                handed(Answer::Dismissed, &[]),
                "No program was opened. Download it to open it yourself.",
            ),
            (
                handed(Answer::NoProgram, &[]),
                "No program here opens it. Download it to open it yourself.",
            ),
            (
                handed(Answer::Refused, &[]),
                "It holds something else than its name says, so it isn't opened.",
            ),
            (
                handed(Answer::Macro, &[]),
                "It holds a macro, so it isn't opened.",
            ),
            (
                handed(Answer::Failed(failed.to_owned()), &[]),
                "The portal failed. Press Open a copy to try again.",
            ),
            (
                handed(Answer::Unable("Install a portal.".to_owned()), &[]),
                "Install a portal.",
            ),
            (
                Heard::Failed(ServiceError::File("the disk is full".to_owned()).into()),
                "The disk is full.",
            ),
            (
                Heard::Failed(ServiceError::Network("the connection was lost".to_owned()).into()),
                "Press Open a copy to try again.",
            ),
            (
                handed(Answer::Opened, &["/copies/a/harbor-plan.docx", "/copies/b"]),
                "A copy that was changed before is kept: /copies/a/harbor-plan.docx",
            ),
        ] {
            let mut window = opened(WORD, size, TextSize::default());
            press(&mut window);
            hear(&mut window, heard);
            rest(&mut window);
            let told = support::words(&window, Region::Copied).unwrap();
            assert!(told.contains(said), "{size:?}: {told}");
            // Only where another try may go well by itself.
            assert_eq!(
                told.contains("Press Open a copy"),
                said.contains("Press"),
                "{told}"
            );
            support::apart(&window, said);
            assert!(says(&window, "Download"));
        }
    }
}
