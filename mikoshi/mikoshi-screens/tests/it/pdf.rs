//! A PDF in an item: that its pages are drawn for the place they show at, that a person stays at the page they read, and what
//! is said where one can't be shown.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Answers, Shown, go_to, open_at, press, rest, says, start, state};
use mikoshi_domain::content::pdf::{Drawn, KEPT, PageError, Pdf, Size};
use mikoshi_domain::content::{Preview, kind::Kind};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{DIGEST, SHARE, item};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::focus::{InHeader, InPane, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source};
use mikoshi_state::settings::TextSize;
use mikoshi_state::state::Start;
use mikoshi_state::tree::RowKey;
use native_contract::{Driver, Mark, shows_whole};
use native_frame::App as _;
use native_interface::aria::Role;
use native_interface::{Key, Modifiers};
use native_surface::{Point, Rect, Wheel};
use std::cell::RefCell;
use std::fs::File;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const SIZES: [(f32, f32); 2] = [(1280.0, 720.0), (390.0, 844.0)];
const PAGES: Id = Id::Region(Region::Pages);
const SAVE: Id = Id::View(InView::Save);
const TRY: Id = Id::View(InView::TryPage);

thread_local! {
    /// What the item's content sums up to, once that isn't what it was.
    static CHANGED: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn answer(request: &Request) -> Option<Answer> {
    let Request::Item(_) = request else {
        return None;
    };
    let own = item(ITEM, "the bill of lading of the harbor's warehouse.pdf");
    let own = CHANGED.with_borrow(|it| match it {
        Some(digest) => own.replace(DIGEST, digest),
        None => own,
    });
    let detail: ItemDetail = serde_json::from_str(&own).unwrap();
    Some(Answer::Item(Box::new(Ok(detail))))
}

fn empty(size: (f32, f32), text: TextSize) -> Shown {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    let start = Start {
        downloads: Some("/downloads".into()),
        ..start(place, text)
    };
    open_at(start, answer as Answers, size)
}

/// So many pages, each three units high for two wide.
fn pages(count: usize) -> Preview {
    // It has to be some file. Nothing reads it.
    let file = File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let sizes = vec![Size::new(800.0, 1200.0).unwrap(); count];
    Preview::Pdf(Box::new(Pdf::new(file, sizes)))
}

fn listen(window: &Shown, is_it: impl Fn(&Source) -> bool) -> Option<Listen> {
    let mut listens = state(window).listens().into_iter();
    listens.find(|it| is_it(&it.source))
}

fn give(window: &mut Shown, preview: Preview) {
    let content = listen(window, |it| matches!(it, Source::Content(..))).unwrap();
    let state = &mut window.app_mut().app.feed_mut().state;
    state.hear(&content, Heard::Preview(preview));
    rest(window);
}

/// What comes of a page: its letters may be missing, or it fails.
type Comes = fn(usize) -> Result<bool, PageError>;

const WHOLE: Comes = |_| Ok(false);

/// Draws what is wanted until nothing is, and returns which pages that were and how wide.
fn draw(window: &mut Shown, comes: Comes) -> Vec<(usize, u32)> {
    let mut asked = Vec::new();
    while let Some(own) = listen(window, |it| matches!(it, Source::Page(_))) {
        let Source::Page(page) = &own.source else {
            panic!("{own:?}");
        };
        let (wide, high) = page.ask().pixels();
        asked.push((page.ask().index(), wide));
        assert!(asked.len() < 100, "it never ends: {asked:?}");
        let drawn = comes(page.ask().index()).map(|lacks_letters| {
            let pixels = vec![200; (wide * high * 4) as usize];
            Drawn::new((wide, high), pixels.into(), lacks_letters).unwrap()
        });
        let came = Heard::Page(page.came(drawn));
        window.app_mut().app.feed_mut().state.hear(&own, came);
        rest(window);
    }
    asked
}

/// A few pages, in a window with letters this large.
pub(crate) fn nine(size: (f32, f32), text: TextSize) -> Shown {
    let mut window = empty(size, text);
    give(&mut window, pages(9));
    draw(&mut window, WHOLE);
    window
}

/// A window at rest with so many pages, each drawn that shows.
fn open(count: usize, size: (f32, f32), comes: Comes) -> Shown {
    let mut window = empty(size, TextSize::default());
    give(&mut window, pages(count));
    draw(&mut window, comes);
    window
}

/// The pictures that show, whole.
fn pictures(window: &Shown) -> Vec<Rect> {
    let marks = window.app().marks().iter();
    let pictures = marks.filter_map(|mark| match mark {
        Mark::Picture(place, _) => Some(*place),
        _ => None,
    });
    pictures.collect()
}

fn read(window: &Shown) -> String {
    support::declared(window, Region::PageRead).unwrap()
}

fn turn(window: &mut Shown, by: f32) {
    window.point(support::shows(window, &PAGES).center());
    window.frame();
    window.wheel(Wheel {
        points: -by,
        ..Wheel::default()
    });
    rest(window);
}

#[test]
fn pages_are_drawn_as_wide_as_they_show_and_anew_once_another_width_has_settled() {
    for size in SIZES {
        let mut window = empty(size, TextSize::default());
        give(&mut window, pages(9));
        let asked = draw(&mut window, WHOLE);
        let wide = pictures(&window)[0].width();
        assert!(wide > 0.6 * size.0 && wide.fract() == 0.0, "{wide}");
        assert!(asked.iter().all(|it| it.1 == wide as u32), "{asked:?}");
        assert!(asked.len() < 6, "only those near are drawn: {asked:?}");
        // While the width changes nothing is drawn, and the pages are stretched.
        for less in 1..5 {
            window.resize((size.0 - 9.0 * less as f32, size.1));
            window.frame();
            assert!(!pictures(&window).is_empty());
            assert_eq!(listen(&window, |it| matches!(it, Source::Page(_))), None);
        }
        // Then the window asks for the frame in which that has settled, by itself.
        window.rest();
        let asked = draw(&mut window, WHOLE);
        let wide = pictures(&window)[0].width() as u32;
        assert!(!asked.is_empty(), "they stay stretched");
        assert!(asked.iter().all(|it| it.1 == wide), "{asked:?}, not {wide}");
    }
}

#[test]
fn a_window_that_goes_to_another_display_has_its_pages_drawn_for_that() {
    let mut window = open(9, SIZES[0], WHOLE);
    let wide = pictures(&window)[0].width();
    window.move_to_scale(2.0);
    rest(&mut window);
    let asked = draw(&mut window, WHOLE);
    let now = pictures(&window)[0].width();
    assert!((wide - now).abs() <= 1.0);
    assert!(!asked.is_empty(), "they stay blurred");
    assert!(asked.iter().all(|it| it.1 as f32 == 2.0 * now), "{asked:?}");
}

/// The room for the bar is kept whether it shows or not, so its coming can't have the width go back and forth.
#[test]
fn a_page_is_as_wide_where_all_of_it_shows_as_where_it_scrolls() {
    let high = (1280.0, 3000.0);
    let low = open(1, SIZES[0], WHOLE);
    let whole = open(1, high, WHOLE);
    assert!(pictures(&whole)[0].bottom < 2500.0);
    assert_eq!(pictures(&low)[0].width(), pictures(&whole)[0].width());
}

#[test]
fn by_the_keyboard_alone_a_person_goes_through_the_pages_and_is_told_which_they_are_at() {
    for size in SIZES {
        let mut window = open(10_000, size, WHOLE);
        assert_eq!(read(&window), "Page 1 of 10000");
        go_to(&mut window, &PAGES);
        press(&mut window, Key::End);
        assert_eq!(read(&window), "Page 10000 of 10000");
        assert_eq!(number(&window), "10000");
        assert!(says(&window, "of 10000"));
        press(&mut window, Key::Home);
        assert_eq!(read(&window), "Page 1 of 10000");
        press(&mut window, Key::PageDown);
        press(&mut window, Key::PageDown);
        press(&mut window, Key::PageDown);
        assert_ne!(read(&window), "Page 1 of 10000");
        assert_eq!(window.app().focus(), Some(&PAGES));
        press(&mut window, Key::PageUp);
        press(&mut window, Key::PageUp);
        press(&mut window, Key::PageUp);
        assert_eq!(read(&window), "Page 1 of 10000");
        // What there is to do is what comes next.
        for next in [Id::PageNumber, Id::Smaller, Id::Larger] {
            window.tab(false);
            rest(&mut window);
            assert_eq!(window.app().focus(), Some(&next));
        }
    }
}

#[test]
fn a_tool_hears_that_it_is_a_pdf_and_that_its_text_isnt_told() {
    let mut window = open(41, SIZES[0], WHOLE);
    let pages = support::heard(&window, &PAGES).unwrap();
    assert_eq!(pages.role, Role::Region);
    assert_eq!(pages.label.as_deref(), Some("PDF, 41 pages"));
    let about = pages.description.unwrap();
    assert!(about.starts_with("The text of a PDF can't be read here."));
    let page = support::heard(&window, &Id::Region(Region::PageRead)).unwrap();
    assert!(page.live.is_some(), "it isn't told as it changes");
    // Of the pages that go by it is told none.
    let mut told = support::Announced::default();
    told.hear(&window);
    told.said.clear();
    go_to(&mut window, &PAGES);
    window.key(Key::End, native_interface::Modifiers::NONE, true);
    window.frame();
    for _ in 0..200 {
        if window.wakes().is_none() {
            break;
        }
        window.frame();
        told.hear(&window);
    }
    assert_eq!(window.wakes(), None, "it never rests");
    assert_eq!(told.said, ["Page 41 of 41"]);
}

/// One leaves by the tree and one by the keyboard, whose focus was in the pages.
#[test]
fn a_person_who_comes_back_finds_the_page_they_left() {
    for by_keyboard in [false, true] {
        let mut window = open(41, SIZES[0], WHOLE);
        if by_keyboard {
            go_to(&mut window, &PAGES);
        }
        turn(&mut window, 9000.0);
        draw(&mut window, WHOLE);
        let (before, places) = (read(&window), pictures(&window));
        assert_ne!(before, "Page 1 of 41");
        let root = Id::Pane(InPane::Row(RowKey::Context(ContextId::ROOT)));
        if by_keyboard {
            support::focus_on(&mut window, &root);
            press(&mut window, Key::Enter);
        } else {
            window.click(support::whole(&window, &root).center());
            rest(&mut window);
        }
        assert_eq!(state(&window).location(), Location::HOME);
        assert_eq!(state(&window).pdf(), None, "its pages are let go of");
        assert_eq!(listen(&window, |it| matches!(it, Source::Page(_))), None);
        window.travel(true, true);
        rest(&mut window);
        // It is read again by then, with the same pages.
        give(&mut window, pages(41));
        draw(&mut window, WHOLE);
        assert_eq!(read(&window), before, "by keyboard: {by_keyboard}");
        assert_eq!(pictures(&window), places, "by keyboard: {by_keyboard}");
    }
}

#[test]
fn another_content_with_as_many_pages_starts_at_the_first() {
    let mut window = open(41, SIZES[0], WHOLE);
    turn(&mut window, 9000.0);
    draw(&mut window, WHOLE);
    assert_ne!(read(&window), "Page 1 of 41");
    let root = Id::Pane(InPane::Row(RowKey::Context(ContextId::ROOT)));
    window.click(support::whole(&window, &root).center());
    rest(&mut window);
    CHANGED.set(Some("0".repeat(64)));
    window.travel(true, true);
    rest(&mut window);
    give(&mut window, pages(41));
    draw(&mut window, WHOLE);
    assert_eq!(read(&window), "Page 1 of 41");
}

#[test]
fn another_width_and_what_opens_over_the_pages_leave_the_page_that_is_read() {
    let mut window = open(41, SIZES[0], WHOLE);
    turn(&mut window, 9000.0);
    let before = read(&window);
    // The number is of the page that shows most. On a phone they are so small that this may be the next in a higher window.
    for (wide, high) in [
        (390.0, 640.0),
        (1900.0, 720.0),
        (700.0, 720.0),
        (1280.0, 720.0),
    ] {
        window.resize((wide, high));
        rest(&mut window);
        assert_eq!(read(&window), before, "at {wide}");
    }
    draw(&mut window, WHOLE);
    let places = pictures(&window);
    let help = Id::Header(InHeader::Help);
    window.click(support::whole(&window, &help).center());
    rest(&mut window);
    press(&mut window, Key::Escape);
    assert_eq!((read(&window), pictures(&window)), (before, places));
}

/// The line goes over the pages and back beneath them on the way, and what a person reads stays where it is in them.
#[test]
fn a_window_that_is_dragged_low_and_high_again_leaves_the_place_in_the_page_that_is_read() {
    let line = Id::Region(Region::PageRead);
    let place = |window: &Shown| {
        let listed = support::extent(window, &Id::Region(Region::Listed));
        let picture = pictures(window).first().map(|it| it.top - listed.top);
        (read(window), picture.map(f32::round))
    };
    let down = [480.0, 400.0, 340.0, 320.0, 260.0];
    let up = down.iter().rev().copied();
    let starts_high: Vec<f32> = down.into_iter().chain(up.clone()).collect();
    let starts_low: Vec<f32> = up.chain(down).collect();
    for heights in [starts_high, starts_low] {
        for by in [500.0, 3000.0] {
            let mut window = open(41, (390.0, heights[0]), WHOLE);
            // In the low window the pane is scrolled first, then the item's head, and the pages come into view.
            let head = support::shows(&window, &Id::Region(Region::View));
            window.point(Point::new(234.0, head.top + 30.0));
            for points in std::iter::once(-5000.0).chain([-60.0; 30]) {
                if !support::is_away(&window, &PAGES) {
                    break;
                }
                window.frame();
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                rest(&mut window);
            }
            turn(&mut window, by);
            draw(&mut window, WHOLE);
            let before = place(&window);
            assert!(
                before.1.is_some_and(|top| top < 0.0),
                "{before:?}: it was scrolled"
            );
            let mut was_over = [false, false];
            for height in &heights {
                window.resize((390.0, *height));
                rest(&mut window);
                draw(&mut window, WHOLE);
                // The number is of the page that shows most, which in a higher window may be the next.
                let now = place(&window);
                assert_eq!(now.1, before.1, "{by}, at {height} of {heights:?}: {now:?}");
                let is_over = support::extent(&window, &line).top
                    < support::extent(&window, &Id::Region(Region::Listed)).top;
                was_over[usize::from(is_over)] = true;
            }
            assert_eq!(
                was_over,
                [true, true],
                "{heights:?}: it went over the bound"
            );
        }
    }
}

/// The first page and no other can't be drawn, for its own reason.
const TORN: Comes = |page| match page {
    0 => Err(PageError::Shapeless),
    _ => Ok(false),
};
/// The same, since it takes too long.
const SLOW: Comes = |page| match page {
    0 => Err(PageError::TooSlow),
    _ => Ok(false),
};

#[test]
fn a_page_that_cant_be_shown_says_why_and_the_others_stay() {
    for size in SIZES {
        let mut window = open(9, size, TORN);
        assert!(says(&window, "This page can't be shown."));
        let why = "Page 1 can't be shown. It is far too long or too wide.";
        assert_eq!(support::declared(&window, Region::PageNote).unwrap(), why);
        assert!(says(&window, why));
        assert!(support::is_gone(&window, &TRY), "trying again can't help");
        let save = support::whole(&window, &SAVE);
        go_to(&mut window, &PAGES);
        press(&mut window, Key::End);
        draw(&mut window, TORN);
        assert!(!pictures(&window).is_empty());
        assert!(support::is_gone(&window, &Id::Region(Region::PageNote)));
        assert_eq!(support::whole(&window, &SAVE), save, "the button moved");
    }
}

#[test]
fn a_page_that_took_too_long_is_tried_again_where_a_person_asks_and_the_focus_stays_with_the_pages()
{
    let mut window = open(9, SIZES[1], SLOW);
    assert!(says(&window, "Page 1 can't be shown. It takes longer"));
    assert_eq!(listen(&window, |it| matches!(it, Source::Page(_))), None);
    let save = support::whole(&window, &SAVE);
    go_to(&mut window, &TRY);
    press(&mut window, Key::Enter);
    assert!(support::is_gone(&window, &TRY));
    assert_eq!(window.app().focus(), Some(&PAGES));
    let asked = draw(&mut window, WHOLE);
    // One further down may come into view as what was said leaves.
    assert_eq!(asked.first().map(|it| it.0), Some(0));
    assert!(!says(&window, "can't be shown"));
    assert_eq!(support::whole(&window, &SAVE), save, "the button moved");
}

/// A program that is missing, and a page that one couldn't draw.
#[test]
fn why_a_program_failed_is_told_to_who_looks_closer_and_isnt_in_the_words() {
    let failed: Comes = |page| match page {
        0 => Err(PageError::Failed("os error 2".to_owned())),
        _ => Ok(false),
    };
    let mut page = open(9, SIZES[0], failed);
    let mut file = empty(SIZES[0], TextSize::default());
    let content = listen(&file, |it| matches!(it, Source::Content(..))).unwrap();
    let error = Error::Undrawn(PageError::Failed("os error 2".to_owned()));
    let state = &mut file.app_mut().app.feed_mut().state;
    state.hear(&content, Heard::Failed(error));
    rest(&mut file);
    for (window, region) in [(&mut page, Region::PageNote), (&mut file, Region::Failure)] {
        let id = Id::Region(region);
        assert!(says(window, "The program that draws it failed."));
        assert!(!says(window, "os error 2"));
        let told = support::heard(window, &id).unwrap();
        assert_eq!(told.description.as_deref(), Some("Why: os error 2"));
        // Who has no such tool rests the pointer on it.
        window.point(support::whole(window, &id).center());
        rest(window);
        assert!(says(window, "Why: os error 2"), "{region:?}");
    }
}

/// On the words, and where there is nothing.
#[test]
fn the_wheel_over_the_line_beneath_the_pages_turns_them() {
    for size in SIZES {
        for beside in [0.0, 90.0] {
            let mut window = open(9, size, WHOLE);
            let foot = support::whole(&window, &Id::Region(Region::PageRead));
            let before = pictures(&window)[0].top;
            window.point(foot.center().moved(beside, 0.0));
            window.frame();
            window.wheel(Wheel {
                points: -60.0,
                ..Wheel::default()
            });
            rest(&mut window);
            assert_eq!(
                pictures(&window)[0].top,
                before - 60.0,
                "{size:?}, {beside}"
            );
        }
    }
}

/// The head goes out of view as they are scrolled to, and the strip beneath them stays.
#[test]
fn in_a_low_window_the_pages_have_all_of_it_once_a_person_has_scrolled_to_them() {
    let largest = *TextSize::ALL.last().unwrap();
    // The pages say why they can't be shown, in fewer points where the text is small: fewer turns are past them.
    for (size, text, turns) in [
        ((390.0, 360.0), largest, 40),
        ((1280.0, 300.0), largest, 40),
        ((390.0, 380.0), TextSize::default(), 14),
    ] {
        let mut window = empty(size, text);
        give(&mut window, pages(9));
        // Near the top of the pane, so that what they are in is scrolled before them.
        let main = support::extent(&window, &Id::Region(Region::View));
        window.point(Point::new(0.6 * size.0, main.top + 30.0));
        // Past the head at once, and then through the pages.
        let head = support::extent(&window, &SAVE).bottom - main.top;
        let turns = std::iter::repeat_n(-60.0, turns);
        for points in std::iter::once(-head).chain(turns) {
            window.frame();
            window.wheel(Wheel {
                points,
                ..Wheel::default()
            });
            rest(&mut window);
            draw(&mut window, TORN);
        }
        assert_ne!(read(&window), "Page 1 of 9", "{size:?}: the wheel stopped");
        let shown = support::shows(&window, &PAGES);
        let strip = support::whole(&window, &Id::Region(Region::PageRead));
        assert!(strip.bottom <= size.1, "{size:?}: {strip:?}");
        let left = strip.top - main.top;
        assert!(
            shown.height() > left - 40.0,
            "{size:?}: {shown:?} of {left}"
        );
        // What there is to do is still there, and leads nobody away from their page.
        let page = read(&window);
        go_to(&mut window, &SAVE);
        assert_eq!(shows_whole(&window, &SAVE).map(|_| ()), Ok(()), "{size:?}");
        assert_eq!(read(&window), page);
    }
}

#[test]
fn a_file_that_is_damaged_says_so_once_for_as_long_as_it_shows() {
    for size in SIZES {
        let mut window = empty(size, TextSize::default());
        let Preview::Pdf(pdf) = pages(9) else {
            panic!("it is a PDF");
        };
        give(&mut window, Preview::Pdf(Box::new(pdf.damaged())));
        let mut told = support::Announced::default();
        draw(&mut window, |page| match page {
            1 => Err(PageError::Unreadable),
            _ => Ok(false),
        });
        let words = "This file is damaged or cut off. Pages may be missing.";
        assert_eq!(support::declared(&window, Region::Damage).unwrap(), words);
        assert!(says(&window, words));
        told.hear(&window);
        go_to(&mut window, &PAGES);
        press(&mut window, Key::PageDown);
        while read(&window) != "Page 2 of 9" {
            press(&mut window, Key::Down);
        }
        told.hear(&window);
        let said = told.said.iter().filter(|it| *it == words).count();
        assert!(said <= 1, "{:?}", told.said);
        assert!(says(
            &window,
            "Page 2 can't be shown. What is on it is damaged."
        ));
        assert!(says(&window, words));
        assert!(support::is_gone(&window, &TRY), "trying again can't help");
        support::whole(&window, &SAVE);
    }
    let window = open(9, SIZES[0], WHOLE);
    assert!(support::is_gone(&window, &Id::Region(Region::Damage)));
}

#[test]
fn on_a_wide_window_a_page_is_no_larger_than_a_quarter_over_its_size_on_paper_and_in_the_middle() {
    let mut window = open(9, (2560.0, 900.0), WHOLE);
    let page = pictures(&window)[0];
    assert_eq!(page.width(), 1333.0);
    let pane = support::shows(&window, &PAGES);
    let sides = (page.left - pane.left, pane.right - page.right);
    assert!(
        (sides.0 - sides.1).abs() <= 1.0 && sides.0 > 100.0,
        "{sides:?}"
    );
    // Another display's own pixels are finer, and it is as large there.
    window.move_to_scale(2.0);
    rest(&mut window);
    let asked = draw(&mut window, WHOLE);
    assert!(asked.iter().all(|it| it.1 == 2667), "{asked:?}");
}

#[test]
fn a_page_that_may_lack_letters_says_so_in_whole_words_at_every_size() {
    let lacks: Comes = |page| Ok(page == 0);
    for size in [SIZES[0], SIZES[1], (320.0, 844.0)] {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            let mut window = empty(size, text);
            give(&mut window, pages(9));
            // At the largest text the first page may stand beneath the view.
            go_to(&mut window, &PAGES);
            draw(&mut window, lacks);
            let note = support::extent(&window, &Id::Region(Region::PageNote));
            assert!(note.left >= 0.0 && note.right <= size.0, "{note:?}");
            assert!(says(&window, "once the file is downloaded."));
            support::apart(&window, &format!("{size:?}, {text:?}"));
        }
    }
}

