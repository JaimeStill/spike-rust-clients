//! An item as a person finds it: what is said of it, and what is in it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{
    self, Answers, Service, Shown, go_to, open_at, press, rest, says, start, tab_to, text_with,
    to_the_path,
};
use mikoshi_domain::content::json::Unlaid;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::{Part, Preview, Text};
use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::{ItemDetail, Making, Origin, Provenance};
use mikoshi_fixture::answers::{ROOT, SHARE, TOUR, context, item, root};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{Focus, InDialog, InPane, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Names, Request, Source};
use mikoshi_state::settings::TextSize;
use mikoshi_state::state::Start;
use mikoshi_state::tree::RowKey;
use mikoshi_state::view::Lead;
use native_contract::{Driver, Mark, PAST, WITHIN};
use native_core::error::Error as ServiceError;
use native_frame::App;
use native_interface::aria::{Action, Role};
use native_interface::{Key, Kind as Means, Modifiers, node_id};
use native_surface::{Dialog, FileList, NoFiles, Rect, Wheel};
use std::path::PathBuf;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const SIZES: [(f32, f32); 2] = [(1280.0, 720.0), (390.0, 844.0)];
/// 2 by 1 pixels.
const DOT: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 2, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255, 0x2c, 0, 0,
    0, 0, 2, 0, 1, 0, 0, 2, 2, 0x44, 0x0a, 0, 0x3b,
];

/// One whose type is the last part of its name.
fn answer<const AT: usize>(request: &Request) -> Option<Answer> {
    let (name, media) = [
        ("notes.md", "text/markdown"),
        ("dot.gif", "image/gif"),
        ("plan.xlsx", "application/vnd.ms-excel"),
        ("film.mp4", "video/mp4"),
        ("failed.json", "application/json"),
    ][AT];
    let Request::Item(_) = request else {
        return None;
    };
    let mut own = item(ITEM, name).replace("application/pdf", media);
    if AT == 4 {
        own = own.replace("completed", "failed");
    }
    let detail: ItemDetail = serde_json::from_str(&own).unwrap();
    Some(Answer::Item(Box::new(Ok(detail))))
}

fn at(service: Answers, size: (f32, f32)) -> Shown {
    at_letters(service, size, TextSize::default())
}

fn at_letters(service: Answers, size: (f32, f32), letters: TextSize) -> Shown {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    let start = Start {
        downloads: Some("/downloads".into()),
        ..start(place, letters)
    };
    open_at(start, service, size)
}

/// The same once this is in it.
fn holding(service: Answers, size: (f32, f32), it: Heard) -> Shown {
    let mut window = at(service, size);
    hear(&mut window, it);
    window
}

fn hear(window: &mut Shown, it: Heard) {
    let listens = window.app().app.state().listens().into_iter();
    let mut listens = listens.filter(|it| matches!(it.source, Source::Content(..)));
    let content = listens.next().unwrap();
    window.app_mut().app.feed_mut().state.hear(&content, it);
    rest(window);
}

pub(crate) fn text(kind: Kind, text: &str, part: Part, note: Option<Unlaid>) -> Heard {
    let text = Text::read(kind, text.to_owned(), part, note, || true);
    Heard::Preview(Preview::Text(text.unwrap()))
}

/// The item with this in it.
pub(crate) fn of(size: (f32, f32), it: Heard) -> Shown {
    holding(answer::<0>, size, it)
}

/// Many lines, each with its number.
pub(crate) fn lines(size: (f32, f32)) -> Shown {
    let lines: String = (0..300).map(|at| format!("a line <{at}>\n\n")).collect();
    of(size, text(Kind::Markdown, &lines, Part::Whole, None))
}

fn picture() -> Heard {
    Heard::Preview(Preview::Picture(native_picture::read(DOT).unwrap()))
}

/// A line of a text that has a number in angle brackets: the text, the offset that the line starts at, and its top.
pub(crate) type Numbered = (String, usize, f32);

/// The first of those that ends beneath this height, or the last where none does.
pub(crate) fn line_at<S: Service>(window: &Shown<S>, y: f32) -> Option<Numbered> {
    let mut found: Option<((bool, f32), Numbered)> = None;
    for mark in window.app().marks() {
        let Mark::Text(text) = mark else {
            continue;
        };
        for line in text.lines.iter().filter(|_| text.text.contains('<')) {
            let (top, bottom) = (text.rect.top + line.top, text.rect.top + line.bottom);
            let off = if bottom > y {
                (false, (top - y).max(0.0))
            } else {
                (true, y - bottom)
            };
            if found.as_ref().is_none_or(|(least, _)| off < *least) {
                found = Some((off, (text.text.clone(), line.stops[0].0, top)));
            }
        }
    }
    found.map(|(_, line)| line)
}

/// Where the line has its top now that has the same letter, of the same text or of one that goes on from it.
pub(crate) fn top_of<S: Service>(window: &Shown<S>, (text, offset, _): &Numbered) -> Option<f32> {
    window.app().marks().iter().find_map(|mark| match mark {
        Mark::Text(now) if now.text.starts_with(text.trim_end()) => {
            let mut lines = now.lines.iter().rev();
            let line = lines.find(|line| line.stops[0].0 <= *offset)?;
            Some(now.rect.top + line.top)
        }
        _ => None,
    })
}

/// The same words where they are painted last, for what is said over a text is painted out of view too.
fn painted_below(window: &Shown, words: &str) -> Option<Rect> {
    let marks = window.app().marks();
    marks.iter().rev().find_map(|mark| match mark {
        Mark::Text(text) if text.text.contains(words) => Some(text.rect),
        _ => None,
    })
}

#[test]
fn an_items_details_say_its_kind_size_date_place_and_how_its_reading_stands() {
    for size in SIZES {
        let mut window = at(answer::<0>, size);
        let head = window.app().page().find(&Id::View(InView::Top));
        assert_eq!(head.unwrap().name, "notes.md");
        assert!(says(&window, "notes.md"));
        assert_eq!(support::declared(&window, Region::Fact(0)), None, "closed");
        window.app_mut().app.ask(Command::ToggleDetails);
        rest(&mut window);
        let facts: Vec<_> = (0..6)
            .map_while(|at| support::declared(&window, Region::Fact(at)))
            .collect();
        assert_eq!(facts.len(), 4, "{facts:?}");
        for (fact, words) in facts.iter().zip([
            "Kind: Markdown text",
            "Size: 745.8\u{a0}kB",
            // The day and the time of it.
            "Added: Dec 19, 2026, ",
            // Which context isn't known, since nothing answers for its path.
            "Status: Ready",
        ]) {
            assert!(fact.starts_with(words), "{fact}");
            let own = fact.split_once(": ").unwrap().1;
            assert!(says(&window, own), "{own} at {size:?}");
        }
    }
}

