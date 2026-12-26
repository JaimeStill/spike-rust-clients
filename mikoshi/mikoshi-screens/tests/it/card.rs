//! An item that this client can't show, as a person finds it: the card that says what it is and hands it over, and what
//! Mikoshi made of it beneath.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Shown, focus_on, go_to, open_at, press, rest, says, start, state};
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::pdf::PageError;
use mikoshi_domain::items::{IngestState, ItemDetail};
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_domain::search::{Match, Matches, Semantic};
use mikoshi_fixture::answers::{SHARE, item};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::Command;
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Found, Heard, Request, Source};
use mikoshi_state::settings::TextSize;
use native_contract::{Driver, Mark};
use native_frame::App;
use native_interface::Key;
use native_interface::aria::Role;
use native_surface::{Point, Rect, Wheel};

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const SIZES: [(f32, f32); 2] = [(1280.0, 720.0), (390.0, 844.0)];
const WORD: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const SAVE: Id = Id::View(InView::Save);
const STAGES: Id = Id::View(InView::Stages);
const RETRY: Id = Id::View(InView::Retry);
const CARD: Id = Id::Region(Region::Card);

/// A service with one file, which a search finds in these parts of its text.
struct Files {
    name: &'static str,
    media: &'static str,
    ingest: IngestState,
    parts: Vec<&'static str>,
}

type Window = Shown<Files>;

impl support::Service for Files {
    fn answer(&mut self, request: &Request) -> Option<Answer> {
        match request {
            Request::Item(_) => {
                let own = item(ITEM, self.name).replace("application/pdf", self.media);
                let mut detail: ItemDetail = serde_json::from_str(&own).unwrap();
                detail.item.ingest = self.ingest.clone();
                Some(Answer::Item(Box::new(Ok(detail))))
            }
            Request::Search(search) => {
                let found = self.parts.iter().enumerate();
                let found: Vec<_> = found.map(|(at, part)| part_at(at, part)).collect();
                Some(Answer::Search(Ok(Found {
                    query: search.query.clone(),
                    matches: Matches {
                        total: found.len(),
                        found,
                        unreadable: Vec::new(),
                    },
                    semantic: Semantic::Ran,
                })))
            }
            _ => None,
        }
    }
}

/// The passage at this place of the one file.
fn part_at(at: usize, snippet: &str) -> Match {
    Match {
        item: ITEM.parse().unwrap(),
        name: Some("harbor-plan.docx".to_owned()),
        text_sha256: format!("{at:064x}").parse().unwrap(),
        snippet: snippet.to_owned(),
        // The third is of no file's own words.
        source: match at {
            2 => SourceKind::Metadata,
            _ => SourceKind::Output,
        },
    }
}

fn row(at: usize) -> Id {
    let own = part_at(at, "");
    Id::View(InView::Match(own.text_sha256, own.item))
}

fn word() -> Files {
    Files {
        name: "harbor-plan.docx",
        media: WORD,
        ingest: IngestState::Completed,
        parts: vec![
            "A loaded barge needs 3.2 m of water",
            "the depth at the quay",
        ],
    }
}

fn open(files: Files, place: &str, size: (f32, f32), text: TextSize) -> Window {
    let place = Location::read(&format!("/contexts/{SHARE}/{place}"));
    let mut start = start(place, text);
    start.downloads = Some("/downloads".into());
    open_at(start, files, size)
}

fn give(window: &mut Window, what: Preview) {
    let listens = state(window).listens().into_iter();
    let mut listens = listens.filter(|it| matches!(it.source, Source::Content(..)));
    let content = listens.next().unwrap();
    let state = &mut window.app_mut().app.feed_mut().state;
    state.hear(&content, Heard::Preview(what));
    rest(window);
}

/// The file, opened by its own address.
fn holding(files: Files, what: Preview, size: (f32, f32), text: TextSize) -> Window {
    let mut window = open(files, &format!("items/{ITEM}"), size, text);
    give(&mut window, what);
    window
}