/// In a low window all of it scrolls as one, so that the line beneath never leaves less than a few lines of the page.
#[test]
fn the_line_beneath_the_pages_is_in_view_and_leaves_enough_of_the_page() {
    for size in [
        (1280.0, 720.0),
        (390.0, 844.0),
        (1280.0, 300.0),
        (390.0, 420.0),
    ] {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            let mut window = empty(size, text);
            give(&mut window, pages(9));
            go_to(&mut window, &PAGES);
            draw(&mut window, SLOW);
            let listed = support::extent(&window, &Id::Region(Region::Listed));
            let least = 5.0 * window.app().app.theme().reading(Default::default()).line;
            assert!(
                listed.height() >= least.min(0.3 * size.1),
                "{size:?}, {text:?}: {listed:?}"
            );
            go_to(&mut window, &PAGES);
            for id in [TRY, SAVE] {
                go_to(&mut window, &id);
                assert_eq!(
                    shows_whole(&window, &id).map(|_| ()),
                    Ok(()),
                    "{size:?}, {text:?}"
                );
            }
            go_to(&mut window, &PAGES);
            let pages = support::shows(&window, &PAGES);
            assert!(pages.height() > 20.0, "{size:?}, {text:?}: {pages:?}");
        }
    }
}

/// Whatever the window's height, the strip beneath the pages is whole as they open and over none of them. Where it would leave them but
/// a few lines, as in a low window with the largest letters, it scrolls with them, and is where a person can go to it.
#[test]
fn the_line_beneath_the_pages_is_never_cut_as_they_open() {
    let line = Id::Region(Region::PageRead);
    for width in [390.0, 1280.0] {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            let mut stood = [0, 0];
            for height in (300_u16..=900).step_by(20).map(f32::from) {
                let mut window = nine((width, height), text);
                let case = format!("{width} by {height}, {text:?}");
                let shows = shows_whole(&window, &line).map(|_| ());
                stood[usize::from(shows.is_ok())] += 1;
                if shows.is_err() {
                    go_to(&mut window, &Id::PageNumber);
                    let shows = shows_whole(&window, &Id::PageNumber).map(|_| ());
                    assert_eq!(shows, Ok(()), "{case}");
                    continue;
                }
                // What of the content lies lower comes into view as the head is scrolled away.
                let top = support::extent(&window, &line).top;
                let content = Id::Region(Region::Listed);
                let shown = window.app().places().filter(|it| *it.0 == content);
                let shown = shown.map(|it| it.1).filter(|it| it.height() >= 1.0);
                let ends = shown.map(|it| it.bottom).fold(0.0, f32::max);
                assert!(ends <= top, "{case}: {ends} over {top}");
                // Where the head is higher than what the strip leaves, a person goes to the rest of it.
                go_to(&mut window, &SAVE);
                let save = shows_whole(&window, &SAVE).map(|_| ());
                assert_eq!(save, Ok(()), "{case}");
            }
            // Only the largest letters have it scroll here.
            let is_right = match text {
                TextSize::Largest => stood.iter().all(|it| *it > 0),
                _ => stood[0] == 0,
            };
            assert!(is_right, "{width}, {text:?}: {stood:?}");
        }
    }
}

