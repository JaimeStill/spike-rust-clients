//! What a view keeps of a PDF, and what it wants next, in whatever order it is told things.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::ops::Range;
use std::time::{Duration, Instant};

use native_pdf::{
    Ask, Drawn, Error, HEAVIEST, HELD, KEPT, NEAR, Pages, Room, SETTLED, Size, TRIES,
};

use crate::support::{Kept, head, pdf, program};

/// The sizes of this many pages with sides of these points.
fn sized(count: usize, wide: u32, high: u32) -> Vec<Size> {
    let page = format!("<</Type/Page/MediaBox[0 0 {wide} {high}]>>");
    let file = Kept::of(&pdf(&head(&page.repeat(count)), ""));
    program().sizes(file.open(), || true).unwrap().sizes
}

/// A blank page as wide as this.
fn drawn(wide: u32) -> Drawn {
    let file = Kept::of(&pdf(&head("<</Type/Page/MediaBox[0 0 100 100]>>"), ""));
    let size = program().sizes(file.open(), || true).unwrap().sizes[0];
    let ask = Ask::new(0, &size, wide);
    program().draw(file.open(), ask, || true).unwrap()
}

/// Draws all that is wanted, and says which pages, in their order.
fn all(pages: &mut Pages, page: &Drawn) -> Vec<usize> {
    let mut order = Vec::new();
    while let Some(ask) = pages.wanted() {
        order.push(ask.index());
        pages.take(ask, Ok(page.clone()));
        assert!(
            order.len() < 1000,
            "one is wanted again and again: {order:?}"
        );
    }
    order
}

/// A view this wide, on a display so fine that a page is never as large as it may be.
fn room(wide: u32) -> Room {
    let scale = 1000.0;
    Room {
        wide,
        scale,
        ..Room::default()
    }
}

/// Shows these, with a width that has settled.
fn show(pages: &mut Pages, seen: Range<usize>, wide: u32) {
    let now = Instant::now();
    pages.show(seen.clone(), room(wide), now);
    pages.show(seen, room(wide), now + SETTLED);
}

/// The page of this number in a file of square pages.
fn ask(pages: &Pages, index: usize, wide: u32) -> Ask {
    Ask::new(index, &pages.sizes()[0], wide)
}

fn held(pages: &Pages) -> Vec<usize> {
    let count = pages.sizes().len();
    (0..count).filter(|it| pages.drawn(*it).is_some()).collect()
}

#[test]
fn those_in_view_come_first_then_those_near_and_the_rest_is_let_go() {
    let page = drawn(10);
    let mut pages = Pages::new(sized(20, 100, 100));
    assert_eq!(pages.wanted(), None, "nothing is in view");
    show(&mut pages, 5..7, 10);
    assert_eq!(all(&mut pages, &page), [5, 6, 7, 4, 8, 3]);
    show(&mut pages, 10..11, 10);
    assert_eq!(held(&pages), [8]);
    assert_eq!(all(&mut pages, &page), [10, 11, 9, 12]);
    assert_eq!(held(&pages).len(), 2 * NEAR + 1);
    // At the ends there are fewer, and a range past the end is cut.
    show(&mut pages, 18..90, 10);
    assert_eq!(all(&mut pages, &page), [18, 19, 17, 16]);
    show(&mut pages, 0..1, 10);
    assert_eq!(all(&mut pages, &page), [0, 1, 2]);
    // Where that is all past it, none is in view.
    show(&mut pages, 40..50, 10);
    assert_eq!((pages.wanted(), held(&pages)), (None, vec![0, 1, 2]));
}

#[test]
fn the_latest_wanted_goes_first_and_a_late_page_is_not_held() {
    let page = drawn(10);
    let mut pages = Pages::new(sized(100, 100, 100));
    show(&mut pages, 3..4, 10);
    let early = pages.wanted().unwrap();
    show(&mut pages, 50..51, 10);
    assert_eq!(pages.wanted(), Some(ask(&pages, 50, 10)));
    pages.take(early, Ok(page.clone()));
    assert!(held(&pages).is_empty());
    pages.take(early, Err(Error::Unwanted));
    show(&mut pages, 3..4, 10);
    assert_eq!(
        pages.wanted(),
        Some(early),
        "that it was dropped is no failure"
    );
    // One that never was a page of this file changes nothing.
    let late = ask(&pages, 100, 10);
    pages.take(late, Ok(page));
    let late = ask(&pages, 100, 10);
    pages.take(late, Err(Error::Damaged));
    assert_eq!((held(&pages), pages.failed(100)), (vec![], None));
}

