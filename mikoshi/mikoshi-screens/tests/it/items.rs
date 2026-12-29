//! The items of a context as a person finds them: what is said of each, of the list, and the page's foot.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Answers, Shown, go_to, open_at, painted, press, rest, start, tab_to};
use mikoshi_domain::contexts::Name;
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::error::Error;
use mikoshi_fixture::answers::{SHARE, item};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, NoticeKey};
use mikoshi_state::focus::{InNotices, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Request};
use mikoshi_state::settings::TextSize;
use mikoshi_state::view::View;
use native_contract::{Driver, Mark};
use native_core::error::Error as ServiceError;
use native_core::page::{At, Page};
use native_frame::App;
use native_interface::{Key, Kind, Modifiers};
use native_surface::{Rect, Wheel};

fn at(path: &str, service: Answers, size: (f32, f32)) -> Shown {
    let start = start(Location::read(path), TextSize::default());
    open_at(start, service, size)
}

fn list(service: Answers, size: (f32, f32)) -> Shown {
    at(&format!("/contexts/{SHARE}"), service, size)
}

fn numbered(number: usize) -> String {
    format!("01a28f30-0000-7000-8000-{number:012}")
}

fn row(number: usize) -> Id {
    Id::View(InView::Item(numbered(number).parse().unwrap()))
}

/// A page of a list of 45, twenty to a page.
pub(crate) fn many(request: &Request) -> Option<Answer> {
    let Request::Covered(_, page) = request else {
        return None;
    };
    let number = match page.at {
        At::Number(number) => usize::try_from(number.get()).unwrap(),
        _ => 1,
    };
    let from = (number - 1) * 20 + 1;
    let items = (from..=45.min(from + 19)).map(|it| item(&numbered(it), &format!("file-{it}.pdf")));
    Some(covered(items.collect(), number, 45))
}

fn covered(items: Vec<String>, number: usize, total: usize) -> Answer {
    let items = items.iter().map(|it| Ok(serde_json::from_str(it).unwrap()));
    let items: Vec<_> = items.collect();
    Answer::Covered(Ok(Covered {
        below: vec![None; items.len()],
        page: Page {
            items,
            size: 20,
            more: number * 20 < total,
            next: None,
            page: u64::try_from(number).ok(),
            total: u64::try_from(total).ok(),
        },
    }))
}