#[test]
fn there_is_one_download_whether_pages_show_or_not() {
    let whats = [
        (|| pages(9)) as fn() -> Preview,
        || Preview::Unshown(Some(PageError::Locked.to_string())),
        || Preview::Large(Kind::Pdf),
    ];
    for size in SIZES {
        for (at, what) in whats.iter().enumerate() {
            let mut window = empty(size, TextSize::default());
            give(&mut window, what());
            let ids = window.app().page().ids().into_iter();
            let count = ids.filter(|(_, id)| *id == SAVE).count();
            assert_eq!(count, 1);
            let page = window.app().page();
            let name = &page.find(&SAVE).unwrap().name;
            assert_eq!(
                name,
                "Download the bill of lading of the harbor's warehouse.pdf"
            );
            if at == 1 {
                let said = support::declared(&window, Region::CardHead).unwrap();
                assert_eq!(said, "This PDF can't be shown");
            }
        }
    }
}

#[test]
fn a_download_says_how_it_stands_beneath_its_button_which_stays() {
    let mut window = open(9, SIZES[1], WHOLE);
    let before = support::whole(&window, &SAVE);
    window.click(before.center());
    rest(&mut window);
    assert!(
        says(&window, "Saving: 0"),
        "{:?}",
        support::texts(&window)
            .map(|it| &it.text)
            .collect::<Vec<_>>()
    );
    let saved = support::extent(&window, &Id::Region(Region::Saved));
    let now = support::whole(&window, &SAVE);
    assert!(saved.top >= now.bottom);
    // At the side where it was asked for, however wide the view is.
    let ends = [Id::View(InView::Delete), Id::More].map(|id| window.app().whole(&id));
    let ends = ends.into_iter().flatten().map(|it| it.right);
    let end = ends.fold(0.0, f32::max);
    assert!((saved.right - end).abs() < 1.0, "{saved:?} at {end}");
    assert_eq!((now.right, now.top), (before.right, before.top));
    let stops = window.app().page().find(&SAVE).unwrap().name;
    assert!(stops.starts_with("Stop saving"), "{stops}");
}