#[test]
fn a_page_of_another_width_shows_until_the_wanted_one_is_there() {
    let (small, large) = (drawn(10), drawn(20));
    let mut pages = Pages::new(sized(1, 100, 100));
    show(&mut pages, 0..1, 10);
    let first = pages.wanted().unwrap();
    // The window was made wider before the first came.
    show(&mut pages, 0..1, 20);
    pages.take(first, Ok(small.clone()));
    assert_eq!(pages.drawn(0), Some(&small));
    let second = pages.wanted().unwrap();
    assert_eq!(second.pixels(), (20, 20));
    pages.take(second, Ok(large.clone()));
    pages.take(first, Ok(small));
    assert_eq!(
        pages.drawn(0),
        Some(&large),
        "a late one takes no better one's place"
    );
    assert_eq!(pages.wanted(), None);
}

#[test]
fn a_page_that_failed_is_wanted_again_only_when_it_is_asked_for() {
    let page = drawn(10);
    let mut pages = Pages::new(sized(3, 100, 100));
    show(&mut pages, 0..1, 10);
    pages.take(pages.wanted().unwrap(), Err(Error::Damaged));
    assert_eq!(all(&mut pages, &page), [1, 2]);
    show(&mut pages, 1..2, 30);
    show(&mut pages, 0..1, 30);
    assert_eq!(pages.failed(0), Some(&Error::Damaged));
    assert_eq!(all(&mut pages, &drawn(30)), [1, 2], "nor by another width");
    pages.try_again(0);
    assert_eq!(pages.wanted(), Some(ask(&pages, 0, 30)));
    assert_eq!(all(&mut pages, &drawn(30)), [0]);
    assert_eq!(pages.failed(0), None);
}

/// A system that was busy may do better next time, after the pages that weren't tried yet.
#[test]
fn a_failure_of_the_moment_is_tried_again_a_stated_number_of_times() {
    let mut pages = Pages::new(sized(3, 100, 100));
    show(&mut pages, 0..1, 10);
    let mut order = Vec::new();
    while let Some(ask) = pages.wanted() {
        order.push(ask.index());
        assert!(order.len() < 100, "without end: {order:?}");
        assert_eq!(pages.failed(ask.index()), None, "it isn't given up yet");
        let why = [Error::TooSlow, Error::Failed("busy".to_owned())];
        pages.take(ask, Err(why[ask.index() % 2].clone()));
    }
    assert_eq!(order, [0, 1, 2].repeat(TRIES));
    assert_eq!(pages.failed(0), Some(&Error::TooSlow));
}

/// What was too much for one width may do at another.
#[test]
fn a_failure_at_a_width_that_is_not_wanted_any_more_marks_nothing() {
    let mut pages = Pages::new(sized(1, 100, 100));
    show(&mut pages, 0..1, 4000);
    let wide = pages.wanted().unwrap();
    let now = Instant::now();
    pages.show(0..1, room(10), now);
    pages.take(wide, Err(Error::TooHeavy(HEAVIEST)));
    assert_eq!(pages.failed(0), None, "as another width comes");
    pages.show(0..1, room(10), now + SETTLED);
    pages.take(wide, Err(Error::TooHeavy(HEAVIEST)));
    assert_eq!(pages.failed(0), None, "once it is there");
    assert_eq!(pages.wanted(), Some(ask(&pages, 0, 10)));
}

/// What was too much at a width is tried again at another, and what is wrong with the page itself isn't.
#[test]
fn another_width_forgets_what_failed_by_the_one_before() {
    let of_the_width = [
        Error::TooHeavy(HEAVIEST),
        Error::TooSlow,
        Error::Failed("no".to_owned()),
    ];
    for why in of_the_width {
        let mut pages = Pages::new(sized(1, 100, 100));
        show(&mut pages, 0..1, 4000);
        for _ in 0..TRIES {
            if let Some(ask) = pages.wanted() {
                pages.take(ask, Err(why.clone()));
            }
        }
        assert_eq!((pages.failed(0), pages.wanted()), (Some(&why), None));
        show(&mut pages, 0..1, 4000);
        assert_eq!(pages.failed(0), Some(&why), "the width is the same");
        pages.show(0..1, room(10), Instant::now());
        assert_eq!(pages.failed(0), Some(&why), "it hasn't settled");
        show(&mut pages, 0..1, 10);
        assert_eq!(pages.wanted(), Some(ask(&pages, 0, 10)), "{why}");
        assert_eq!(pages.failed(0), None);
    }
    let mut pages = Pages::new(sized(1, 100, 100));
    show(&mut pages, 0..1, 4000);
    pages.take(pages.wanted().unwrap(), Err(Error::Shapeless));
    show(&mut pages, 0..1, 10);
    assert_eq!(pages.failed(0), Some(&Error::Shapeless));
}