/// The file, opened from this match of a search for this.
fn led(files: Files, query: &str, at: usize, size: (f32, f32), text: TextSize) -> Window {
    let mut window = open(files, &format!("search?q={query}"), size, text);
    go_to(&mut window, &row(at));
    press(&mut window, Key::Enter);
    give(&mut window, Preview::Unshown(None));
    window
}

fn largest() -> TextSize {
    *TextSize::ALL.last().unwrap()
}

fn passage(window: &Window) -> Option<String> {
    support::declared(window, Region::Passage)
}

/// How many words are marked.
fn marked(window: &Window) -> usize {
    let mark = window.app().app.theme().mark;
    let marks = window.app().marks().iter();
    let marks = marks.filter(|it| matches!(it, Mark::Fill(_, color) if *color == mark));
    marks.count()
}

#[test]
fn each_file_that_can_t_show_says_what_it_is_and_is_handed_over() {
    let why = |it: &str| Preview::Unshown(Some(it.to_owned()));
    let locked = PageError::Locked.to_string();
    let cases = [
        (
            "plan.docx",
            WORD,
            Preview::Unshown(None),
            "Word documents don\u{2019}t show in Mikoshi",
            "Download it to open it in a program that reads it, such as LibreOffice or Word.",
        ),
        (
            "all.zip",
            "application/zip",
            Preview::Unshown(None),
            "ZIP archives don\u{2019}t show in Mikoshi",
            "Download it to open it in a program that reads it.",
        ),
        (
            "crane.dat",
            "application/octet-stream",
            Preview::Unshown(None),
            "Files of this kind don\u{2019}t show in Mikoshi",
            "Download it if you know what opens it.",
        ),
        (
            "night.mp4",
            "video/mp4",
            Preview::NotYet(Kind::Video),
            "Videos don\u{2019}t play in Mikoshi",
            "Download it to open it in a program that plays it.",
        ),
        (
            "tape.xyz",
            "audio/x-odd",
            Preview::NotYet(Kind::Audio),
            "Recordings don\u{2019}t play in Mikoshi",
            "Download it to open it in a program that plays it.",
        ),
        (
            "bill.pdf",
            "application/pdf",
            why(&locked),
            "This PDF can\u{2019}t be shown",
            "It is locked, as by a password. Download it to open it in another program.",
        ),
        (
            "quay.heic",
            "image/heic",
            why("it is no PNG, JPEG, GIF, or WebP"),
            "This picture can\u{2019}t be shown",
            "It is no PNG, JPEG, GIF, or WebP. Download it to open it in another program.",
        ),
    ];
    for size in SIZES {
        for (name, media, what, heading, more) in cases.clone() {
            let files = Files {
                name,
                media,
                ..word()
            };
            let window = holding(files, what, size, TextSize::default());
            let page = window.app().page();
            let role = |region| {
                let own = page.find(&Id::Region(region)).unwrap();
                (own.name.to_string(), own.role)
            };
            assert_eq!(role(Region::Card), (heading.to_owned(), Some(Role::Group)));
            let head = role(Region::CardHead);
            assert_eq!(head, (heading.to_owned(), Some(Role::Heading)));
            let said = role(Region::CardMore);
            assert_eq!(said, (more.to_owned(), Some(Role::Text)));
            assert!(says(&window, heading) && says(&window, more), "{name}");
            assert_eq!(page.find(&SAVE).unwrap().name, format!("Download {name}"));
            let save = support::whole(&window, &SAVE);
            let filled = window.app().app.theme().primary.solid;
            let mut fills = window.app().marks().iter();
            let is_it =
                |it: &Mark| matches!(it, Mark::Fill(at, ink) if *at == save && *ink == filled);
            assert!(fills.any(is_it), "{name}: Download isn't filled");
            assert!(says(&window, "Download"));
            // Each line stands in the middle of the card, as its button does, whose icon stands before its word.
            let middle = support::extent(&window, &CARD).center().x;
            for words in [heading, more] {
                let own = support::text_with(&window, words).unwrap().rect;
                assert!((own.center().x - middle).abs() < 1.0, "{name}: {own:?}");
            }
            let word = support::painted(&window, "Download").unwrap();
            let room = word.left - save.left;
            assert!(room > save.right - word.right + 10.0, "{name}: no icon");
            // It says nothing twice, and promises nothing that isn't there.
            let offers = support::painted(&window, "Open a copy").is_some();
            assert_eq!(
                offers,
                !["crane.dat", "tape.xyz", "all.zip"].contains(&name),
                "{name}"
            );
            assert_eq!(support::declared(&window, Region::Standing), None);
            for word in ["Play", "yet", "Changes to a copy"] {
                let shown = support::texts(&window).any(|it| it.text.contains(word));
                assert!(!shown, "{name}: {word}");
            }
            support::apart(&window, name);
        }
    }
}