/// Its pages fill the window and scroll by themselves, and the way to why nothing updates is over them all the same.
#[test]
fn from_a_pdf_the_headers_sign_leads_to_why_nothing_updates() {
    let why = Id::Region(Region::Unreachable);
    for size in [(1280.0, 844.0), (390.0, 844.0)] {
        let mut window = open(9, size, WHOLE);
        turn(&mut window, 900.0);
        crate::telling::lose(&mut window, "connection refused");
        let sign = support::whole(&window, &Id::Region(Region::NotUpdating));
        window.click(sign.center());
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(&why), "at {size:?}");
        support::in_view(&window, &why);
    }
}

fn number(window: &Shown) -> String {
    support::heard(window, &Id::PageNumber)
        .unwrap()
        .value
        .map(Into::into)
        .unwrap_or_default()
}

/// Goes on from the field to what follows it, and comes back, with all of it selected.
fn past_it_and_back(window: &mut Shown) {
    support::tab_to(window, &Id::Larger);
    for before in [Id::Smaller, Id::PageNumber] {
        window.tab(true);
        rest(window);
        assert_eq!(window.app().focus(), Some(&before));
    }
}

fn no_page(window: &Shown) -> Option<String> {
    support::declared(window, Region::NoPage)
}

#[test]
fn a_number_that_is_typed_goes_to_its_page() {
    for size in SIZES {
        let mut window = open(412, size, WHOLE);
        support::tab_to(&mut window, &Id::PageNumber);
        assert_eq!(number(&window), "1");
        // The field has what it held selected, so what is typed takes its place.
        window.text("300");
        rest(&mut window);
        assert_eq!(read(&window), "Page 1 of 412", "before Return");
        press(&mut window, Key::Enter);
        assert_eq!(read(&window), "Page 300 of 412");
        assert_eq!(number(&window), "300");
        assert_eq!(window.app().focus(), Some(&Id::PageNumber));
        // It says where a person goes by other ways too.
        turn(&mut window, 2000.0);
        assert_ne!(number(&window), "300");
        assert_eq!(read(&window), format!("Page {} of 412", number(&window)));
    }
}

