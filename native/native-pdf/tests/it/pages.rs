//! What a view keeps of a PDF, and what it wants next, in whatever order it is told things.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_pdf::{Ask, Drawn, Error, HELD, KEPT, NEAR, Pages, Size};

use crate::support::{Kept, head, pdf, program};

/// The sizes of this many pages with sides of these points.
fn sized(count: usize, wide: u32, high: u32) -> Vec<Size> {
    let page = format!("<</Type/Page/MediaBox[0 0 {wide} {high}]>>");
    let file = Kept::of(&pdf(&head(&page.repeat(count)), ""));
    program().sizes(file.open(), || true).unwrap()
}

/// A blank page as wide as this.
fn drawn(wide: u32) -> Drawn {
    let file = Kept::of(&pdf(&head("<</Type/Page/MediaBox[0 0 100 100]>>"), ""));
    program().draw(file.open(), 0, wide, || true).unwrap()
}

/// Draws all that is wanted, and says which pages, in their order.
fn all(pages: &mut Pages, page: &Drawn) -> Vec<usize> {
    let mut order = Vec::new();
    while let Some(ask) = pages.wanted() {
        order.push(ask.index);
        pages.take(ask, Ok(page.clone()));
        assert!(
            order.len() < 1000,
            "one is wanted again and again: {order:?}"
        );
    }
    order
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
    pages.show(5..7, 10);
    assert_eq!(all(&mut pages, &page), [5, 6, 7, 4, 8, 3]);
    pages.show(10..11, 10);
    assert_eq!(held(&pages), [8]);
    assert_eq!(all(&mut pages, &page), [10, 11, 9, 12]);
    assert_eq!(held(&pages).len(), 2 * NEAR + 1);
    // At the ends there are fewer, and a range past the end is cut.
    pages.show(18..90, 10);
    assert_eq!(all(&mut pages, &page), [18, 19, 17, 16]);
    pages.show(0..1, 10);
    assert_eq!(all(&mut pages, &page), [0, 1, 2]);
    pages.show(40..50, 10);
    assert_eq!((pages.wanted(), held(&pages)), (None, vec![]));
}

#[test]
fn the_latest_wanted_goes_first_and_a_late_page_is_not_held() {
    let page = drawn(10);
    let mut pages = Pages::new(sized(100, 100, 100));
    pages.show(3..4, 10);
    let early = pages.wanted().unwrap();
    pages.show(50..51, 10);
    assert_eq!(
        pages.wanted(),
        Some(Ask {
            index: 50,
            wide: 10
        })
    );
    pages.take(early, Ok(page.clone()));
    assert!(held(&pages).is_empty());
    pages.take(early, Err(Error::Unwanted));
    pages.show(3..4, 10);
    assert_eq!(
        pages.wanted(),
        Some(early),
        "that it was dropped is no failure"
    );
    // One that never was a page of this file changes nothing.
    pages.take(
        Ask {
            index: 100,
            wide: 10,
        },
        Ok(page),
    );
    pages.take(
        Ask {
            index: 100,
            wide: 10,
        },
        Err(Error::Damaged),
    );
    assert_eq!((held(&pages), pages.failed(100)), (vec![], None));
}

#[test]
fn a_page_of_another_width_shows_until_the_wanted_one_is_there() {
    let (small, large) = (drawn(10), drawn(20));
    let mut pages = Pages::new(sized(1, 100, 100));
    pages.show(0..1, 10);
    let first = pages.wanted().unwrap();
    // The window was made wider before the first came.
    pages.show(0..1, 20);
    pages.take(first, Ok(small.clone()));
    assert_eq!(pages.drawn(0), Some(&small));
    let second = pages.wanted().unwrap();
    assert_eq!(second.wide, 20);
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
    pages.show(0..1, 10);
    pages.take(pages.wanted().unwrap(), Err(Error::TooSlow));
    assert_eq!(all(&mut pages, &page), [1, 2]);
    pages.show(1..2, 30);
    pages.show(0..1, 30);
    assert_eq!(pages.failed(0), Some(&Error::TooSlow));
    assert_eq!(all(&mut pages, &drawn(30)), [1, 2], "nor by another width");
    pages.try_again(0);
    assert_eq!(pages.wanted(), Some(Ask { index: 0, wide: 30 }));
    pages.take(Ask { index: 0, wide: 30 }, Ok(page));
    assert_eq!((pages.failed(0), pages.wanted()), (None, None));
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
    pages.show(10..20, 4000);
    assert_eq!(all(&mut pages, &largest), [10, 11, 12, 13]);
    assert_eq!(bytes(&pages), 4 * 4 * KEPT);
    assert!(bytes(&pages) <= HELD);
    // The window was made small: those that are held are still large, and more of them are near.
    pages.show(10..20, 10);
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
    pages.take(
        Ask {
            index: 15,
            wide: 4000,
        },
        Ok(largest),
    );
    assert_eq!(bytes(&pages), 14 * 400);
}