/// One of each way an ingest stands, the last of a context below this one, and one that can't be read.
fn varied(request: &Request) -> Option<Answer> {
    let Request::Covered(..) = request else {
        return None;
    };
    let stands = [
        "running",
        "completed",
        "incomplete",
        "failed",
        "pending",
        "cancelled",
    ];
    let items = stands.iter().enumerate().map(|(at, stands)| {
        let own = item(&numbered(at + 1), &format!("{stands}.pdf"));
        own.replace(r#""completed""#, &format!(r#""{stands}""#))
    });
    let Answer::Covered(Ok(mut list)) = covered(items.collect(), 1, 7) else {
        return None;
    };
    let below = ["psyops", "tapes"].map(|name| Name::new(name).unwrap());
    list.below[5] = Some(below.to_vec());
    list.page.items.push(Err(Unreadable {
        id: None,
        reason: "no size".to_owned(),
    }));
    list.below.push(None);
    Some(Answer::Covered(Ok(list)))
}

fn number(window: &Shown) -> u64 {
    let View::Context(view) = window.app().app.state().view() else {
        panic!("no context shows");
    };
    view.paging().unwrap().number.get()
}

#[test]
fn each_item_says_its_size_its_type_and_its_date_and_how_it_stands_where_it_is_not_complete() {
    let window = list(varied, (1280.0, 720.0));
    let page = window.app().page();
    let said = |number| {
        let row = page.find(&row(number)).unwrap();
        (row.name, row.about.unwrap())
    };
    let (name, about) = said(2);
    assert_eq!(name, "completed.pdf");
    assert!(
        about.starts_with("completed, 745.8\u{a0}kB, PDF document, Dec 19, 2026"),
        "{about}"
    );
    let (_, about) = said(6);
    let below = "PDF document, in psyops/tapes";
    assert!(
        about.starts_with(&format!("cancelled, 745.8\u{a0}kB, {below}, Dec 19")),
        "{about}"
    );
    let one = "745.8\u{a0}kB \u{b7} PDF document \u{b7} Dec\u{a0}19,\u{a0}2026";
    let below = one.replace("Dec", "in psyops/tapes \u{b7} Dec");
    // All that is said there: the time of the day is for the item itself to say.
    for words in ["completed.pdf", one, &below] {
        let mut marks = window.app().marks().iter();
        let is_it = |mark: &Mark| matches!(mark, Mark::Text(it) if it.text == words);
        assert!(marks.any(is_it), "{words}");
    }
    // Nearly every item is, so that it is tells a person nothing: a tool alone is told.
    assert_eq!(painted(&window, "Completed"), None);
    let theme = window.app().app.theme().clone();
    let color = |words: &str| {
        let mut marks = window.app().marks().iter();
        marks.find_map(|mark| match mark {
            Mark::Text(text) if text.text == words => text.inks().next(),
            _ => None,
        })
    };
    for (stands, tone) in [
        ("Running", theme.accent.ink),
        ("Incomplete", theme.warning.ink),
        ("Failed", theme.danger.ink),
        ("Pending", theme.muted),
        ("Cancelled", theme.muted),
    ] {
        assert_eq!(color(stands), Some(tone), "{stands}");
    }
    // Items are of many kinds, and each has the icon of its own.
    for number in 1..=6 {
        assert_eq!(support::icons_in(&window, &row(number)), 1, "{number}");
    }
    let unread = "Can't read an entry: no size.";
    assert_eq!(
        support::declared(&window, Region::Damaged(6)).as_deref(),
        Some(unread)
    );
}

#[test]
fn the_head_and_the_foot_stay_while_the_items_scroll() {
    for size in [(1280.0, 720.0), (390.0, 844.0)] {
        let mut window = list(many, size);
        let fixed = [
            InView::Context,
            InView::Chat,
            InView::PageSize,
            InView::NextPage,
        ];
        let fixed = fixed.map(Id::View);
        let before: Vec<Rect> = fixed.iter().map(|id| support::whole(&window, id)).collect();
        let first = support::whole(&window, &row(1));
        assert!(before[0].bottom < first.top, "{size:?}");
        assert!(before[3].bottom <= size.1, "{size:?}: {:?}", before[3]);
        window.point(first.center());
        window.frame();
        window.wheel(Wheel {
            points: -300.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let after: Vec<Rect> = fixed.iter().map(|id| support::whole(&window, id)).collect();
        assert_eq!(before, after, "{size:?}");
        let gone = painted(&window, "file-1.pdf").is_none_or(|it| it.top < first.top - 200.0);
        assert!(gone, "{size:?}");
    }
}

#[test]
fn a_low_window_scrolls_as_one_and_each_control_comes_into_view() {
    // Where a control is told of only as much as shows, so its height says that all of it does.
    let whole = list(many, (390.0, 844.0));
    let mut window = list(many, (390.0, 400.0));
    for id in [
        row(3),
        Id::View(InView::PageSize),
        Id::View(InView::NextPage),
    ] {
        tab_to(&mut window, &id);
        rest(&mut window);
        let shown = support::whole(&window, &id);
        let high = support::whole(&whole, &id).height();
        assert!(
            shown.top > 100.0 && shown.bottom <= 400.0,
            "{id:?}: {shown:?}"
        );
        assert!(
            (shown.height() - high).abs() < 0.5,
            "{id:?}: {shown:?}, not {high}"
        );
    }
}

#[test]
fn a_page_that_cant_be_read_keeps_the_foot_and_the_way_back() {
    for size in [(1280.0, 720.0), (390.0, 844.0)] {
        let mut window = list(many, size);
        window.app_mut().app.feed_mut().answer = |request| match request {
            Request::Covered(_, page) if page.at == At::Number(3.try_into().unwrap()) => {
                Some(request.failed(Error::Service(ServiceError::Timeout)))
            }
            _ => many(request),
        };
        let (next, back) = (Id::View(InView::NextPage), Id::View(InView::PreviousPage));
        for _ in 0..2 {
            window.click(support::whole(&window, &next).center());
            rest(&mut window);
        }
        assert!(support::declared(&window, Region::Unlisted).is_some());
        assert_eq!(number(&window), 3);
        assert!(painted(&window, "/ 3").is_some(), "of how many");
        let refused =
            |window: &Shown, id: &Id| window.app().page().find(id).unwrap().refused.is_some();
        assert!(refused(&window, &next) && !refused(&window, &back));
        assert_eq!(window.app().focus(), Some(&next), "it stays there");
        window.click(support::whole(&window, &back).center());
        rest(&mut window);
        assert_eq!(number(&window), 2);
        assert!(painted(&window, "file-21.pdf").is_some());
        assert!(support::declared(&window, Region::Unlisted).is_none());
    }
}

#[test]
fn the_foot_follows_a_short_list() {
    let three = |request: &Request| {
        let items = (1..=3).map(|it| item(&numbered(it), &format!("file-{it}.pdf")));
        matches!(request, Request::Covered(..)).then(|| covered(items.collect(), 1, 3))
    };
    for size in [(1280.0, 720.0), (390.0, 844.0)] {
        let window = list(three, size);
        let last = support::whole(&window, &row(3));
        let foot = support::whole(&window, &Id::View(InView::PageSize));
        assert!(foot.top >= last.bottom, "{size:?}: {last:?} {foot:?}");
        assert!(foot.top < last.bottom + 60.0, "{size:?}: {last:?} {foot:?}");
        // A line sets it apart from them.
        let rule = window.app().app.theme().rule;
        let is_line = |mark: &Mark| {
            matches!(mark, Mark::Fill(at, ink) if *ink == rule && at.height() < 2.0
                && at.top > last.bottom && at.bottom < foot.top && at.width() > 300.0)
        };
        assert!(window.app().marks().iter().any(is_line), "{size:?}");
    }
}

/// Forty items, each third with a name of many lines on a phone, each seventh unreadable, and the last too.
fn uneven(request: &Request) -> Option<Answer> {
    let Request::Covered(..) = request else {
        return None;
    };
    let items = (1..=40).map(|it| {
        let long = "-that-goes-on-and-on".repeat(if it % 3 == 0 { 6 } else { 0 });
        item(&numbered(it), &format!("file-{it}{long}.pdf"))
    });
    let Answer::Covered(Ok(mut list)) = covered(items.collect(), 1, 40) else {
        return None;
    };
    for (at, item) in list.page.items.iter_mut().enumerate() {
        if at % 7 == 4 || at == 39 {
            *item = Err(Unreadable {
                id: None,
                reason: format!("no size, in place {at}"),
            });
        }
    }
    Some(Answer::Covered(Ok(list)))
}

#[test]
fn each_item_of_uneven_ones_comes_whole_into_view_and_tab_passes_what_cant_be_read() {
    for size in [(1280.0, 720.0), (390.0, 844.0)] {
        // With room for all, each is as high as it is of itself.
        let all = list(uneven, (size.0, 8000.0));
        let mut window = list(uneven, size);
        tab_to(&mut window, &row(1));
        let foot = support::whole(&window, &Id::View(InView::PageSize)).top;
        let readable = (1..40).filter(|it| (it - 1) % 7 != 4);
        let is_whole = |at: Rect, number| {
            let own = support::whole(&all, &row(number)).height();
            own > 40.0 && (at.height() - own).abs() < 1.0
        };
        for number in readable.clone() {
            rest(&mut window);
            assert_eq!(window.app().focus(), Some(&row(number)), "{size:?}");
            let at = support::whole(&window, &row(number));
            assert!(is_whole(at, number) && at.bottom < foot, "{number}: {at:?}");
            window.tab(false);
        }
        for number in readable.rev() {
            window.tab(true);
            rest(&mut window);
            assert_eq!(window.app().focus(), Some(&row(number)), "back, {size:?}");
            let at = support::whole(&window, &row(number));
            assert!(is_whole(at, number), "back, {number}: {at:?}");
        }
    }
}

#[test]
fn a_line_of_text_at_the_end_of_the_items_is_reached_by_the_keyboard() {
    let mut window = list(uneven, (390.0, 844.0));
    let last = "Can't read an entry: no size, in place 39.";
    assert_eq!(painted(&window, last), None);
    let list = Id::Region(Region::Listed);
    tab_to(&mut window, &list);
    press(&mut window, Key::End);
    let at = painted(&window, last).unwrap();
    assert!(at.bottom < support::whole(&window, &Id::View(InView::PageSize)).top);
    press(&mut window, Key::Home);
    assert!(painted(&window, "file-1.pdf").is_some());
}

#[test]
fn an_item_cut_off_by_the_list_s_edge_opens_at_the_first_click() {
    for size in [(1280.0, 720.0), (390.0, 844.0)] {
        let mut window = list(many, size);
        let shown = window.app().places();
        let shown = shown.filter(|(id, ..)| matches!(id, Id::View(InView::Item(_))));
        let (cut, at) = shown
            .filter(|(_, rect, _)| rect.height() > 1.0)
            .map(|(id, rect, _)| (id.clone(), rect))
            .last()
            .unwrap();
        assert!(
            at.height() < support::whole(&window, &row(1)).height(),
            "none is cut off"
        );
        window.click(at.center());
        rest(&mut window);
        let View::Item(view) = window.app().app.state().view() else {
            panic!("no item opened at {size:?}");
        };
        assert_eq!(cut, Id::View(InView::Item(view.id())));
    }
}

#[test]
fn what_there_is_to_say_of_the_list_is_said_over_it() {
    let cases: [(Answers, Option<&str>, Option<&str>); 6] = [
        (|_| None, Some("Loading documents\u{2026}"), None),
        (
            |request| matches!(request, Request::Covered(..)).then(|| covered(Vec::new(), 1, 0)),
            Some("No documents."),
            None,
        ),
        (
            // The service doesn't say how many there are, and this is the third page.
            |request| {
                let Answer::Covered(Ok(mut list)) = covered(Vec::new(), 3, 45) else {
                    return None;
                };
                list.page.total = None;
                matches!(request, Request::Covered(..)).then(|| Answer::Covered(Ok(list)))
            },
            Some("No documents on this page."),
            None,
        ),
        (many, Some("Showing 1\u{2013}20 of 45"), None),
        (
            // Not one of them can be read.
            |request| {
                let Answer::Covered(Ok(mut list)) = covered(Vec::new(), 1, 1) else {
                    return None;
                };
                list.page.items.push(Err(Unreadable {
                    id: None,
                    reason: "no size".to_owned(),
                }));
                list.below.push(None);
                matches!(request, Request::Covered(..)).then(|| Answer::Covered(Ok(list)))
            },
            Some("Showing 1\u{2013}1 of 1"),
            None,
        ),
        (
            |request| Some(request.failed(Error::Service(ServiceError::Timeout))),
            None,
            Some("Couldn't load the documents. "),
        ),
    ];
    for (service, standing, trouble) in cases {
        let window = list(service, (1280.0, 720.0));
        assert_eq!(
            support::declared(&window, Region::Standing).as_deref(),
            standing
        );
        let why = support::declared(&window, Region::Unlisted);
        assert_eq!(why.is_some(), trouble.is_some());
        if let Some((why, start)) = why.zip(trouble) {
            // What failed, and then the reason.
            assert!(why.starts_with(start) && why.len() > start.len(), "{why}");
            let page = window.app().page();
            let again = page.find(&Id::View(InView::Reload)).unwrap();
            assert_eq!((again.name.as_ref(), again.refused), ("Try again", None));
        }
        if let Some(words) = standing {
            assert!(painted(&window, words).is_some(), "{words}");
            // A tool reads it before what turns the pages, as it stands.
            let order = window.told(|heard| {
                let view = heard
                    .nodes
                    .get(&native_interface::node_id(&Id::Region(Region::View)))
                    .unwrap();
                let at = |id: Id| {
                    view.children
                        .iter()
                        .position(|it| *it == native_interface::node_id(&id))
                };
                (
                    at(Id::Region(Region::Standing)),
                    at(Id::View(InView::PageSize)),
                )
            });
            let (said, paging) = order;
            assert!(
                said.is_some() && (paging.is_none() || said < paging),
                "{words}: {order:?}"
            );
            assert_eq!(paging.is_some(), !words.starts_with("Loading"), "{words}");
        }
    }
}

#[test]
fn the_page_on_view_stays_while_the_next_is_read() {
    let mut window = list(
        |request| match request {
            Request::Covered(_, page) if matches!(page.at, At::Number(it) if it.get() > 1) => None,
            _ => many(request),
        },
        (1280.0, 720.0),
    );
    let next = support::whole(&window, &Id::View(InView::NextPage)).center();
    // A quick second press asks for the same page again, and not for the one after it.
    for _ in 0..2 {
        window.click(next);
    }
    rest(&mut window);
    let said = "Showing 1\u{2013}20 of 45 \u{b7} Loading documents\u{2026}";
    assert_eq!(
        support::declared(&window, Region::Standing).as_deref(),
        Some(said)
    );
    assert!(painted(&window, "file-1.pdf").is_some());
}

/// Each event of an ingest reads the page again: a tool that was told so each time would say nothing else.
#[test]
fn the_same_page_read_again_behind_what_shows_says_nothing() {
    let mut window = list(many, (1280.0, 720.0));
    let before = support::declared(&window, Region::Standing);
    window.app_mut().app.feed_mut().answer = |_| None;
    window.app_mut().app.ask(Command::Reload);
    rest(&mut window);
    let View::Context(view) = window.app().app.state().view() else {
        panic!("no list");
    };
    assert!(view.covered().is_reading());
    assert_eq!(support::declared(&window, Region::Standing), before);
    assert!(before.is_some_and(|it| it.ends_with("of 45")));
}

/// A number that was typed holds once its field is left, as in the web client. Where that is for an item, the page it
/// stood on is the one that Back comes to.
#[test]
fn a_number_typed_and_left_for_an_item_comes_back_to_the_page_that_showed() {
    let mut window = list(
        |request| match request {
            Request::Covered(_, page) if matches!(page.at, At::Number(it) if it.get() > 1) => None,
            _ => many(request),
        },
        (1280.0, 720.0),
    );
    tab_to(&mut window, &Id::View(InView::PageNumber));
    window.text("3");
    window.click(support::whole(&window, &row(19)).center());
    rest(&mut window);
    assert!(matches!(window.app().app.state().view(), View::Item(_)));
    window.app_mut().app.feed_mut().answer = many;
    window.travel(true, true);
    rest(&mut window);
    assert_eq!(number(&window), 1);
    assert!(painted(&window, "file-19.pdf").is_some());
}

/// The press takes the focus out of the field, which shows the page that was typed there: that changes no notice, so the click
/// goes on to its end.
#[test]
fn the_click_that_leaves_a_typed_page_dismisses_the_notice_it_is_on() {
    let mut window = list(many, (1280.0, 720.0));
    let feed = window.app_mut().app.feed_mut();
    feed.tell_of_look(Some("a.toml: not TOML".to_owned()));
    window.app_mut().app.ask(Command::ToggleNotices);
    rest(&mut window);
    let field = support::whole(&window, &Id::View(InView::PageNumber));
    window.click(field.center());
    window.text("2");
    window.frame();
    let dismiss =
        support::whole(&window, &Id::Notice(InNotices::Dismiss(NoticeKey::Look))).center();
    window.point(dismiss);
    window.button(dismiss, false, true);
    rest(&mut window);
    assert_ne!(number(&window), 1, "the press left the field");
    assert_eq!(window.app().app.state().notices().len(), 1);
    window.button(dismiss, false, false);
    rest(&mut window);
    assert!(window.app().app.state().notices().is_empty());
}

#[test]
fn the_system_s_way_back_goes_from_under_the_open_drawer_and_closes_it() {
    let mut window = list(many, (390.0, 720.0));
    window.app_mut().app.ask(Command::Open(Location::HOME));
    window.app_mut().app.ask(Command::ToggleContexts);
    rest(&mut window);
    assert!(window.app().app.state().shows_contexts());
    window.travel(true, true);
    rest(&mut window);
    let state = window.app().app.state();
    assert_eq!(
        state.location(),
        Location::read(&format!("/contexts/{SHARE}"))
    );
    assert!(!state.shows_contexts());
}

#[test]
fn a_page_is_stepped_to_typed_or_sized() {
    let mut window = list(many, (1280.0, 720.0));
    let field = Id::View(InView::PageNumber);
    let page = window.app().page();
    let refused = |id| page.find(&Id::View(id)).unwrap().refused.is_some();
    assert!(refused(InView::PreviousPage) && !refused(InView::NextPage));
    drop(page);
    let top = painted(&window, "file-1.pdf").unwrap().top;
    window.point(support::whole(&window, &row(1)).center());
    window.frame();
    window.wheel(Wheel {
        points: -300.0,
        ..Wheel::default()
    });
    rest(&mut window);
    window.click(support::whole(&window, &Id::View(InView::NextPage)).center());
    rest(&mut window);
    assert_eq!(number(&window), 2);
    let first = painted(&window, "file-21.pdf").map(|it| it.top);
    assert_eq!(first, Some(top), "another page starts at its top");
    assert!(painted(&window, "/ 3").is_some());

    // The field has what it held selected, so what is typed takes its place.
    tab_to(&mut window, &field);
    window.text("0");
    rest(&mut window);
    assert_eq!(number(&window), 2, "before Enter");
    press(&mut window, Key::Enter);
    assert_eq!(number(&window), 1, "the first is the nearest to 0");
    tab_to(&mut window, &Id::View(InView::PageSize));
    tab_to(&mut window, &field);
    window.text("9");
    press(&mut window, Key::Enter);
    assert_eq!(number(&window), 3, "the last is the nearest to 9");
    assert_eq!(
        support::declared(&window, Region::Standing).unwrap(),
        "Showing 41\u{2013}45 of 45"
    );

    // Left, it holds too.
    tab_to(&mut window, &Id::View(InView::PageSize));
    tab_to(&mut window, &field);
    window.text("1");
    window.tab(true);
    rest(&mut window);
    assert_eq!(number(&window), 1);
}

#[test]
fn the_page_s_size_stops_at_its_first_and_its_last() {
    // Each page is of the size that is asked for.
    let sized: Answers = |request| {
        let (Request::Covered(_, page), Answer::Covered(Ok(mut list))) =
            (request, covered(Vec::new(), 1, 45))
        else {
            return None;
        };
        list.page.size = page.size.map_or(20, |it| it.get().into());
        Some(Answer::Covered(Ok(list)))
    };
    let mut window = list(sized, (1280.0, 720.0));
    tab_to(&mut window, &Id::View(InView::PageSize));
    let size = |window: &Shown| {
        let View::Context(view) = window.app().app.state().view() else {
            panic!("no context shows");
        };
        view.page().size.map(u16::from)
    };
    for key in [Key::Right, Key::Right] {
        window.press(key, Modifiers::NONE);
        window
            .app_mut()
            .app
            .feed_mut()
            .state
            .settle_with(|request| {
                let Request::Covered(_, page) = request else {
                    return None;
                };
                let Answer::Covered(Ok(mut list)) = covered(Vec::new(), 1, 45) else {
                    return None;
                };
                list.page.size = page.size.map_or(20, |it| it.get().into());
                Some(Answer::Covered(Ok(list)))
            });
        rest(&mut window);
    }
    assert_eq!(size(&window), Some(100));
    window.press(Key::Right, Modifiers::NONE);
    assert_eq!(size(&window), Some(100), "not round to the first");
    window.press(Key::Down, Modifiers::NONE);
    assert_eq!(size(&window), Some(100));
    press(&mut window, Key::Left);
    assert_eq!(size(&window), Some(50));
}

#[test]
fn a_tool_is_told_which_tab_is_the_current_one() {
    for (path, current) in [
        (format!("/contexts/{SHARE}"), vec!["Context"]),
        (format!("/contexts/{SHARE}/chat"), vec!["Chat"]),
        // An item is neither, as in the web client.
        (format!("/contexts/{SHARE}/items/{}", numbered(1)), vec![]),
    ] {
        let window = at(&path, many, (1280.0, 720.0));
        let told: Vec<_> = window.told(|heard| {
            let nodes = heard.nodes.values().filter(|it| it.current);
            nodes.filter_map(|it| it.label.clone()).collect()
        });
        assert_eq!(told, current, "{path}");
    }
}

#[test]
fn a_list_comes_back_where_it_was_scrolled_with_the_focus_on_what_was_opened() {
    let mut window = list(many, (1280.0, 720.0));
    go_to(&mut window, &row(15));
    rest(&mut window);
    let there = |window: &Shown| painted(window, "file-15.pdf");
    // Further than the focus alone would bring it into view.
    let revealed = there(&window).unwrap();
    window.point(support::whole(&window, &row(15)).center());
    window.frame();
    window.wheel(Wheel {
        points: -120.0,
        ..Wheel::default()
    });
    rest(&mut window);
    assert!(there(&window).unwrap().top < revealed.top - 50.0);
    let before = there(&window);
    assert!(before.is_some());
    press(&mut window, Key::Enter);
    let state = |window: &Shown| matches!(window.app().app.state().view(), View::Item(_));
    assert!(state(&window));
    window.travel(true, true);
    rest(&mut window);
    assert!(!state(&window));
    assert_eq!(window.app().focus(), Some(&row(15)));
    assert_eq!(there(&window), before);
    // Another context's list starts at its top.
    let other = Location::read("/contexts/00000000-0000-0000-0000-000000000000");
    window.app_mut().app.ask(Command::Open(other));
    rest(&mut window);
    assert_ne!(there(&window), before);
}

#[test]
fn an_address_where_nothing_lives_says_so_and_has_a_way_out() {
    let mut window = at("/nowhere/at/all", many, (390.0, 720.0));
    let why = "Nothing in the app lives at this address.";
    assert_eq!(
        support::declared(&window, Region::Empty).as_deref(),
        Some(why)
    );
    let [title, said, link] =
        ["Not found", why, "Go to the root context"].map(|words| painted(&window, words).unwrap());
    assert!(title.bottom <= said.top && said.bottom <= link.top);
    let home = window.app().page().find(&Id::View(InView::Home)).unwrap();
    assert!(matches!(home.kind, Kind::Link(_)));
    window.click(link.center());
    rest(&mut window);
    assert!(painted(&window, "root").is_some());
}

/// Beside the open tree the context isn't named again, and where there is no tree it is. What shows needs no word for what it
/// plainly is. A tool, which sees neither, hears the heading and the path wherever they stand.
#[test]
fn a_context_is_named_once_over_what_it_holds() {
    let psyops = "00000000-0000-0000-0000-000000000002";
    for (part, heading) in [
        ("", "Items"),
        ("/chat", "Chat"),
        ("/search?q=ghost", "Search"),
    ] {
        // Put away in a wide window, the tree says nothing either.
        for (width, has_tree) in [(1280.0, true), (1280.0, false), (390.0, false)] {
            let path = format!("/contexts/{psyops}{part}");
            let mut start = start(Location::read(&path), TextSize::default());
            start.left.settings.shows_contexts = has_tree;
            let window = open_at(start, crate::tree::answer as Answers, (width, 720.0));
            let told = format!("{path} at {width}, the tree {has_tree}");
            let is_beside = support::heard(&window, &Id::Region(Region::Pane)).is_some();
            assert_eq!(is_beside, has_tree, "{told}");
            let view = support::whole(&window, &Id::Region(Region::View));
            let named = support::declared(&window, Region::Path).unwrap();
            let in_view = |words: &str| {
                let texts = support::texts(&window);
                let texts = texts.filter(|it| it.text == words && it.rect.left >= view.left);
                texts.filter(|it| it.rect.top >= view.top).count()
            };
            assert_eq!(named, "share/psyops");
            assert_eq!(in_view(&named), usize::from(!has_tree), "{told}: {named}");
            // The tab of the same name is a control, and says where it leads.
            assert_eq!(in_view(heading), usize::from(heading == "Chat"), "{told}");
            let top = support::heard(&window, &Id::View(InView::Top)).unwrap();
            assert_eq!(top.label.as_deref(), Some(heading), "{told}");
        }
    }
}

#[test]
fn a_context_that_cant_be_read_is_named_by_its_id() {
    let window = list(
        |request| Some(request.failed(Error::Service(ServiceError::Timeout))),
        (390.0, 720.0),
    );
    assert_eq!(
        support::declared(&window, Region::Path).as_deref(),
        Some(SHARE)
    );
    assert!(painted(&window, SHARE).is_some());
}

/// A measure of scale: a stress test (STANDARDS C10).
mod stress {
    use super::*;
    use std::time::{Duration, Instant};

    /// The largest page there is.
    fn a_hundred(request: &Request) -> Option<Answer> {
        let Request::Covered(..) = request else {
            return None;
        };
        let items = (1..=100).map(|it| {
            let name = format!(
                "{it}-a-name-that-goes-on-for-longer-than-a-phone-is-wide-and-then-some.pdf"
            );
            item(&numbered(it), &name)
        });
        Some(covered(items.collect(), 1, 100))
    }

    /// The frame that first shows the largest page of items, and each frame as it scrolls, with a tool listening, take
    /// no more than gate 2's 4 ms (docs/foundation-proof.md) on the drawing thread. Whatever else the machine does only
    /// adds to them, so each is the least of five runs. A measure, so it runs alone and in release: `mise run stress`.
    /// On 2026-12-22, on the development laptop: first 3.4 ms, scrolling median 0.54 ms, worst 0.60 ms at 1280.
    #[test]
    #[ignore = "a measure, in release"]
    fn a_hundred_items_open_and_scroll_within_a_frame() {
        let run = |width: f32| {
            let mut window = list(|_| None, (width, 720.0));
            window.app_mut().app.feed_mut().answer = a_hundred;
            let began = Instant::now();
            window.frame();
            let first = began.elapsed();
            window.rest();
            window.point(support::whole(&window, &row(1)).center());
            window.frame();
            let mut frames: Vec<Duration> = Vec::new();
            for _ in 0..60 {
                window.wheel(Wheel {
                    points: -120.0,
                    ..Wheel::default()
                });
                let began = Instant::now();
                window.frame();
                frames.push(began.elapsed());
            }
            frames.sort();
            (first, frames[30], frames[59])
        };
        for width in [1280.0, 390.0] {
            let five: Vec<_> = (0..5).map(|_| run(width)).collect();
            let first = five.iter().map(|it| it.0).min().unwrap();
            let middle = five.iter().map(|it| it.1).min().unwrap();
            let worst = five.iter().map(|it| it.2).min().unwrap();
            eprintln!(
                "100 items at {width}: first {first:?}; scrolling median {middle:?}, worst {worst:?}"
            );
            let limit = native_contract::time_limit(Duration::from_millis(4));
            assert!(first < limit, "first: {first:?}");
            assert!(worst < limit, "scrolling: {worst:?}");
        }
    }
}