#[test]
fn a_click_into_the_page_number_selects_it_and_while_no_page_shows_it_is_the_nearest() {
    let mut window = open(412, SIZES[0], WHOLE);
    let mut places = window.app().places();
    let at = places
        .find(|it| *it.0 == Id::PageNumber)
        .unwrap()
        .1
        .center();
    drop(places);
    window.click(at);
    rest(&mut window);
    window.text("234");
    press(&mut window, Key::Enter);
    assert_eq!(read(&window), "Page 234 of 412");
    // So low that what stands over the pages has all of it.
    let low = open(412, (390.0, 60.0), WHOLE);
    assert_eq!(
        (read(&low).as_str(), number(&low).as_str()),
        ("412 pages", "1")
    );
}

#[test]
fn what_is_no_page_says_so_and_moves_nothing_and_escape_puts_back_what_stood() {
    for size in SIZES {
        for typed in ["0", "413", "-1", "two", "", "99999999999999999999999"] {
            let mut window = open(412, size, WHOLE);
            support::tab_to(&mut window, &Id::PageNumber);
            window.text("7");
            press(&mut window, Key::Enter);
            draw(&mut window, WHOLE);
            let place = pictures(&window)[0];
            past_it_and_back(&mut window);
            window.text(typed);
            if typed.is_empty() {
                window.erase(true, false);
            }
            rest(&mut window);
            assert_eq!(no_page(&window), None, "{typed:?}: not while it is typed");
            press(&mut window, Key::Enter);
            let said = "There is no such page. Type a number from 1 to 412.";
            assert_eq!(no_page(&window).as_deref(), Some(said), "{typed:?}");
            assert_eq!(number(&window), typed);
            assert!(support::heard(&window, &Id::PageNumber).unwrap().invalid);
            press(&mut window, Key::Escape);
            assert_eq!((no_page(&window), number(&window)), (None, "7".to_owned()));
            assert_eq!(window.app().focus(), Some(&Id::PageNumber));
            assert_eq!(pictures(&window)[0], place, "{typed:?}");
        }
    }
}