/// One in two contexts, of which only the name of the second can't be read.
fn placed_twice(request: &Request) -> Option<Answer> {
    let Request::Names(_, contexts, _) = request else {
        let own = item(ITEM, "notes.md").replace(SHARE, &format!(r#"{SHARE}","{TOUR}"#));
        let detail: ItemDetail = serde_json::from_str(&own).unwrap();
        let is_own = matches!(request, Request::Item(_));
        return is_own.then(|| Answer::Item(Box::new(Ok(detail))));
    };
    assert_eq!(contexts.len(), 2);
    let way = [root(), context(SHARE, ROOT, "share")];
    let way = way.iter().map(|it| serde_json::from_str(it).unwrap());
    let way: Vec<Context> = way.collect();
    Some(Answer::Names(Names {
        contexts: vec![(contexts[0], Path::try_from(way).unwrap())],
        ..Names::default()
    }))
}

#[test]
fn an_items_details_name_each_context_it_is_in() {
    let place = Location::read(&format!("/contexts/{ROOT}/items/{ITEM}"));
    let mut window = open_at(
        start(place, TextSize::default()),
        placed_twice as Answers,
        SIZES[0],
    );
    window.app_mut().app.ask(Command::ToggleDetails);
    rest(&mut window);
    let mut facts = (0..6).filter_map(|at| support::declared(&window, Region::Fact(at)));
    let said = facts.find(|it| it.starts_with("Context"));
    assert_eq!(said, Some(format!("Contexts: share, {TOUR}")));
}

#[test]
fn the_text_in_an_item_is_read_as_what_it_is_in_a_region_of_its_own() {
    for size in SIZES {
        let it = text(
            Kind::Markdown,
            "# Plan\n\nA **bold** word.",
            Part::Whole,
            None,
        );
        let window = holding(answer::<0>, size, it);
        assert!(says(&window, "Plan"));
        assert!(says(&window, "bold"));
        assert!(!says(&window, "**"), "its marks show");
        assert_eq!(support::declared(&window, Region::Standing), None);
        let is_answer = window.told(|heard| {
            let mut nodes = heard.nodes.values();
            nodes.any(|it| it.role == Role::Article || it.label.as_deref() == Some("Answer"))
        });
        assert!(!is_answer, "nobody said it");
        let it = text(Kind::Json, "{\n  \"a\": 1\n}", Part::Whole, None);
        let window = holding(answer::<4>, size, it);
        assert!(says(&window, "\"a\": 1"));
    }
}

/// An analysis, which links to the context that it was made in.
fn analysis(request: &Request) -> Option<Answer> {
    let Some(Answer::Item(detail)) = answer::<4>(request) else {
        return None;
    };
    let mut detail = detail.unwrap();
    detail.origin = Provenance::Known(Box::new(Origin {
        context: SHARE.parse().unwrap(),
        session: ITEM.parse().unwrap(),
        model: "a model".to_owned(),
        citations: Vec::new(),
        making: Making::Extraction {
            instruction: "Find it.".to_owned(),
            schema: "{}".to_owned(),
        },
    }));
    Some(Answer::Item(Box::new(Ok(detail))))
}

#[test]
fn a_text_stands_in_one_box_and_scrolls_with_what_is_over_it_and_under_it() {
    let lines: Vec<_> = (0..300).map(|line| format!("  \"{line}\": 1")).collect();
    let long = format!("{{\n{}\n}}", lines.join(",\n"));
    for size in SIZES {
        let it = text(Kind::Json, &long, Part::Whole, None);
        let mut window = holding(analysis, size, it);
        let first = text_with(&window, "\"0\": 1").unwrap().rect;
        let heads = |window: &Shown| {
            [
                text_with(window, "\"4\": 1").map(|it| it.rect),
                text_with(window, "\"6\": 1").map(|it| it.rect),
            ]
            .map(|it| it.unwrap().top)
        };
        let before = heads(&window);
        let boxed = window.app().marks().iter();
        let around = boxed.filter(|mark| match mark {
            Mark::Edge(at, ..) => at.top < first.top && at.bottom > size.1 && at.left < first.left,
            _ => false,
        });
        assert_eq!(around.count(), 1, "{size:?}");
        window.point(first.center());
        window.frame();
        window.wheel(Wheel {
            points: -20.0,
            ..Wheel::default()
        });
        rest(&mut window);
        for (now, before) in heads(&window).into_iter().zip(before) {
            assert!(
                (now - before + 20.0).abs() < 0.1,
                "{now}, not {before} less 20"
            );
        }

        // Its end is reached by the keyboard, and so is what follows it, and what stands over it again.
        let content = Id::Region(Region::Conversation);
        tab_to(&mut window, &content);
        press(&mut window, Key::End);
        let last = text_with(&window, "\"299\": 1").unwrap().rect;
        let link = support::whole(&window, &Id::View(InView::Origin(Lead::Context)));
        let whole = window.app().whole(&Id::View(InView::Origin(Lead::Context)));
        assert!(link.top > last.bottom && whole.is_some(), "{link:?}");
        let shows = |window: &Shown, words| {
            text_with(window, words)
                .map(|it| it.rect)
                .is_some_and(|it| it.top > 60.0 && it.bottom <= size.1)
        };
        assert!(!shows(&window, "\"4\": 1"), "{size:?}");
        window.wheel(Wheel {
            points: 100_000.0,
            ..Wheel::default()
        });
        rest(&mut window);
        assert!(shows(&window, "\"4\": 1"), "{size:?}");
        tab_to(&mut window, &Id::View(InView::Origin(Lead::Context)));
        assert!(shows(&window, "\"299\": 1"), "{size:?}");
    }
}

#[test]
fn what_shows_of_a_text_that_isn_t_whole_says_so_over_it() {
    let it = text(Kind::Text, "the start\n", Part::Beginning, None);
    let window = holding(answer::<0>, SIZES[0], it);
    let said = support::declared(&window, Region::Standing).unwrap();
    assert!(said.starts_with("Only the beginning shows. "), "{said}");
    assert!(said.contains("745.8\u{a0}kB"), "{said}");
    let over = text_with(&window, "Only the beginning shows.")
        .unwrap()
        .rect;
    assert!(
        over.bottom
            <= text_with(&window, "the start")
                .map(|it| it.rect)
                .unwrap()
                .top
    );

    let it = text(
        Kind::Text,
        "{oops",
        Part::Whole,
        Some(Unlaid::Invalid("line 1".to_owned())),
    );
    let window = holding(answer::<4>, SIZES[0], it);
    let said = support::declared(&window, Region::Standing).unwrap();
    assert_eq!(said, "Invalid JSON, shown as text. It isn't JSON: line 1.");
    assert!(says(&window, "{oops"));
}

fn standing(window: &Shown) -> String {
    support::declared(window, Region::Standing).unwrap()
}

/// Who reads to the end of a beginning finds there what is said over it, and the button, and reads on at the same letters.
#[test]
fn the_end_of_a_beginning_says_so_and_offers_the_rest_there_too() {
    let lines = |count: usize| {
        (0..count)
            .map(|at| format!("line {at}\n\n"))
            .collect::<String>()
    };
    let below = Id::View(InView::FetchBelow);
    for size in SIZES {
        let beginning = |part| text(Kind::Markdown, &lines(200), part, None);
        let to_its_end = |window: &mut Shown| {
            let at = support::whole(window, &Id::Region(Region::Conversation)).center();
            window.point(at);
            window.wheel(Wheel {
                points: -90_000.0,
                ..Wheel::default()
            });
            rest(window);
        };
        let mut window = holding(answer::<0>, size, beginning(Part::Beginning));
        to_its_end(&mut window);
        let last = text_with(&window, "line 199").unwrap().rect;
        let said = painted_below(&window, "Only the beginning shows.").unwrap();
        let name = window.app().page().find(&below).unwrap().name;
        assert_eq!(name, "Show all of it (745.8\u{a0}kB)");
        let button = painted_below(&window, &name).unwrap();
        assert!(last.bottom <= said.top && said.bottom <= button.top);
        assert!(button.bottom <= size.1, "it is in view");
        assert_eq!(
            support::declared(&window, Region::Below),
            Some(standing(&window))
        );
        window.click(button.center());
        rest(&mut window);
        let name = window.app().page().find(&below).unwrap().name;
        assert_eq!(name, "Stop reading");
        let before = text_with(&window, "line 199").unwrap().rect;
        let all = text(Kind::Markdown, &lines(900), Part::Whole, None);
        hear(&mut window, all);
        let after = text_with(&window, "line 199").unwrap().rect;
        assert!((after.top - before.top).abs() < 1.0, "{before:?} {after:?}");
        assert_eq!(window.app().page().find(&below), None);
        assert_eq!(support::declared(&window, Region::Below), None);

        let mut window = holding(answer::<0>, size, beginning(Part::TooLong));
        to_its_end(&mut window);
        let said = painted_below(&window, "Only the beginning shows.").unwrap();
        assert!(said.top > 0.0 && said.bottom <= size.1);
        assert_eq!(window.app().page().find(&below), None);
    }
}

/// A shape that a text has: what it's called, how it is read, and each of its parts.
type Shape<'a> = (&'a str, Kind, &'a dyn Fn(usize) -> String);

/// Who asks for the rest at the end of a beginning reads on where they were, in each shape a text has, however much of it is
/// in view then: the line that stood highest, or where none did, the last, stays to the pixel.
#[test]
fn the_rest_that_is_asked_for_at_the_end_leaves_the_reader_where_they_are() {
    let each = |line: &dyn Fn(usize) -> String, count| (0..count).map(line).collect::<String>();
    let shapes: [Shape<'_>; 6] = [
        ("lines", Kind::Text, &|at| format!("<{at}> a line\n")),
        ("JSON", Kind::Json, &|at| {
            let start = if at == 0 { "[\n  " } else { ",\n  " };
            format!("{start}\"<{at}>\"")
        }),
        ("words", Kind::Markdown, &|at| {
            format!("<{at}> and more words ")
        }),
        ("paragraphs", Kind::Markdown, &|at| {
            format!("<{at}> {}\n\n", "some words ".repeat(at % 30))
        }),
        ("code", Kind::Markdown, &|at| {
            let fence = if at == 0 { "```\n" } else { "" };
            format!("{fence}<{at}> code\n")
        }),
        ("table", Kind::Markdown, &|at| {
            let head = if at == 0 { "|a|b|\n|-|-|\n" } else { "" };
            // Farther on a column is wider, so the cells before it wrap where they didn't.
            let long = "and more ".repeat(if at > 100 { 12 } else { 3 });
            format!(
                "{head}|<{at}> {}|<b{at}> {long}|\n",
                "some words ".repeat(at % 7)
            )
        }),
    ];
    let (mut seen, mut lost) = ([0; 2], Vec::new());
    for (what, kind, line_of) in shapes {
        for (width, letters) in [
            (1280.0, TextSize::default()),
            (390.0, TextSize::default()),
            (390.0, TextSize::Largest),
        ] {
            // The last line, and how far above the words under the text it is, for where none of it is in view.
            let mut last = None;
            // In one that is higher all of it would show at once, and there is nothing to scroll.
            let heights = match letters {
                TextSize::Largest => [844.0, 720.0, 600.0, 480.0],
                _ => [600.0, 480.0, 420.0, 330.0],
            };
            for height in heights {
                let size = (width, height);
                let beginning = text(kind, &each(line_of, 77), Part::Beginning, None);
                let mut window = at_letters(answer::<0>, size, letters);
                hear(&mut window, beginning);
                let below = Id::View(InView::FetchBelow);
                // As Tab goes there.
                window.ask(Action::Focus, node_id(&below));
                rest(&mut window);
                let view = support::whole(&window, &Id::Region(Region::Listed));
                let said = painted_below(&window, "Only the beginning shows.").unwrap();
                let (own, gap) = last.get_or_insert_with(|| {
                    let line = line_at(&window, said.top).unwrap();
                    let gap = said.top - line.2;
                    (line, gap)
                });
                let is_in_view = said.top - *gap > view.top;
                seen[usize::from(is_in_view)] += 1;
                let line = if is_in_view {
                    line_at(&window, view.top).unwrap()
                } else {
                    (own.0.clone(), own.1, said.top - *gap)
                };
                window.press(Key::Enter, Modifiers::NONE);
                let end = if kind == Kind::Json { "\n]" } else { "" };
                let all = each(line_of, 160) + end;
                let all = text(kind, &all, Part::Whole, None);
                hear(&mut window, all);
                rest(&mut window);
                assert_eq!(window.app().page().find(&below), None);
                // What is out of view isn't painted, so it is looked for where it has come into view, by the keys that move
                // the text, 60 points each.
                let lines = if is_in_view {
                    0.0
                } else {
                    ((view.top - line.2) / 60.0).ceil()
                };
                for _ in 0..lines as usize {
                    press(&mut window, Key::Up);
                }
                let up = lines * 60.0;
                let moved = support::whole(&window, &Id::Region(Region::Listed)).top - view.top;
                let now = top_of(&window, &line).map(|top| top - up - moved);
                if now.is_none_or(|now| (now - line.2).abs() > 1.5) {
                    lost.push(format!(
                        "{what} at {size:?}, {letters:?}: {line:?} is at {now:?} now, the view at {view:?}"
                    ));
                }
            }
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
    assert!(
        seen.iter().all(|count| *count > 0),
        "with and without some of it in view: {seen:?}"
    );
}

/// What a double click starts, its second press doesn't stop. A press after that does.
#[test]
fn a_double_click_on_the_button_reads_all_of_a_text() {
    let beginning = text(Kind::Markdown, "a\n", Part::Beginning, None);
    let mut window = holding(answer::<0>, SIZES[0], beginning);
    let fetch = Id::View(InView::Fetch);
    let name = |window: &Shown| window.app().page().find(&fetch).unwrap().name;
    let at = support::whole(&window, &fetch).center();
    window.click(at);
    assert_eq!(name(&window), "Stop reading");
    window.click(at);
    assert_eq!(name(&window), "Stop reading");
    support::let_click_pass(&mut window);
    window.click(at);
    assert!(name(&window).starts_with("Show all of it"));
}

/// Whether the button would stop it. On a phone it has no word.
fn is_saving(window: &Shown) -> bool {
    let button = window.app().page().find(&Id::View(InView::Save));
    button.is_some_and(|it| it.name == "Stop saving")
}

/// The button that stops a save stands where the one that began it did, so a second click there is a double one's for a
/// moment, and stops nothing. Once that is over a click is one of its own.
#[test]
fn a_click_stops_a_save_once_it_is_no_double_click() {
    for size in SIZES {
        for (frames, stops) in [(0, false), (WITHIN, false), (PAST, true)] {
            let mut window = holding(answer::<0>, size, Heard::Preview(Preview::Unshown(None)));
            let at = support::whole(&window, &Id::View(InView::Save)).center();
            window.click(at);
            assert!(is_saving(&window));
            for _ in 0..frames {
                window.frame();
            }
            window.click(at);
            assert_eq!(is_saving(&window), !stops);
            assert_eq!(says(&window, "Stopped saving notes.md."), stops);
        }
    }
}

/// A small file is saved before the second press of a double click, which saves it no second time.
#[test]
fn a_double_click_saves_a_small_file_once() {
    let mut window = holding(
        answer::<0>,
        SIZES[0],
        Heard::Preview(Preview::Unshown(None)),
    );
    let at = support::whole(&window, &Id::View(InView::Save)).center();
    let saves = |window: &Shown| {
        let listens = window.app().app.state().listens().into_iter();
        listens
            .filter(|it| matches!(it.source, Source::Save(..)))
            .count()
    };
    for _ in 0..2 {
        window.click(at);
        assert_eq!(saves(&window), 1, "a press of its own saves it");
        let mut listens = window.app().app.state().listens().into_iter();
        let save = listens.find(|it| matches!(it.source, Source::Save(..)));
        let state = &mut window.app_mut().app.feed_mut().state;
        state.hear(&save.unwrap(), Heard::Saved("/downloads/notes.md".into()));
        for _ in 0..WITHIN {
            window.frame();
        }
        window.click(at);
        assert_eq!(saves(&window), 0, "it is saved twice");
        support::let_click_pass(&mut window);
    }
}

/// An item in a client whose system names no folder for downloads.
fn without_downloads(size: (f32, f32)) -> Shown {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    let start = start(place, TextSize::default());
    let mut window = open_at(start, answer::<0> as Answers, size);
    hear(&mut window, Heard::Preview(Preview::Unshown(None)));
    window
}

/// Where the content is on its way to now.
fn saves_to(window: &Shown) -> Vec<PathBuf> {
    let listens = window.app().app.state().listens().into_iter();
    let to = listens.filter_map(|it| match it.source {
        Source::Save(_, to) => Some(to),
        _ => None,
    });
    to.collect()
}

fn a_place() -> PathBuf {
    std::env::temp_dir().join("mine.md")
}

/// Where the system names no folder for downloads, its own dialog asks for a place, by the item's name, and the download goes
/// there. While it is open no second one opens.
#[test]
fn where_no_folder_is_known_the_person_chooses_a_place() {
    let mut window = without_downloads(SIZES[0]);
    let save = Id::View(InView::Save);
    support::go_to(&mut window, &save);
    press(&mut window, Key::Enter);
    assert_eq!(
        window.picks(),
        [Some(Dialog::place("Save the file", "notes.md"))]
    );
    assert_eq!(saves_to(&window), Vec::<PathBuf>::new());
    press(&mut window, Key::Enter);
    assert_eq!(window.picks(), []);
    assert!(says(&window, "is open already"));

    // The upload dialog, which came and went meanwhile, asked for no files, so the one for a place stands.
    press(&mut window, Key::Char('u'));
    assert!(window.app().app.state().dialog().is_some());
    press(&mut window, Key::Escape);
    assert!(window.app().app.state().dialog().is_none());
    assert_eq!(window.picks(), []);

    window.answer(0, FileList::new([Ok(a_place())]));
    rest(&mut window);
    assert_eq!(saves_to(&window), [a_place()]);
    let name = support::heard(&window, &save).unwrap().label.unwrap();
    assert!(name.contains("Stop saving"), "{name}");
}

/// The upload dialog may come and go within the very frame that asks for a place. The dialog for the place stands, one for files
/// that is asked for in that frame says so, and later ones open and close as ever.
#[test]
fn a_place_asked_for_as_the_upload_dialog_goes_stands_and_stops_no_later_close() {
    let mut window = without_downloads(SIZES[0]);
    // Each as its button has it, and no frame between them.
    let ask = |window: &mut Shown, at: Focus| {
        let control = window.app().app.state().control(&at).unwrap();
        let Means::Button(Ok(command)) = control.kind else {
            panic!("{control:?}");
        };
        window.app_mut().app.ask(command);
    };
    ask(&mut window, Focus::View(InView::Save));
    for command in [
        Command::Begin(Task::Upload),
        Command::Close,
        Command::Begin(Task::Upload),
    ] {
        window.app_mut().app.ask(command);
    }
    ask(&mut window, Focus::Dialog(InDialog::Choose));
    rest(&mut window);
    let own = Dialog::place("Save the file", "notes.md");
    assert_eq!(window.picks(), [Some(own)]);
    assert!(says(&window, "is open already"));
    window.answer(0, FileList::new([Ok(a_place())]));
    rest(&mut window);
    assert_eq!(saves_to(&window), [a_place()]);

    let choose = Id::Dialog(InDialog::Choose);
    support::go_to(&mut window, &choose);
    press(&mut window, Key::Enter);
    let files = Dialog::files("Choose files to upload");
    assert_eq!(window.picks(), [Some(files)]);
    window.app_mut().app.ask(Command::Close);
    rest(&mut window);
    assert_eq!(window.picks(), [None], "it goes with its dialog");
}

/// Whoever takes the ask for a place back leaves nothing behind, and nothing is told.
#[test]
fn a_place_that_is_taken_back_saves_nothing_and_holds_nothing_up() {
    let mut window = without_downloads(SIZES[0]);
    support::go_to(&mut window, &Id::View(InView::Save));
    press(&mut window, Key::Enter);
    let _ = window.picks();
    window.answer(0, Err(NoFiles::TakenBack));
    rest(&mut window);
    assert!(!says(&window, "wasn't saved"));
    assert_eq!(saves_to(&window), Vec::<PathBuf>::new());
    press(&mut window, Key::Enter);
    assert_eq!(window.picks().len(), 1);
}

/// The dialog for a place stays open while the item is read again. Refused, or gone, nothing is saved of it, and the person is
/// told which file that was. Where the service was only away, the save goes on.
#[test]
fn a_place_that_comes_once_the_item_is_refused_or_gone_saves_nothing_and_says_so() {
    fn refused(request: &Request, status: u16) -> Option<Answer> {
        let problem = format!(r#"{{"title":"No","status":{status},"detail":"no"}}"#);
        let refused = ServiceError::Refused(serde_json::from_str(&problem).unwrap());
        let is_item = matches!(request, Request::Item(_));
        is_item.then(|| request.failed(Error::Service(refused)))
    }
    let cases: [(Answers, bool); 4] = [
        (|it| refused(it, 401), false),
        (|it| refused(it, 403), false),
        (|it| refused(it, 404), false),
        (|it| refused(it, 503), true),
    ];
    for (at, (service, is_saved)) in cases.into_iter().enumerate() {
        let mut window = without_downloads(SIZES[0]);
        support::go_to(&mut window, &Id::View(InView::Save));
        press(&mut window, Key::Enter);
        assert_eq!(window.picks().len(), 1, "case {at}");
        window.app_mut().app.feed_mut().answer = service;
        window.app_mut().app.ask(Command::Reload);
        rest(&mut window);
        window.answer(0, FileList::new([Ok(a_place())]));
        rest(&mut window);
        let places = is_saved.then(a_place).into_iter().collect::<Vec<_>>();
        assert_eq!(saves_to(&window), places, "case {at}");
        let said = "notes.md wasn't saved: it can't be read any more.";
        assert_eq!(says(&window, said), !is_saved, "case {at}");
    }
}

/// Dismissed, or where there is no dialog, or it fails, nothing is saved, and the person is told so and why. They may ask again.
#[test]
fn a_file_that_gets_no_place_is_not_saved_and_says_so() {
    let cases = [
        (
            NoFiles::Cancelled,
            "notes.md wasn't saved: no place was chosen.",
        ),
        (
            NoFiles::NoPicker("Install a portal".to_owned()),
            "This system names no folder for downloads, and has no dialog to choose a place in. Install a portal.",
        ),
        (
            NoFiles::Failed("the desktop's portal failed".to_owned()),
            "notes.md wasn't saved: the desktop's portal failed.",
        ),
        (NoFiles::Empty, "notes.md wasn't saved: no place came."),
    ];
    let mut window = without_downloads(SIZES[1]);
    support::go_to(&mut window, &Id::View(InView::Save));
    for (ask, (why, said)) in cases.into_iter().enumerate() {
        press(&mut window, Key::Enter);
        assert_eq!(window.picks().len(), 1, "it asks anew before {why:?}");
        window.answer(ask, Err(why));
        rest(&mut window);
        assert!(says(&window, said), "{said}");
        assert_eq!(saves_to(&window), Vec::<PathBuf>::new());
        support::let_turn(&mut window);
    }
}

/// The same by the keyboard, for a much shorter time: nobody means to stop at once what they have just asked for. In it a
/// second Enter is for nothing.
#[test]
fn a_second_enter_at_once_stops_nothing_that_the_first_began() {
    let whole = || Heard::Preview(Preview::Unshown(None));
    let part = || text(Kind::Markdown, "a\n", Part::Beginning, None);
    let cases = [
        (InView::Save, "Stop saving"),
        (InView::Fetch, "Stop reading"),
    ];
    for (own, name) in cases {
        for (frames, stops) in [(1, false), (10, true)] {
            let it = if own == InView::Save { whole() } else { part() };
            let mut window = holding(answer::<0>, SIZES[0], it);
            support::go_to(&mut window, &Id::View(own.clone()));
            window.key(Key::Enter, Modifiers::NONE, true);
            window.key(Key::Enter, Modifiers::NONE, false);
            window.frame();
            assert!(says(&window, name), "{name}");
            for _ in 0..frames {
                window.frame();
            }
            window.press(Key::Enter, Modifiers::NONE);
            assert_eq!(says(&window, name), !stops, "{name}, {frames} frames");
        }
    }
}

/// By the keyboard, and with what is said and offered at each step in the tree and on the screen.
#[test]
fn all_of_a_text_is_asked_for_stopped_and_asked_for_again_over_its_beginning() {
    let lines = |count: usize| {
        (0..count)
            .map(|at| format!("line {at}\n\n"))
            .collect::<String>()
    };
    let fetch = Id::View(InView::Fetch);
    for size in SIZES {
        let beginning = text(Kind::Markdown, &lines(200), Part::Beginning, None);
        let mut window = holding(answer::<0>, size, beginning);
        let name = |window: &Shown| {
            let name = window.app().page().find(&fetch).map(|it| it.name);
            if let Some(name) = &name {
                assert!(says(window, name), "{name} at {size:?}");
                assert!(window.app().whole(&fetch).is_some(), "{size:?}: it is cut");
            }
            name
        };
        assert_eq!(
            standing(&window),
            "Only the beginning shows. The file has 745.8\u{a0}kB."
        );
        assert_eq!(name(&window).unwrap(), "Show all of it (745.8\u{a0}kB)");
        // A tool comes to it as a person does: after what is said, and before the text.
        let content = Id::Region(Region::Conversation);
        let own = [&Id::Region(Region::Standing), &fetch, &content].map(node_id);
        let stand = window.told(|heard| {
            let mut each = heard.nodes.values();
            let around = each.find(|it| it.children.contains(&own[1])).unwrap();
            own.map(|own| around.children.iter().position(|it| *it == own).unwrap())
        });
        assert!(stand.is_sorted(), "{stand:?}");
        go_to(&mut window, &fetch);
        support::let_turn(&mut window);
        press(&mut window, Key::Enter);

        assert_eq!(
            standing(&window),
            "Reading all of it. The file has 745.8\u{a0}kB."
        );
        // The screen says each step, and a tool only the quarters, since it reads out each change.
        let mut heard = Vec::new();
        for read in (0..=70).map(|step| step * 10_000) {
            hear(&mut window, Heard::Read(read));
            heard.push(standing(&window));
        }
        heard.dedup();
        let of = |what| format!("Reading all of it. {what}");
        let quarters = [
            "The file has 745.8\u{a0}kB.",
            "A quarter of 745.8\u{a0}kB is here.",
            "Half of 745.8\u{a0}kB is here.",
            "Three quarters of 745.8\u{a0}kB are here.",
        ];
        assert_eq!(heard, quarters.map(of));
        let exact = "700\u{a0}kB of 745.8\u{a0}kB.";
        assert!(says(&window, exact));
        assert!(says(&window, "line 0"), "its beginning stays");
        assert_eq!(name(&window).unwrap(), "Stop reading");
        assert_eq!(window.app().focus(), Some(&fetch), "the same button");
        support::let_turn(&mut window);
        press(&mut window, Key::Enter);

        assert_eq!(
            standing(&window),
            "Only the beginning shows. The file has 745.8\u{a0}kB."
        );
        support::let_turn(&mut window);
        press(&mut window, Key::Enter);
        let lost = ServiceError::Network("it was lost".to_owned()).into();
        hear(&mut window, Heard::Failed(lost));
        let said = support::declared(&window, Region::Failure).unwrap();
        assert!(said.starts_with("Couldn't read all of it. "), "{said}");
        support::shows(&window, &Id::Region(Region::Failure));
        assert!(says(&window, "line 0"));
        support::let_turn(&mut window);
        press(&mut window, Key::Enter);

        let own = Heard::Read(u64::MAX);
        hear(&mut window, own);
        assert!(standing(&window).ends_with("are here, and are made ready to show."));
        // What a person reads stays where it is when all of it comes.
        let at = support::whole(&window, &Id::Region(Region::Conversation)).center();
        window.point(at);
        window.wheel(Wheel {
            points: -900.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let before = read(&window);
        assert!(before.len() > 5 && before.iter().all(|(line, _)| line != "line 0"));
        hear(
            &mut window,
            text(Kind::Markdown, &lines(900), Part::Whole, None),
        );
        let after = read(&window);
        for ((line, was), (now, at)) in before.iter().zip(&after) {
            assert!(
                line == now && (at.top - was.top).abs() < 1.0,
                "{line} {now}"
            );
        }
        let content = Id::Region(Region::Conversation);
        assert_eq!(window.app().focus(), Some(&content), "what they asked for");
        assert_eq!(
            (support::declared(&window, Region::Standing), name(&window)),
            (None, None)
        );
    }
}

#[test]
fn a_text_too_long_or_too_heavy_says_why_and_offers_the_download() {
    for (part, why) in [
        (Part::TooLong, "at most 33.6\u{a0}MB show here"),
        (
            Part::TooHeavy,
            "would take more memory than a text may here",
        ),
    ] {
        for size in SIZES {
            let window = holding(answer::<0>, size, text(Kind::Text, "a line", part, None));
            let said = standing(&window);
            assert!(said.starts_with("Only the beginning shows. "), "{said}");
            assert!(said.contains(why) && said.contains("download it"), "{said}");
            let page = window.app().page();
            assert!(page.find(&Id::View(InView::Fetch)).is_none());
            assert!(page.find(&Id::View(InView::Save)).is_some());
        }
    }
    let mut likely = text(Kind::Text, "a line", Part::Beginning, None);
    if let Heard::Preview(Preview::Text(text)) = &mut likely {
        text.may_be_heavy = true;
    }
    let window = holding(answer::<0>, SIZES[1], likely);
    assert!(standing(&window).contains("All of it may take more memory"));
    let page = window.app().page();
    assert!(page.find(&Id::View(InView::Fetch)).is_some());
    let grown = text(Kind::Text, "[1]", Part::Whole, Some(Unlaid::TooLong));
    let window = holding(answer::<4>, SIZES[0], grown);
    assert!(standing(&window).starts_with("JSON, shown as it was sent. "));
    let grown = text(Kind::Json, "[1]", Part::Whole, Some(Unlaid::TooLong));
    let window = holding(answer::<4>, SIZES[0], grown);
    assert!(standing(&window).starts_with("JSON, laid out only where it begins. "));
}

#[test]
fn a_picture_shows_no_larger_than_it_is_and_no_wider_than_there_is_room() {
    for size in SIZES {
        let window = holding(answer::<1>, size, picture());
        let id = Id::Region(Region::Picture);
        let own = window.app().page().find(&id).unwrap();
        assert_eq!(
            (own.name.as_ref(), own.role),
            ("dot.gif", Some(Role::Image))
        );
        let at = support::whole(&window, &id);
        assert_eq!((at.width(), at.height()), (2.0, 1.0));
        let marks = window.app().marks();
        let drawn = marks.iter().any(|it| matches!(it, Mark::Picture(..)));
        assert!(drawn, "{size:?}");
    }
}

/// The same picture on a canvas of 3,000 by 1,500.
fn wide() -> native_picture::Picture {
    let mut wide = DOT.to_vec();
    wide[6..10].copy_from_slice(&[0xb8, 0x0b, 0xdc, 0x05]);
    native_picture::read(&wide).unwrap()
}

#[test]
fn a_picture_wider_than_the_window_is_as_wide_as_there_is_room() {
    let picture = wide();
    assert_eq!(picture.size(), (3000, 1500));
    for size in SIZES {
        let it = Heard::Preview(Preview::Picture(picture.clone()));
        let window = holding(answer::<1>, size, it);
        let at = support::extent(&window, &Id::Region(Region::Picture));
        let drawn = window.app().marks().iter().find_map(|mark| match mark {
            Mark::Picture(at, _) => Some(*at),
            _ => None,
        });
        let drawn = drawn.unwrap();
        assert!(drawn.left >= 0.0 && drawn.right <= size.0, "{drawn:?}");
        assert!(drawn.width() > 0.6 * size.0, "{drawn:?}");
        assert!(
            (drawn.width() - 2.0 * drawn.height()).abs() < 2.0,
            "{drawn:?}"
        );
        assert!((at.left, at.width()) == (drawn.left, drawn.width()));
    }
}

#[test]
fn what_went_wrong_with_the_content_is_told_as_a_trouble_and_can_be_tried_again() {
    let window = {
        let error = Error::Service(ServiceError::Timeout);
        holding(answer::<0>, SIZES[0], Heard::Failed(error))
    };
    let said = support::declared(&window, Region::Failure).unwrap();
    assert!(said.starts_with("Couldn't load this artifact. "), "{said}");
    assert_eq!(support::declared(&window, Region::Standing), None);
    assert!(support::whole(&window, &Id::View(InView::Fetch)).height() > 0.0);
}

#[test]
fn the_download_and_a_long_text_are_reached_by_the_keyboard() {
    let long = "a line of it\n\n".repeat(400);
    let it = text(Kind::Markdown, &long, Part::Whole, None);
    let mut window = holding(answer::<0>, SIZES[1], it);
    let mut met = Vec::new();
    for _ in 0..40 {
        window.tab(false);
        rest(&mut window);
        met.extend(window.app().focus().cloned());
    }
    assert!(met.contains(&Id::View(InView::Save)), "{met:?}");
    let save = support::whole(&window, &Id::View(InView::Save));
    window.click(save.center());
    rest(&mut window);
    let state = window.app().app.state();
    let saves = state
        .listens()
        .into_iter()
        .filter(|it| matches!(&it.source, Source::Save(_, to) if to.ends_with("notes.md")));
    assert_eq!(saves.count(), 1);
}

#[test]
fn a_download_says_how_far_it_is_and_how_it_ended_where_it_was_asked_for() {
    for size in SIZES {
        for shows_text in [true, false] {
            let it = if shows_text {
                text(Kind::Markdown, "a line", Part::Whole, None)
            } else {
                Heard::Preview(Preview::Unshown(None))
            };
            let mut window = holding(answer::<0>, size, it);
            assert_eq!(support::declared(&window, Region::Saved), None);
            for (heard, said) in [
                (
                    Heard::Saved("/home/me/Downloads/notes.md".into()),
                    "Saved notes.md in Downloads.",
                ),
                (
                    Heard::Failed(Error::Service(ServiceError::Timeout)),
                    "notes.md wasn't saved. ",
                ),
            ] {
                let save = Id::View(InView::Save);
                support::let_click_pass(&mut window);
                window.click(support::whole(&window, &save).center());
                rest(&mut window);
                let listens = window.app().app.state().listens().into_iter();
                let mut listens = listens.filter(|it| matches!(it.source, Source::Save(..)));
                let saving = listens.next().unwrap();
                let mut hear = |it| {
                    window.app_mut().app.feed_mut().state.hear(&saving, it);
                    rest(&mut window);
                    let said = support::declared(&window, Region::Saved).unwrap();
                    // It is under what was pressed, and in the window.
                    let (at, by) = (
                        text_with(&window, &said).unwrap().rect,
                        support::whole(&window, &save),
                    );
                    assert!((0.0..12.0).contains(&(at.top - by.bottom)), "{at:?} {by:?}");
                    assert!(at.right <= size.0 && at.bottom <= size.1, "{at:?}");
                    said
                };
                let going = hear(Heard::Read(1500));
                assert!(going.starts_with("Saving: 1.5\u{a0}kB of "), "{going}");
                let ended = hear(heard);
                assert!(ended.starts_with(said), "{ended}");
            }
            // Two clicks in one place would be a double one, whose second stops nothing.
            support::let_click_pass(&mut window);
            window.click(support::whole(&window, &Id::View(InView::Save)).center());
            support::let_turn(&mut window);
            press(&mut window, Key::Enter);
            let stopped = support::declared(&window, Region::Saved);
            assert_eq!(stopped.as_deref(), Some("Stopped saving notes.md."));
            assert!(says(&window, "Stopped saving notes.md."));
        }
    }
}

#[test]
fn an_item_that_cant_be_read_offers_to_try_again_beneath_why() {
    let window = at(
        |request| Some(request.failed(Error::Service(ServiceError::Timeout))),
        SIZES[1],
    );
    let why = text_with(&window, "Couldn't load this artifact.")
        .unwrap()
        .rect;
    let again = support::whole(&window, &Id::View(InView::Reload));
    assert!(again.top >= why.bottom, "{why:?} {again:?}");
}

/// Where the service is away for a while, why stands with what was read, and neither moves as it is tried again. Where the
/// item is refused, all that was read of it goes, and what can be done with that.
#[test]
fn an_item_that_can_t_be_read_again_says_why_beside_what_was_read_until_it_is_refused() {
    /// Who answers for it, what is in it, where that shows, and whether that is a card.
    type Case = (Answers, fn() -> Heard, Id, bool);
    // Of the item alone, or a banner would say so over the page too.
    let away: Answers = |request| {
        let is_item = matches!(request, Request::Item(_));
        is_item.then(|| request.failed(Error::Service(ServiceError::Timeout)))
    };
    let refused: Answers = |request| {
        let problem = r#"{"title":"Forbidden","status":403,"detail":"not yours"}"#;
        let problem = serde_json::from_str(problem).unwrap();
        let refused = ServiceError::Refused(problem);
        Some(request.failed(Error::Service(refused)))
    };
    let (save, again) = (Id::View(InView::Save), Id::View(InView::Reload));
    let (failure, listed) = (Id::Region(Region::Failure), Id::Region(Region::Listed));
    let shown = || text(Kind::Markdown, "what it says", Part::Whole, None);
    let unshown = || Heard::Preview(Preview::Unshown(None));
    let kinds: [Case; 3] = [
        (answer::<0>, shown, Id::Region(Region::Conversation), false),
        (answer::<1>, picture, Id::Region(Region::Picture), false),
        (answer::<2>, unshown, Id::Region(Region::Card), true),
    ];
    for size in SIZES {
        for (service, content, place, is_card) in &kinds {
            let case = format!("{size:?}, {place:?}");
            let mut window = holding(*service, size, content());
            let before = support::extent(&window, place);
            window.app_mut().app.feed_mut().answer = away;
            window.app_mut().app.ask(Command::Reload);
            rest(&mut window);
            let said = support::declared(&window, Region::Failure).unwrap();
            assert!(
                said.starts_with("Couldn't load this artifact again. "),
                "{case}: {said}"
            );
            assert_eq!(support::declared(&window, Region::Standing), None, "{case}");
            let why = support::extent(&window, &failure);
            let button = support::extent(&window, &again);
            let now = support::extent(&window, place);
            assert!(why.height() > 0.0 && button.top >= why.bottom, "{case}");
            if *is_card {
                assert_eq!(now, before, "{case}: it is said beneath the card");
                assert!(why.top >= now.bottom, "{case}");
            } else {
                assert!(now.top >= button.bottom, "{case}: {now:?} {button:?}");
            }
            assert!(support::extent(&window, &save).height() > 0.0, "{case}");
            assert!(
                says(&window, "Couldn't load this artifact again."),
                "{case}: aloud"
            );

            // Another try, which is under way for a while, and then fails too.
            go_to(&mut window, &again);
            window.app_mut().app.feed_mut().answer = support::silent;
            press(&mut window, Key::Enter);
            for (service, tries) in [(support::silent as Answers, true), (away, false)] {
                window.app_mut().app.feed_mut().answer = service;
                rest(&mut window);
                assert_eq!(window.app().focus(), Some(&again), "{case}");
                support::tries_again(&window, &again, "Try again", tries);
                let whole = support::extent(&window, &listed);
                assert!(whole.height() > 0.0, "{case}");
                let height = |id| support::extent(&window, id).height();
                assert_eq!(height(&failure), why.height());
                let now_again = support::extent(&window, &again);
                assert_eq!(
                    (now_again.left, now_again.width(), now_again.height()),
                    (button.left, button.width(), button.height()),
                    "{case}: it stays as large"
                );
                let gap =
                    support::extent(&window, place).top - support::extent(&window, &again).top;
                assert_eq!(gap, now.top - button.top, "{case}: nothing moved");
            }

            window.app_mut().app.feed_mut().answer = refused;
            press(&mut window, Key::Enter);
            rest(&mut window);
            let said = support::declared(&window, Region::Failure).unwrap();
            assert!(
                said.starts_with("Couldn't load this artifact. "),
                "{case}: {said}"
            );
            let page = window.app().page();
            for id in [&save, place] {
                assert!(page.find(id).is_none(), "{case}: {id:?} stays");
            }
            assert!(page.find(&again).is_some(), "{case}");
        }
    }
}

#[test]
fn a_text_that_has_the_keyboard_comes_into_view_in_a_low_window() {
    let long = "a line of it\n\n".repeat(400);
    let it = text(Kind::Markdown, &long, Part::Whole, None);
    let mut window = holding(answer::<0>, (390.0, 180.0), it);
    let content = Id::Region(Region::Conversation);
    let before = window.app().places().find(|(id, ..)| **id == content);
    assert!(
        before.is_none_or(|(_, at, _)| at.height() < 60.0),
        "it is in view already"
    );
    window.tab(true);
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&content));
    let at = support::whole(&window, &content);
    assert!(at.height() > 60.0, "{at:?}");
}

/// Presses Download, scrolls it out of view, and lets the download fail for a reason of several lines. What a person reads by
/// then stays where it is, or moves by no more than those lines.
#[test]
fn a_download_that_ends_leaves_a_person_where_they_have_scrolled() {
    for size in SIZES {
        let long = "a line of it\n\n".repeat(400);
        let it = text(Kind::Markdown, &long, Part::Whole, None);
        let mut window = holding(answer::<0>, size, it);
        let save = Id::View(InView::Save);
        window.click(support::whole(&window, &save).center());
        rest(&mut window);
        let listens = window.app().app.state().listens().into_iter();
        let mut listens = listens.filter(|it| matches!(it.source, Source::Save(..)));
        let saving = listens.next().unwrap();
        let content = Id::Region(Region::Conversation);
        window.point(support::whole(&window, &content).center());
        window.frame();
        for _ in 0..5 {
            window.wheel(Wheel {
                points: -400.0,
                ..Wheel::default()
            });
            rest(&mut window);
        }
        let lines = |window: &Shown| -> Vec<Rect> {
            let marks = window.app().marks().iter();
            let lines = marks.filter_map(|mark| match mark {
                Mark::Text(text) if text.text == "a line of it" => Some(text.rect),
                _ => None,
            });
            lines.collect()
        };
        let before = lines(&window);
        assert!(before.len() > 5, "{size:?}");
        assert!(!says(&window, "Download notes.md"));
        let why = Error::Service(ServiceError::Network("a reason ".repeat(40)));
        let state = &mut window.app_mut().app.feed_mut().state;
        state.hear(&saving, Heard::Failed(why));
        rest(&mut window);
        assert!(
            support::declared(&window, Region::Saved)
                .unwrap()
                .contains("wasn't saved")
        );
        // What is told takes its room from the end of them that is nearest.
        let after = lines(&window);
        let is_there = |it: &Rect| before.contains(it);
        assert!(
            after.len() > 5 && after.iter().all(is_there),
            "{size:?}: {after:?} of {before:?}"
        );
        // What has the focus stands over what scrolls, so it is in view all along.
        assert_eq!(window.app().focus(), Some(&save));
        support::whole(&window, &save);
    }
}

/// What is said over a picture as its download fails takes several lines more.
#[test]
fn a_picture_that_is_looked_at_stays_as_what_is_over_it_grows() {
    for size in [(1280.0, 420.0), (390.0, 340.0)] {
        let it = Heard::Preview(Preview::Picture(wide()));
        let mut window = holding(answer::<1>, size, it);
        go_to(&mut window, &Id::View(InView::Save));
        press(&mut window, Key::Enter);
        let listens = window.app().app.state().listens().into_iter();
        let mut listens = listens.filter(|it| matches!(it.source, Source::Save(..)));
        let saving = listens.next().unwrap();
        let view = support::shows(&window, &Id::Region(Region::Listed));
        window.point(view.center());
        window.wheel(Wheel {
            points: -2000.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let place = |window: &Shown| support::extent(window, &Id::Region(Region::Picture)).top;
        let before = place(&window);
        assert!(before < view.bottom, "{size:?}: it is looked at");
        let why = Error::Service(ServiceError::Network("a reason ".repeat(40)));
        let state = &mut window.app_mut().app.feed_mut().state;
        state.hear(&saving, Heard::Failed(why));
        window.frame();
        let now = place(&window);
        assert!((now - before).abs() <= 1.0, "{size:?}: {before} to {now}");
    }
}

/// The link beneath what is said of the download has the focus, and why that failed comes to stand over it, on several lines.
#[test]
fn a_link_that_shows_stays_in_view_as_what_is_over_it_grows_and_one_scrolled_away_stays_away() {
    for goes_away in [false, true] {
        let it = Heard::Preview(Preview::Unshown(None));
        let mut window = holding(analysis, (390.0, 520.0), it);
        go_to(&mut window, &Id::View(InView::Save));
        press(&mut window, Key::Enter);
        let listens = window.app().app.state().listens().into_iter();
        let mut listens = listens.filter(|it| matches!(it.source, Source::Save(..)));
        let saving = listens.next().unwrap();
        let link = Id::View(InView::Origin(Lead::Context));
        go_to(&mut window, &link);
        let list = support::whole(&window, &Id::Region(Region::Listed));
        let is_shown = |window: &Shown| window.app().whole(&link).is_some();
        assert!(is_shown(&window));
        if goes_away {
            window.point(list.center());
            window.frame();
            window.wheel(Wheel {
                points: 2000.0,
                ..Wheel::default()
            });
            rest(&mut window);
            assert!(!is_shown(&window), "it isn't scrolled away");
        }
        let name = text_with(&window, "failed.json").map(|it| it.rect);
        let why = Error::Service(ServiceError::Network("a reason ".repeat(20)));
        let state = &mut window.app_mut().app.feed_mut().state;
        state.hear(&saving, Heard::Failed(why));
        rest(&mut window);
        let said = support::declared(&window, Region::Saved).unwrap();
        assert!(said.contains("wasn't saved"), "{said}");
        assert_eq!(window.app().focus(), Some(&link));
        assert_eq!(
            is_shown(&window),
            !goes_away,
            "{:?}",
            support::whole(&window, &link)
        );
        if goes_away {
            assert_eq!(
                text_with(&window, "failed.json").map(|it| it.rect),
                name,
                "nothing moves"
            );
        }
    }
}

/// Every line of the text that shows, each with where it is.
fn read(window: &Shown) -> Vec<(String, Rect)> {
    let marks = window.app().marks().iter();
    let lines = marks.filter_map(|mark| match mark {
        Mark::Text(text) if text.text.starts_with("line ") => Some((text.text.clone(), text.rect)),
        _ => None,
    });
    lines.collect()
}

/// A person who has scrolled down a text looks at something else and comes back: the search, a dialog, the notices, the side
/// pane that they close, or the drawer.
#[test]
fn a_person_who_comes_back_from_what_opens_over_a_text_finds_their_place() {
    let long: Vec<_> = (0..200).map(|at| format!("line {at}\n\n")).collect();
    for size in SIZES {
        for clicks in [false, true] {
            for keys in [
                [Key::Char('/'), Key::Escape],
                [Key::Char('s'), Key::Escape],
                [Key::Char('n'), Key::Escape],
                [Key::Char('?'), Key::Escape],
                // The pane at the side closes and opens; the drawer opens, and closes as a dialog does.
                [
                    Key::Char('c'),
                    if size.0 > 700.0 {
                        Key::Char('c')
                    } else {
                        Key::Escape
                    },
                ],
            ] {
                let it = text(Kind::Markdown, &long.concat(), Part::Whole, None);
                let mut window = holding(answer::<0>, size, it);
                let content = support::whole(&window, &Id::Region(Region::Conversation));
                if clicks {
                    window.click(content.center());
                } else {
                    // Where a person arrives.
                    to_the_path(&mut window);
                }
                rest(&mut window);
                window.point(content.center());
                window.frame();
                window.wheel(Wheel {
                    points: -2000.0,
                    ..Wheel::default()
                });
                rest(&mut window);
                let before = read(&window);
                let focus = window.app().focus().cloned();
                let from = if clicks {
                    Id::Region(Region::Conversation)
                } else {
                    Id::View(InView::Top)
                };
                assert_eq!(focus, Some(from));
                assert!(before.iter().all(|(line, _)| line != "line 0") && before.len() > 5);
                for key in keys {
                    press(&mut window, key);
                }
                let case = format!("{keys:?} at {size:?}, clicked: {clicks}");
                assert_eq!(read(&window), before, "{case}");
                assert_eq!(window.app().focus().cloned(), focus, "{case}");
            }
        }
    }
}

/// A person who scrolled down a text and left it by the side pane's tree, which has the focus since, comes back to where they
/// were, also after they have been at something else in the view meanwhile.
#[test]
fn a_text_left_by_the_tree_comes_back_where_it_was_scrolled() {
    let long: Vec<_> = (0..200).map(|at| format!("line {at}\n\n")).collect();
    let it = text(Kind::Markdown, &long.concat(), Part::Whole, None);
    let mut window = holding(answer::<0>, SIZES[0], it);
    window.point(support::whole(&window, &Id::Region(Region::Conversation)).center());
    window.frame();
    window.wheel(Wheel {
        points: -2000.0,
        ..Wheel::default()
    });
    rest(&mut window);
    let before = read(&window);
    assert!(before.iter().all(|(line, _)| line != "line 0") && before.len() > 5);
    let root = Id::Pane(InPane::Row(RowKey::Context(ContextId::ROOT)));
    window.click(support::whole(&window, &root).center());
    rest(&mut window);
    assert_eq!(window.app().app.state().location(), Location::HOME);
    window.ask(Action::Focus, node_id(&Id::View(InView::Context)));
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&Id::View(InView::Context)));
    window.travel(true, true);
    rest(&mut window);
    assert_ne!(window.app().app.state().location(), Location::HOME);
    assert_eq!(read(&window), before);
    assert_eq!(window.app().focus(), Some(&Id::View(InView::Top)));
}

/// Notices with nothing in them take no focus, so it stays in the text, which hears Escape for its selection. The list closes
/// first and the selection stays, as in a browser; with nothing open, Escape lets go of it.
#[test]
fn escape_closes_the_notices_over_a_text_before_it_lets_go_of_what_is_selected() {
    let content = Id::Region(Region::Conversation);
    for size in SIZES {
        for selects in [false, true] {
            let it = text(Kind::Markdown, "some words", Part::Whole, None);
            let mut window = holding(answer::<0>, size, it);
            window.click(support::whole(&window, &content).center());
            rest(&mut window);
            if selects {
                window.select_all();
                rest(&mut window);
            }
            press(&mut window, Key::Char('n'));
            assert!(window.app().app.state().shows_notices());
            assert_eq!(window.app().focus(), Some(&content));
            let selected = |window: &Shown| window.app().app.transcript().selected();
            for (presses, is_selected) in [(1, selects), (2, false)] {
                press(&mut window, Key::Escape);
                let case = format!("{size:?}, selected: {selects}, press {presses}");
                assert!(!window.app().app.state().shows_notices(), "{case}");
                assert_eq!(selected(&window).is_some(), is_selected, "{case}");
            }
        }
    }
}

/// What stops a download, or the reading of a text, starts it again once that has failed.
#[test]
fn a_press_on_what_stops_something_starts_nothing() {
    let is_of = |id: &InView, it: &Source| match id {
        InView::Save => matches!(it, Source::Save(..)),
        _ => matches!(it, Source::Content(..)),
    };
    for id in [InView::Save, InView::Fetch] {
        let control = Id::View(id.clone());
        let open = || {
            let it = text(Kind::Markdown, "a\n", Part::Beginning, None);
            let mut window = holding(answer::<0>, SIZES[0], it);
            go_to(&mut window, &control);
            press(&mut window, Key::Enter);
            window
        };
        let fail = |window: &mut Shown| {
            let mut listens = support::state(window).listens().into_iter();
            let own = listens.find(|it| is_of(&id, &it.source)).unwrap();
            let lost = Heard::Failed(Error::Service(ServiceError::Timeout));
            window.app_mut().app.feed_mut().state.hear(&own, lost);
        };
        let name = |window: &mut Shown| {
            let own = window.app().page().find(&control).unwrap().name;
            own.as_str().to_owned()
        };
        support::a_press_is_for_what_it_did(open, &control, fail, name);
    }
}