/// The page's order, and where each stands: every one beneath those before it.
#[test]
fn what_mikoshi_read_stands_beneath_the_card_in_its_order() {
    for size in SIZES {
        for text in [TextSize::default(), largest()] {
            let files = Files {
                ingest: IngestState::Failed,
                ..word()
            };
            let mut window = led(files, "barge", 0, (size.0, 3000.0), text);
            // They stand open by themselves where Retry is offered.
            go_to(&mut window, &RETRY);
            let order = [
                Region::Fact(4),
                Region::Card,
                Region::CardHead,
                Region::CardMore,
            ]
            .map(Id::Region)
            .into_iter()
            .chain([SAVE])
            .chain(
                [
                    Region::FoundBy,
                    Region::AsRead,
                    Region::Passage,
                    Region::Unwhole,
                ]
                .map(Id::Region),
            )
            .chain([STAGES, RETRY, Id::Region(Region::Stages)]);
            let order: Vec<_> = order.collect();
            let ids = window.app().page().ids();
            let ids: Vec<_> = ids.iter().map(|(_, id)| id.clone()).collect();
            let own: Vec<_> = ids.iter().filter(|id| order.contains(id)).collect();
            assert_eq!(own, order.iter().collect::<Vec<_>>());
            let places = order.iter().map(|id| support::whole(&window, id));
            let places: Vec<Rect> = places.collect();
            // The two buttons share a row, and what is in the card stands in it.
            let tops: Vec<f32> = places.iter().map(|it| it.top).collect();
            assert!(tops.is_sorted(), "{size:?}, {text:?}: {tops:?}");
            let card = places[1];
            assert!(places[2..5].iter().all(|it| it.bottom < card.bottom));
            assert!(places[5].top > card.bottom, "{places:?}");
            support::apart(&window, &format!("{size:?}, {text:?}"));
        }
    }
}

/// In a low window the view may scroll as they open, by no more than keeps what was pressed whole, and all moves alike.
#[test]
fn opening_the_stages_moves_nothing_over_them() {
    for size in [SIZES[0], SIZES[1], (390.0, 420.0)] {
        for text in [TextSize::default(), largest()] {
            let mut window = led(word(), "barge", 0, size, text);
            go_to(&mut window, &STAGES);
            let mut before = Vec::new();
            for turn in 0..3 {
                let regions = [Region::Card, Region::Passage].map(Id::Region);
                let shown = regions
                    .iter()
                    .filter(|id| !support::is_away(&window, id))
                    .map(|id| support::extent(&window, id));
                let mut now: Vec<Rect> = shown.collect();
                now.push(support::whole(&window, &STAGES));
                if turn > 0 {
                    let moved = |(now, before): (&Rect, &Rect)| now.top - before.top;
                    let moved: Vec<f32> = now.iter().zip(&before).map(moved).collect();
                    let is_alike = moved.iter().all(|it| (it - moved[0]).abs() < 0.1);
                    assert!(is_alike, "{size:?}, {text:?}: {moved:?}");
                    let most = if size.1 < 500.0 { 10.0 } else { 0.1 };
                    assert!(moved[0].abs() < most, "{size:?}, {text:?}: {moved:?}");
                }
                before = now;
                press(&mut window, Key::Enter);
                let has_stages = support::declared(&window, Region::Stages).is_some();
                assert_eq!(has_stages, turn % 2 == 0);
            }
        }
    }
}