#[test]
fn a_number_that_is_left_goes_there_and_one_that_is_scrolled_from_is_let_go_of() {
    let mut window = open(412, SIZES[0], WHOLE);
    support::tab_to(&mut window, &Id::PageNumber);
    window.text("20");
    past_it_and_back(&mut window);
    assert_eq!(read(&window), "Page 20 of 412");
    window.text("300");
    turn(&mut window, 300.0);
    past_it_and_back(&mut window);
    assert_eq!(read(&window), "Page 20 of 412", "they went on from there");
    // One that is none is taken back as they leave it.
    window.text("900");
    past_it_and_back(&mut window);
    assert_eq!((no_page(&window), number(&window)), (None, "20".to_owned()));
}

#[test]
fn the_field_for_a_page_can_be_used_in_every_window_at_every_text_size() {
    for size in [
        (390.0, 844.0),
        (1280.0, 720.0),
        (320.0, 400.0),
        (1280.0, 320.0),
    ] {
        for text in TextSize::ALL {
            let mut window = empty(size, *text);
            give(&mut window, pages(412));
            draw(&mut window, WHOLE);
            support::tab_to(&mut window, &Id::PageNumber);
            shows_whole(&window, &Id::PageNumber).unwrap();
            window.text("300");
            press(&mut window, Key::Enter);
            assert_eq!(read(&window), "Page 300 of 412", "{size:?} {text:?}");
        }
    }
    let only = open(1, SIZES[0], WHOLE);
    assert!(
        support::is_gone(&only, &Id::PageNumber),
        "there is nowhere to go"
    );
}