/// What a view shows that has no file is held to the same as what is drawn from one.
#[test]
fn a_page_made_without_a_file_has_all_its_pixels_and_a_shape_of_paper() {
    let made = |count: usize| Drawn::new((2, 3), vec![255; count].into(), true);
    let page = made(24).unwrap();
    assert_eq!((page.size(), page.lacks_letters()), ((2, 3), true));
    assert_eq!((made(23), made(28)), (None, None));
    assert_eq!(Drawn::new((0, 3), [].into(), false), None);
    let size = Size::new(595.0, 842.0).unwrap();
    assert_eq!((size.wide(), size.high()), (595.0, 842.0));
    assert_eq!(Size::new(1.0, 300.0), None);
}

/// Sixty frames of a window that is dragged, each with a width of its own, and those of its end, where it stands.
#[test]
fn a_window_that_is_dragged_wants_no_page_until_its_width_has_settled() {
    let page = drawn(100);
    let mut pages = Pages::new(sized(9, 100, 100));
    let mut now = Instant::now();
    pages.show(0..2, room(100), now);
    assert_eq!((pages.settles(), pages.wanted().is_some()), (None, true));
    all(&mut pages, &page);
    let frame = Duration::from_millis(16);
    for wide in (101..160).chain([100]) {
        now += frame;
        // Another page comes into view meanwhile.
        pages.show(3..5, room(wide), now);
        assert_eq!(pages.wanted(), None, "{wide}");
        assert_eq!(pages.drawn(3), Some(&page), "it stands");
    }
    let by = pages.settles().unwrap();
    pages.show(3..5, room(200), now);
    assert_eq!(pages.settles(), Some(now + SETTLED));
    assert_eq!(by, now + SETTLED);
    pages.show(3..5, room(200), by - Duration::from_millis(1));
    assert_eq!(pages.wanted(), None);
    pages.show(3..5, room(200), by);
    assert_eq!((pages.settles(), pages.drawn(3)), (None, Some(&page)));
    assert_eq!(all(&mut pages, &drawn(200)), [3, 4, 5, 2, 6, 1]);
}

/// Of the largest pages four are held, though more are in view, and each is wanted once.
#[test]
fn no_more_is_held_than_there_is_room_for() {
    let largest = drawn(4000);
    assert_eq!(largest.pixels().len() as u64, 4 * KEPT);
    let bytes = |pages: &Pages| -> u64 {
        let held = held(pages).into_iter().filter_map(|it| pages.drawn(it));
        held.map(|it| it.pixels().len() as u64).sum()
    };
    let mut pages = Pages::new(sized(50, 100, 100));
    show(&mut pages, 10..20, 4000);
    assert_eq!(all(&mut pages, &largest), [10, 11, 12, 13]);
    assert_eq!(bytes(&pages), 4 * 4 * KEPT);
    assert!(bytes(&pages) <= HELD);
    // The window was made small: those that are held are still large, and more of them are near.
    show(&mut pages, 10..20, 10);
    let small = drawn(10);
    let mut count = 0;
    while let Some(ask) = pages.wanted() {
        pages.take(ask, Ok(small.clone()));
        assert!(bytes(&pages) <= HELD);
        count += 1;
        assert!(count <= 14, "each once");
    }
    assert_eq!(count, 14);
    // A large one that comes late for one of these isn't held.
    let late = ask(&pages, 15, 4000);
    pages.take(late, Ok(largest));
    assert_eq!(bytes(&pages), 14 * 400);
}

/// Whatever comes for a page, it is held or it has failed, and isn't asked for without end.
#[test]
fn a_page_that_comes_larger_than_it_was_asked_for_is_not_wanted_for_ever() {
    let largest = drawn(4000);
    let mut pages = Pages::new(sized(20, 100, 100));
    show(&mut pages, 5..10, 10);
    let order = all(&mut pages, &largest);
    assert!(order.len() <= 27, "{order:?}");
    assert!(held(&pages).is_empty());
}

/// What is said of a page over the line beneath may push it out of a low view, and must not be said and unsaid for ever.
#[test]
fn a_page_that_was_drawn_stays_while_none_is_in_view() {
    let mut pages = Pages::new(sized(9, 100, 100));
    let page = drawn(10);
    show(&mut pages, 3..4, 10);
    all(&mut pages, &page);
    let before = held(&pages);
    show(&mut pages, 0..0, 10);
    assert_eq!((held(&pages), pages.wanted()), (before, None));
    show(&mut pages, 8..9, 10);
    assert_eq!(pages.wanted().map(Ask::index), Some(8));
    assert!(pages.drawn(3).is_none());
}