/// Each match of the same file leads to its own passage, by the keyboard or a click, and after Back and Forward.
#[test]
fn the_passage_is_that_of_the_match_that_was_pressed() {
    for size in SIZES {
        let mut window = led(word(), "barge", 0, size, TextSize::default());
        let first = Some("A loaded barge needs 3.2 m of water".to_owned());
        assert_eq!(passage(&window), first);
        let head = support::declared(&window, Region::FoundBy).unwrap();
        assert_eq!(head, "Found by your search for \u{201c}barge\u{201d}");
        let role = window.app().page().find(&Id::Region(Region::Passage));
        assert_eq!(role.unwrap().role, Some(Role::Blockquote));
        assert_eq!(marked(&window), 1);
        let run = |window: &mut Window, command| {
            let feed = window.app_mut().app.feed_mut();
            feed.state.run(command).unwrap();
            rest(window);
        };
        run(&mut window, Command::Back);
        window.click(support::whole(&window, &row(1)).center());
        rest(&mut window);
        give(&mut window, Preview::Unshown(None));
        let second = Some("the depth at the quay".to_owned());
        assert_eq!(passage(&window), second);
        assert_eq!(marked(&window), 0, "found by its meaning");
        run(&mut window, Command::Back);
        // Where the focus goes there meanwhile is no matter.
        go_to(&mut window, &row(0));
        run(&mut window, Command::Forward);
        if passage(&window).is_none() {
            give(&mut window, Preview::Unshown(None));
        }
        assert_eq!(passage(&window), second);
    }
}

/// What is said over the passage claims no more than its source holds.
#[test]
fn a_passage_says_whose_words_it_is() {
    for (at, said) in [
        (0, "As Mikoshi read it in this file."),
        (2, "From what Mikoshi keeps about this file."),
    ] {
        let mut files = word();
        files.parts.push("file name: harbor-plan.docx size: 11 kB");
        let window = led(files, "harbor", at, SIZES[1], TextSize::default());
        let told = support::declared(&window, Region::AsRead);
        assert_eq!(told.as_deref(), Some(said));
        assert!(says(&window, said));
    }
}

/// Only of a kind that its media type doesn't tell is anything read before the card comes, and that puts the button for the
/// stages beneath it. One that is being pressed then stays under the pointer, and opens them; a click where it was does
/// nothing; and the focus goes with it.
#[test]
fn a_press_as_the_card_comes_does_what_it_was_for_or_nothing() {
    let each = SIZES.map(|size| [TextSize::default(), largest()].map(|text| (size, text)));
    for (size, text) in each.into_iter().flatten() {
        let reading = || {
            let strange = Files {
                media: "application/octet-stream",
                ..word()
            };
            let place = format!("items/{ITEM}");
            let mut window = open(strange, &place, size, text);
            // The largest text has more over it than the window is high.
            window.point(Point::new(size.0 / 2.0, size.1 * 0.75));
            window.frame();
            window.wheel(Wheel {
                points: -2000.0,
                ..Wheel::default()
            });
            rest(&mut window);
            window
        };
        let has_stages = |window: &Window| support::declared(window, Region::Stages).is_some();
        let come = |window: &mut Window| give(window, Preview::Unshown(None));

        let mut window = reading();
        let before = support::whole(&window, &STAGES);
        let at = before.center();
        window.point(at);
        window.button(at, false, true);
        window.frame();
        come(&mut window);
        assert_eq!(
            support::whole(&window, &STAGES),
            before,
            "{size:?}, {text:?}"
        );
        window.button(at, false, false);
        rest(&mut window);
        assert!(has_stages(&window), "{size:?}, {text:?}");

        let mut window = reading();
        come(&mut window);
        assert!(support::extent(&window, &STAGES).top > before.bottom);
        window.click(at);
        rest(&mut window);
        assert!(!has_stages(&window), "{size:?}, {text:?}");
        let mut listens = state(&window).listens().into_iter();
        assert!(!listens.any(|it| matches!(it.source, Source::Save(..))));

        let mut window = reading();
        go_to(&mut window, &STAGES);
        come(&mut window);
        press(&mut window, Key::Enter);
        assert!(has_stages(&window), "{size:?}, {text:?}");
    }
}