/// Holds the key of a command with this one.
fn command(window: &mut Shown, typed: char, shift: bool) {
    let held = Modifiers {
        shift,
        ..Shown::<Answers>::COMMAND
    };
    window.key(Key::Char(typed), held, true);
    window.key(Key::Char(typed), held, false);
    window.frame();
    rest(window);
}

fn wide(window: &Shown) -> f32 {
    pictures(window)[0].width()
}

fn is_refused(window: &Shown, id: &Id) -> bool {
    window.app().page().find(id).unwrap().refused.is_some()
}

#[test]
fn a_button_each_makes_the_pages_larger_and_smaller_and_says_where_that_ends() {
    for size in SIZES {
        let mut window = open(412, size, WHOLE);
        let fit = wide(&window);
        assert!(is_refused(&window, &Id::Smaller) && !is_refused(&window, &Id::Larger));
        let mut before = fit;
        let mut presses = 0;
        while !is_refused(&window, &Id::Larger) {
            window.click(support::whole(&window, &Id::Larger).center());
            rest(&mut window);
            assert!(wide(&window) > before, "it is stretched until it is drawn");
            // Then it is as sharp as it shows, and no other size is drawn.
            let drawn = draw(&mut window, WHOLE);
            assert!(drawn.iter().all(|it| it.1 == wide(&window).round() as u32));
            assert!(!drawn.is_empty());
            before = wide(&window);
            presses += 1;
        }
        // Four times as large where that is still sharp, and else as large as is: 16 million pixels, at three high for two wide.
        let sharp = (KEPT as f32 / 1.5).sqrt().floor();
        assert_eq!((presses, before), (5, sharp.min(4.0 * fit)));
        let times = (before / fit * 100.0).round() / 100.0;
        let said = format!("Page 1 of 412, {times} times as large as it fits");
        assert_eq!(read(&window), said);
        for _ in 0..presses {
            window.click(support::whole(&window, &Id::Smaller).center());
            rest(&mut window);
        }
        assert_eq!(wide(&window), fit);
        assert_eq!(read(&window), "Page 1 of 412");
        assert!(is_refused(&window, &Id::Smaller));
    }
}

