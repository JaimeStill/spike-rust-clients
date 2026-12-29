//! What a person finds by the keyboard in a low window, at the largest text, under a banner that is as high as half of it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Answers, Shown, apart, open_at, press, rest, start, tab_to};
use mikoshi_domain::error::Error;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{SHARE, item, occurrence};
use mikoshi_fixture::chat::{Held, answered, asked, numbered as chat, session, transcript, turn};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Change, Command};
use mikoshi_state::focus::{InDialog, InHeader, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Heard as Listened, Names, Outcome, Request, Source};
use mikoshi_state::settings::TextSize;
use mikoshi_state::state::Start;
use native_contract::{Driver, Ink};
use native_core::error::Error as ServiceError;
use native_core::page::Page;
use native_frame::App as _;
use native_interface::aria::Role;
use native_interface::{Key, Modifiers};
use native_surface::Wheel;

fn numbered(number: usize) -> String {
    format!("01a28f30-0000-7000-8000-{number:012}")
}

/// Twelve items, the first of them alone, and six sessions.
fn service(request: &Request) -> Option<Answer> {
    fn page<T>(items: Vec<T>) -> Page<T> {
        Page {
            size: 20,
            more: false,
            next: None,
            page: Some(1),
            total: Some(items.len() as u64),
            items,
        }
    }
    let own = |it: usize| item(&numbered(it), &format!("file-{it}.pdf"));
    Some(match request {
        Request::Covered(..) => {
            let items = (1..=12).map(|it| Ok(serde_json::from_str(&own(it)).unwrap()));
            Answer::Covered(Ok(Covered {
                below: vec![None; 12],
                page: page(items.collect()),
            }))
        }
        Request::Item(id) => {
            let own = item(&id.to_string(), "file.pdf");
            let detail: ItemDetail = serde_json::from_str(&own).unwrap();
            Answer::Item(Box::new(Ok(detail)))
        }
        Request::Sessions(..) => {
            let rows = (1..=6).map(|it| Ok(serde_json::from_str(&session(&chat(it))).unwrap()));
            Answer::Sessions(Ok(page(rows.collect())))
        }
        Request::Session(..) => {
            let place = occurrence(&numbered(1), "output");
            let cites = format!(r#""citations":[{{"handle":"h1","occurrences":[{place}]}}]"#);
            let turn = |seq| {
                let said = [asked("What?"), answered("As the source has it [h1].")];
                turn(seq, &said).replace(r#""citations":[]"#, &cites)
            };
            let held = Held {
                turns: (1..=8).map(turn).collect(),
                ..Held::default()
            };
            let read = serde_json::from_str(&transcript(&chat(1), &held)).unwrap();
            Answer::Session(Box::new(Ok(read)))
        }
        // The delete names the contexts that lose it, and waits until that was there to read.
        Request::Names(..) => Answer::Names(Names::default()),
        Request::Pause(_) => Answer::Paused,
        Request::Change(Change::DeleteItem(_), _) => Answer::Change(Ok(Outcome::ItemDeleted)),
        _ => return None,
    })
}

fn opened(path: &str, height: f32, is_read_only: bool) -> Shown {
    let size = (390.0, height);
    let start = Start {
        is_read_only,
        downloads: Some("/downloads".into()),
        ..start(Location::read(path), TextSize::Largest)
    };
    open_at(start, service as Answers, size)
}

fn at(path: &str, height: f32) -> Shown {
    opened(path, height, true)
}

/// Each control of the main view has the focus in turn, and each is as high then as it is in a window with room for all:
/// a control is told of only as much as shows.
#[test]
fn each_control_that_the_focus_comes_to_shows_whole() {
    for (path, least) in [
        (format!("/contexts/{SHARE}"), 16),
        (format!("/contexts/{SHARE}/items/{}", numbered(1)), 5),
        (format!("/contexts/{SHARE}/chat"), 9),
    ] {
        let whole = at(&path, 3000.0);
        for height in [676.0, 620.0, 500.0, 440.0] {
            // Made lower by a person, as a window mostly comes to be.
            let mut window = at(&path, 720.0);
            window.resize((390.0, height));
            rest(&mut window);
            let mut seen = Vec::new();
            for _ in 0..60 {
                window.tab(false);
                rest(&mut window);
                let Some(id) = window.app().focus().cloned() else {
                    continue;
                };
                if !matches!(id, Id::View(_) | Id::More) {
                    continue;
                }
                let (shown, all) = (support::whole(&window, &id), support::whole(&whole, &id));
                let is_whole = (shown.height() - all.height()).abs() < 1.0;
                assert!(
                    is_whole && shown.bottom <= height,
                    "{path} at {height}: {id:?} is at {shown:?}, and {} high of itself",
                    all.height()
                );
                if seen.contains(&id) {
                    break;
                }
                seen.push(id);
            }
            assert!(seen.len() >= least, "{path} at {height}: only {seen:?}");
        }
    }
}

/// Whatever the view and however low the window, each part has a place of its own.
#[test]
fn no_part_of_a_view_is_drawn_over_another() {
    for path in [
        format!("/contexts/{SHARE}"),
        format!("/contexts/{SHARE}/items/{}", numbered(1)),
        format!("/contexts/{SHARE}/chat"),
        format!("/contexts/{SHARE}/chat/{}", chat(1)),
        format!("/contexts/{SHARE}/search?q=file"),
    ] {
        for is_read_only in [false, true] {
            for height in [844.0, 620.0, 500.0, 440.0, 320.0] {
                let window = opened(&path, height, is_read_only);
                apart(&window, &format!("{path} at {height}"));
            }
        }
    }
}

/// A list and what stands over it and under it have one scroll bar between them at every height, on the way down and up again, for
/// whether they scroll as one goes by how the frame before was laid out. Where they do, the wheel and the keys turn all of it.
#[test]
fn a_list_never_has_a_scroll_bar_beside_another() {
    for path in [
        format!("/contexts/{SHARE}"),
        format!("/contexts/{SHARE}/chat"),
    ] {
        let mut window = opened(&path, 900.0, false);
        let mut heights: Vec<u16> = (360..=900).step_by(20).collect();
        heights.extend(heights.clone().into_iter().rev());
        for height in heights.into_iter().rev() {
            window.resize((390.0, f32::from(height)));
            rest(&mut window);
            let screen = window.screen();
            let bars = screen.iter().filter(|out| {
                matches!(out.what, Ink::Fill(at, _) if at.left > 370.0 && at.right > 385.0
                    && at.width() < 10.0 && at.height() >= 28.0)
            });
            assert_eq!(bars.count(), 1, "{path} at {height}");
        }
        window.resize((390.0, 500.0));
        rest(&mut window);
        // Over the tabs, which are no part of the list.
        let tab = Id::View(InView::Chat);
        window.point(support::shows(&window, &tab).center());
        for (turned, is_away) in [(20.0, false), (500.0, true)] {
            window.wheel(Wheel {
                points: -turned,
                ..Wheel::default()
            });
            rest(&mut window);
            assert_eq!(support::is_away(&window, &tab), is_away, "{path}: {turned}");
        }
        tab_to(&mut window, &tab);
        support::in_view(&window, &tab);
        let before = support::extent(&window, &tab).top;
        press(&mut window, Key::Down);
        assert!(
            support::extent(&window, &tab).top < before,
            "{path}: by a key"
        );
    }
}

#[test]
fn a_banner_stays_unless_it_would_take_more_than_half_of_the_room() {
    let banner = Id::Region(Region::ReadOnly);
    for (height, stays) in [(844.0, true), (500.0, false)] {
        let mut window = at(&format!("/contexts/{SHARE}"), height);
        let before = support::whole(&window, &banner);
        assert!(before.height() > 100.0, "{height}: it says so at first");
        tab_to(&mut window, &Id::View(InView::PageNumber));
        let after = window.app().whole(&banner);
        assert_eq!(
            after == Some(before),
            stays,
            "{height}: {before:?} {after:?}"
        );
    }
}

/// A message scrolled away from comes back with its caret as a person types on, whether or not the field grows by it, or
/// moves the caret by a key, and by the wheel alone it doesn't.
#[test]
fn what_is_typed_brings_the_field_into_view_and_the_wheel_alone_does_not() {
    let message = Id::View(InView::Message);
    let path = format!("/contexts/{SHARE}/chat");
    let whole = opened(&path, 3000.0, false);
    let line = support::whole(&whole, &message).height();
    for typed in ["", "x", &format!("{}x", "words\n".repeat(12))] {
        for height in [500.0, 440.0] {
            let mut window = opened(&path, height, false);
            tab_to(&mut window, &message);
            window.text("one ");
            rest(&mut window);
            let view = support::whole(&window, &Id::Region(Region::View));
            window.point(view.center());
            window.frame();
            for points in [2000.0, -2000.0] {
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                rest(&mut window);
                if window.app().whole(&message).is_none() {
                    break;
                }
            }
            let away = window.app().whole(&message);
            assert_eq!(away, None, "at {height} it shows");
            if typed.is_empty() {
                window.press(Key::Left, Modifiers::NONE);
            } else {
                window.text(typed);
            }
            rest(&mut window);
            let field = support::whole(&window, &message);
            assert!(field.height() > line - 1.0, "at {height}: {field:?}");
            assert!(field.bottom <= height, "at {height}: {field:?}");
            // The caret shows in it, whole.
            let screen = window.screen();
            let mut carets = screen.iter().filter_map(|out| match out.what {
                Ink::Fill(at, _) if at.width() < 4.0 && at.height() > 10.0 => {
                    Some(at.cut(&out.clip))
                }
                _ => None,
            });
            let caret = carets.find(|at| field.contains(at.center()));
            let caret = caret.unwrap_or_else(|| panic!("at {height}: no caret in {field:?}"));
            assert!(
                caret.height() > 15.0 && caret.bottom <= field.bottom,
                "{caret:?}"
            );
        }
    }
}

/// Every citation of a conversation that the focus comes to shows with all of the ring around it.
#[test]
fn a_citation_that_the_focus_comes_to_shows_with_all_of_its_ring() {
    let path = format!("/contexts/{SHARE}/chat/{}", chat(1));
    for height in [620.0, 560.0, 500.0, 440.0] {
        let mut window = at(&path, height);
        let mut seen = 0;
        for back in [false, true] {
            for _ in 0..20 {
                window.tab(back);
                rest(&mut window);
                if !matches!(window.app().focus(), Some(Id::Link(_))) {
                    continue;
                }
                seen += 1;
                let link = support::whole(&window, window.app().focus().unwrap());
                let screen = window.screen();
                // The one edge that is around it, and near.
                let mut rings = screen.iter().filter_map(|out| match out.what {
                    Ink::Edge(at, _, _)
                        if at.contains(link.center()) && at.height() < link.height() + 20.0 =>
                    {
                        Some((at, at.cut(&out.clip)))
                    }
                    _ => None,
                });
                let (ring, shown) = rings.next().unwrap_or_else(|| panic!("no ring: {link:?}"));
                assert_eq!(ring, shown, "at {height}, back: {back}");
                assert!(ring.bottom <= height, "at {height}, back: {back}: {ring:?}");
            }
        }
        assert!(seen >= 8, "at {height}: only {seen}");
    }
}

/// A person who opens a session by the keyboard arrives at its path, and sees the beginning of what was said, or the end of it, under it.
#[test]
fn a_session_opened_from_the_list_arrives_with_its_conversation() {
    let talk = Id::Region(Region::Conversation);
    for height in [620.0, 500.0] {
        let mut window = at(&format!("/contexts/{SHARE}/chat"), height);
        let first = Id::View(InView::Session(chat(1).parse().unwrap()));
        tab_to(&mut window, &first);
        press(&mut window, Key::Enter);
        assert_eq!(window.app().focus(), Some(&Id::View(InView::Top)));
        let shown = support::shows(&window, &talk);
        // Of the lowest, the path, the tabs and the tools take all but two lines.
        assert!(shown.height() > 50.0, "at {height}: {shown:?}");
    }
}

/// An item is opened from far down its context's list, and deleted. The control that asked for it goes with it, so the focus
/// lands on the context's path: by a key, where it shows whole, though the banner of a service that the client has stopped
/// hearing from stands over it. The list is a new place, and what grows in one brings its focus into view (`Held::keep`).
#[test]
fn the_focus_shows_after_a_delete_that_the_keyboard_confirms() {
    let top = Id::View(InView::Top);
    let whole = support::whole(&opened(&format!("/contexts/{SHARE}"), 3000.0, false), &top);
    for height in [500.0, 440.0] {
        let mut window = opened(&format!("/contexts/{SHARE}"), height, false);
        crate::telling::lose(&mut window, "connection refused");
        tab_to(
            &mut window,
            &Id::View(InView::Item(numbered(12).parse().unwrap())),
        );
        assert!(
            support::is_away(&window, &top),
            "{height}: the path is away"
        );
        press(&mut window, Key::Enter);
        support::act(&mut window, &Id::View(InView::Delete), "Delete");
        tab_to(&mut window, &Id::Dialog(InDialog::Confirm));
        press(&mut window, Key::Enter);
        let state = window.app().app.state();
        assert!(state.dialog().is_none(), "{height}: it is deleted");
        assert_eq!(
            state.location(),
            Location::read(&format!("/contexts/{SHARE}"))
        );
        assert_eq!(window.app().focus(), Some(&top), "{height}");
        let shown = support::whole(&window, &top);
        assert!(shown.height() > whole.height() - 1.0, "{height}: {shown:?}");
        assert!(shown.bottom <= height, "{height}: {shown:?}");
    }
}

/// Without the last of its items, as after it was deleted elsewhere.
fn without_the_last(request: &Request) -> Option<Answer> {
    let mut answer = service(request)?;
    if let Answer::Covered(Ok(covered)) = &mut answer {
        covered.page.items.truncate(11);
        covered.below.truncate(11);
    }
    Some(answer)
}

/// The settings are open over a list, scrolled to an item, and that item is deleted elsewhere. As the settings close, the
/// focus lands on the context's path, where the person never was: by a key it comes into view, whole. Where the item is
/// still there, it has the focus again and nothing moves.
#[test]
fn the_focus_shows_after_a_dialog_whose_opener_is_gone_is_closed_by_a_key() {
    let path = format!("/contexts/{SHARE}");
    let top = Id::View(InView::Top);
    let last = Id::View(InView::Item(numbered(12).parse().unwrap()));
    let whole = support::whole(&opened(&path, 3000.0, false), &top);
    for height in [500.0, 440.0] {
        for is_deleted in [false, true] {
            let mut window = opened(&path, height, false);
            crate::telling::lose(&mut window, "connection refused");
            tab_to(&mut window, &last);
            assert!(support::is_away(&window, &top), "{height}: it is away");
            let before = support::whole(&window, &last);
            press(&mut window, Key::Char('s'));
            if is_deleted {
                let feed = window.app_mut().app.feed_mut();
                feed.answer = without_the_last;
                let mut listens = feed.state.listens().into_iter();
                let events = listens.find(|it| it.source == Source::Events).unwrap();
                let back = Listened::Events(Told::Connected { missed: true });
                feed.state.hear(&events, back);
                rest(&mut window);
            }
            press(&mut window, Key::Escape);
            assert!(window.app().app.state().dialog().is_none());
            if is_deleted {
                assert_eq!(window.app().focus(), Some(&top), "{height}");
                let shown = support::whole(&window, &top);
                assert!(shown.height() > whole.height() - 1.0, "{height}: {shown:?}");
            } else {
                assert_eq!(window.app().focus(), Some(&last), "{height}");
                assert_eq!(support::whole(&window, &last), before, "{height}");
            }
        }
    }
}

/// A slow frame may have both a Tab and a turn of the wheel. The person who has just gone to a control sees it.
#[test]
fn what_tab_goes_to_shows_though_the_wheel_turns_in_that_frame() {
    for path in [
        format!("/contexts/{SHARE}/chat"),
        format!("/contexts/{SHARE}"),
    ] {
        for points in [2000.0, -2000.0] {
            let mut window = opened(&path, 440.0, false);
            let view = support::whole(&window, &Id::Region(Region::View));
            let mut seen = Vec::new();
            for _ in 0..30 {
                window.point(view.center());
                rest(&mut window);
                window.tab(false);
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                window.frame();
                let focus = window.app().focus().cloned().unwrap();
                support::in_view(&window, &focus);
                if !seen.contains(&focus) {
                    seen.push(focus);
                }
            }
            assert!(seen.len() > 10, "{path}: only {seen:?}");
        }
    }
}

/// The service goes away under a person who has scrolled down, by the keyboard, to where why it did doesn't show. The header
/// says it in the title's place, wherever they are and as large as text gets, and nothing in it moves by that. Enter on it
/// brings why into view, and the sign is gone as the service is back.
#[test]
fn the_header_says_that_nothing_updates_and_leads_to_why() {
    let sign = Id::Region(Region::NotUpdating);
    let why = Id::Region(Region::Unreachable);
    let last = Id::View(InView::NextPage);
    let list = format!("/contexts/{SHARE}");
    let own = format!("{list}/items/{}", numbered(3));
    let talk = format!("{list}/chat/{}", chat(1));
    // Why is away in a low window at the largest text: who is on the last of the page has it scrolled over the top. In the high
    // one a few points of its box still show there, beneath the header.
    for (path, size, text, is_away) in [
        (&*list, (390.0, 844.0), TextSize::Largest, false),
        (&list, (390.0, 500.0), TextSize::Largest, true),
        (&list, (390.0, 844.0), TextSize::default(), false),
        (&list, (1280.0, 800.0), TextSize::default(), false),
        ("/signals", (390.0, 844.0), TextSize::default(), false),
        (&own, (390.0, 844.0), TextSize::default(), false),
        (&own, (390.0, 500.0), TextSize::Largest, false),
        (&talk, (390.0, 844.0), TextSize::default(), false),
        (&talk, (390.0, 500.0), TextSize::Largest, false),
    ] {
        let case = format!("{path:?} at {size:?}, {text:?}");
        let mut window = open_at(start(Location::read(path), text), service as Answers, size);
        if path == list {
            tab_to(&mut window, &last);
        }
        // Of the header what there is room for, but for its name, in whose place stands the sign.
        let is_there = |id: &Id| match id {
            Id::Header(control) => *control != InHeader::Home,
            _ => matches!(id, Id::ShowSearch | Id::HeaderMenu),
        };
        let all = window.app().page().ids().into_iter().map(|(_, id)| id);
        let header = [Id::Region(Region::Header)].into_iter();
        let header: Vec<Id> = header.chain(all.filter(is_there)).collect();
        assert!(header.len() >= 5, "{case}: {header:?}");
        let places = |window: &Shown| -> Vec<_> {
            let all = header.iter();
            all.map(|id| window.app().whole(id)).collect()
        };
        let before = places(&window);
        assert!(before.iter().all(Option::is_some), "{case}: {before:?}");
        assert!(support::is_gone(&window, &sign), "{case}");
        assert!(support::says(&window, "Mikoshi"), "{case}");

        crate::telling::lose(&mut window, "connection refused");
        assert_eq!(places(&window), before, "{case}: the header moved");
        eprintln!(
            "{case}: last {:?} why {:?} list {:?} focus {:?}",
            window.app().whole(&last),
            window.app().whole(&why),
            window.app().extent(&Id::Region(Region::Listed)),
            window.app().focus()
        );
        assert_eq!(support::is_away(&window, &why), is_away, "{case}");
        support::in_view(&window, &sign);
        assert!(support::says(&window, "Not updating"), "{case}");
        let title = support::painted(&window, "Mikoshi");
        assert_eq!(title, None, "{case}: over the title");
        let own = support::whole(&window, &sign);
        for id in header.iter().skip(1) {
            let other = support::whole(&window, id);
            let is_beside = own.cut(&other).width() <= 0.0 || own.cut(&other).height() <= 0.0;
            assert!(is_beside, "{case}: {own:?} lies on {id:?} at {other:?}");
        }
        // The banner alone is told by itself.
        let told = support::heard(&window, &sign).unwrap();
        assert_eq!((told.role, told.live), (Role::Button, None), "{case}");

        window.click(own.center());
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(&why), "{case}: by the pointer");
        support::in_view(&window, &why);
        tab_to(&mut window, &sign);
        press(&mut window, Key::Enter);
        assert_eq!(window.app().focus(), Some(&why), "{case}");
        support::in_view(&window, &why);

        // Whoever is on the notice, or on its sign, as it goes comes to the heading of what it stood over.
        for held in [&why, &sign] {
            tab_to(&mut window, held);
            crate::telling::find_again(&mut window);
            let top = Id::View(InView::Top);
            assert_eq!(window.app().focus(), Some(&top), "{case}: from {held:?}");
            assert!(support::is_gone(&window, &sign), "{case}");
            if held == &why {
                crate::telling::lose(&mut window, "connection refused");
            }
        }
        assert_eq!(places(&window), before, "{case}: the header moved back");
        assert!(support::says(&window, "Mikoshi"), "{case}");
    }
}

/// While the service is away a list that was read stays, with why it couldn't be read again and the way to try it over it. A tool
/// hears why once, as an alert, and reads the rows as before: that they may be old is what the alert is for.
#[test]
fn rows_that_were_read_stay_beneath_why_they_are_old() {
    let list = format!("/contexts/{SHARE}");
    let begin = start(Location::read(&list), TextSize::default());
    let mut window = open_at(begin, service as Answers, (1280.0, 844.0));
    let first = Id::View(InView::Item(numbered(1).parse().unwrap()));
    let before = support::heard(&window, &first).unwrap();
    let error = Error::Service(ServiceError::Timeout);
    let state = &mut window.app_mut().app.feed_mut().state;
    state.run(Command::Reload).unwrap();
    state.settle_with(|it| match it {
        Request::Covered(..) => Some(it.failed(error.clone())),
        _ => service(it),
    });
    rest(&mut window);
    let why = support::whole(&window, &Id::Region(Region::Unlisted));
    let again = support::whole(&window, &Id::View(InView::Reload));
    let row = support::shows(&window, &first);
    assert!(why.bottom <= row.top && again.bottom <= row.top, "{row:?}");
    let told = support::heard(&window, &Id::Region(Region::Unlisted)).unwrap();
    let said = told.label.as_deref().unwrap_or_default();
    assert_eq!(told.role, Role::Alert);
    assert_eq!(said, format!("Couldn't load the documents. {error}"));
    let after = support::heard(&window, &first).unwrap();
    assert_eq!((after.role, after.label), (before.role, before.label));
}

/// A press under way as the service goes away, or comes back, does what it was for or nothing: the banner moves what stands
/// beneath it, so another row may be under the pointer as the press ends.
#[test]
fn a_press_as_a_banner_comes_or_goes_opens_no_other_row() {
    let list = format!("/contexts/{SHARE}");
    let row = |it: usize| Id::View(InView::Item(numbered(it).parse().unwrap()));
    for (size, comes) in [
        (390.0, true),
        (390.0, false),
        (1280.0, true),
        (1280.0, false),
    ] {
        let case = format!("{size}, it comes: {comes}");
        let begin = start(Location::read(&list), TextSize::default());
        let mut window = open_at(begin, service as Answers, (size, 844.0));
        if !comes {
            crate::telling::lose(&mut window, "connection refused");
        }
        let pressed = support::whole(&window, &row(3));
        let at = pressed.center();
        window.point(at);
        window.button(at, false, true);
        window.frame();
        if comes {
            crate::telling::lose(&mut window, "connection refused");
        } else {
            crate::telling::find_again(&mut window);
        }
        let moved = support::extent(&window, &row(3)).top - pressed.top;
        assert!(moved.abs() > pressed.height(), "{case}: {moved}");
        window.button(at, false, false);
        rest(&mut window);
        let now = support::state(&window).location();
        let opened = format!("/contexts/{SHARE}/items/{}", numbered(3));
        let is_right = now == Location::read(&list) || now == Location::read(&opened);
        assert!(is_right, "{case}: {now:?}");
    }
}