#[test]
fn a_file_that_no_search_led_to_has_no_passage() {
    let window = holding(
        word(),
        Preview::Unshown(None),
        SIZES[0],
        TextSize::default(),
    );
    for region in [Region::FoundBy, Region::AsRead, Region::Passage] {
        assert_eq!(support::declared(&window, region), None);
    }
}

#[test]
fn a_reading_that_isn_t_whole_says_what_a_search_may_miss() {
    for (ingest, said) in [
        (IngestState::Completed, None),
        (
            IngestState::Pending,
            Some("Mikoshi hasn\u{2019}t begun to read this file."),
        ),
        (
            IngestState::Running,
            Some("Mikoshi is still reading this file. A search finds all of it once that is done."),
        ),
        (
            IngestState::Failed,
            Some(
                "Mikoshi couldn\u{2019}t read all of this file, so a search may miss what is in it.",
            ),
        ),
        (
            IngestState::Incomplete,
            Some("Mikoshi read only part of this file, so a search may miss some of it."),
        ),
        (
            IngestState::Cancelled,
            Some("The reading of this file was stopped, so a search may miss what is in it."),
        ),
    ] {
        let files = Files { ingest, ..word() };
        let window = holding(files, Preview::Unshown(None), SIZES[1], TextSize::default());
        let told = support::declared(&window, Region::Unwhole);
        assert_eq!(told.as_deref(), said);
        assert!(said.is_none_or(|said| says(&window, said)));
    }
}

/// By the keyboard alone, with the longest of names and the largest text, in a low window.
#[test]
fn the_card_is_used_by_the_keyboard_whatever_the_room() {
    let name =
        "Lagervereinbarungen-und-Zusatzvereinbarungen-f\u{fc}r-Gefahrgut-im-Nordhafen-1900.docx";
    for size in [
        (1280.0, 720.0),
        (390.0, 844.0),
        (390.0, 420.0),
        (320.0, 844.0),
    ] {
        for text in [TextSize::default(), largest()] {
            let files = Files {
                name,
                ingest: IngestState::Failed,
                ..word()
            };
            let mut window = led(files, "barge", 0, size, text);
            for id in [SAVE, STAGES, RETRY] {
                support::tab_to(&mut window, &id);
                support::in_view(&window, &id);
            }
            go_to(&mut window, &SAVE);
            press(&mut window, Key::Enter);
            let saves = state(&window).listens();
            let saves = saves
                .iter()
                .filter(|it| matches!(it.source, Source::Save(..)));
            assert_eq!(saves.count(), 1);
            focus_on(&mut window, &SAVE);
            let save = support::extent(&window, &SAVE);
            assert!(says(&window, "Stop saving"));
            let said = support::extent(&window, &Id::Region(Region::Saved));
            assert!(said.top >= save.bottom, "{said:?}");
            let card = support::extent(&window, &CARD);
            assert!(card.left >= 0.0 && card.right <= size.0, "{card:?}");
            let own = [Region::CardHead, Region::CardMore, Region::Saved].map(Id::Region);
            let shown = own
                .iter()
                .chain([&SAVE])
                .filter(|id| !support::is_away(&window, id));
            for id in shown {
                let at = support::extent(&window, id);
                let is_in = at.left > card.left && at.right < card.right;
                assert!(is_in, "{size:?}, {text:?}: {id:?} at {at:?} in {card:?}");
            }
            support::apart(&window, &format!("{size:?}, {text:?}"));
        }
    }
}