#[test]
fn the_keys_of_a_browser_make_the_pages_larger_wherever_the_focus_is() {
    let mut window = open(412, SIZES[0], WHOLE);
    let fit = wide(&window);
    for from in [Id::Header(InHeader::Help), PAGES, Id::PageNumber] {
        support::tab_to(&mut window, &from);
        command(&mut window, '=', false);
        assert_eq!(wide(&window), (fit * 1.25).round(), "{from:?}");
        command(&mut window, '+', true);
        assert_eq!(wide(&window), (fit * 1.5).round(), "{from:?}");
        command(&mut window, '-', false);
        assert_eq!(wide(&window), (fit * 1.25).round(), "{from:?}");
        command(&mut window, '0', false);
        assert_eq!(wide(&window), fit, "{from:?}");
        assert_eq!(window.app().focus(), Some(&from));
    }
    assert_eq!(number(&window), "1", "and the field has none of it");
    // Beneath a dialog they stay as they are.
    support::tab_to(&mut window, &Id::Header(InHeader::Help));
    press(&mut window, Key::Enter);
    command(&mut window, '=', false);
    press(&mut window, Key::Escape);
    assert_eq!(wide(&window), fit);
}

#[test]
fn a_person_who_comes_back_finds_the_pages_as_large_as_they_had_them() {
    let mut window = open(41, SIZES[0], WHOLE);
    turn(&mut window, 9000.0);
    command(&mut window, '=', false);
    command(&mut window, '=', false);
    draw(&mut window, WHOLE);
    let (before, places) = (read(&window), pictures(&window));
    assert!(
        before.ends_with("1.5 times as large as it fits"),
        "{before}"
    );
    let root = Id::Pane(InPane::Row(RowKey::Context(ContextId::ROOT)));
    window.click(support::whole(&window, &root).center());
    rest(&mut window);
    window.travel(true, false);
    rest(&mut window);
    give(&mut window, pages(41));
    let drawn = draw(&mut window, WHOLE);
    assert!(
        drawn
            .iter()
            .all(|it| it.1 == places[0].width().round() as u32)
    );
    assert_eq!((read(&window), pictures(&window)), (before, places));
}

#[test]
fn what_makes_the_pages_larger_can_be_used_in_every_window_at_every_text_size() {
    for size in [
        (390.0, 844.0),
        (1280.0, 720.0),
        (320.0, 400.0),
        (1280.0, 320.0),
    ] {
        for text in TextSize::ALL {
            let mut window = empty(size, *text);
            give(&mut window, pages(412));
            draw(&mut window, WHOLE);
            for id in [Id::Larger, Id::Smaller] {
                support::tab_to(&mut window, &id);
                shows_whole(&window, &id).unwrap();
                let place = support::whole(&window, &id);
                // What a finger needs, as WCAG 2.2 has it.
                assert!(place.width() >= 24.0 && place.height() >= 24.0, "{place:?}");
                let before = read(&window);
                press(&mut window, Key::Enter);
                assert_ne!(read(&window), before, "{size:?} {text:?}");
            }
        }
    }
}

/// In a low window with the largest letters, what is said of a page takes nothing out of view that a person goes to.
#[test]
fn what_is_said_of_a_page_hides_nothing_a_person_goes_to() {
    let mut window = empty((390.0, 500.0), *TextSize::ALL.last().unwrap());
    give(&mut window, pages(9));
    go_to(&mut window, &PAGES);
    draw(&mut window, |page| Ok(page == 0));
    assert!(says(&window, "once the file is downloaded."));
    for id in [Id::View(InView::Details), Id::PageNumber] {
        go_to(&mut window, &id);
        assert_eq!(shows_whole(&window, &id).map(|_| ()), Ok(()), "{id:?}");
    }
}
