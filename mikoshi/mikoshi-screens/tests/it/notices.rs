//! That a notice keeps its controls while others come, go and say something else beside it, whatever a person acts by, and that
//! one that takes its place is another.

use crate::support::{self, Shown, open, rest, silent};
use mikoshi_domain::contexts::Name;
use mikoshi_domain::error::Error;
use mikoshi_domain::time::Zone;
use mikoshi_screens::screen::Id;
use mikoshi_state::command::{Change, Command, NoticeKey};
use mikoshi_state::focus::{InHeader, InNotices};
use mikoshi_state::request::Request;
use mikoshi_state::state::Start;
use native_contract::Driver;
use native_core::error::Error as ServiceError;
use native_interface::aria::Action;
use native_interface::{Key, Modifiers, node_id};

/// How a person presses a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Pointer,
    Finger,
    Key,
    Tool,
}

const WAYS: [By; 4] = [By::Pointer, By::Finger, By::Key, By::Tool];

/// What happens to the other notices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Beside {
    Comes,
    Goes,
    Changes,
}

/// The change that a notice says the failure of.
fn change(number: u32) -> Change {
    let context = format!("00000000-0000-7000-8000-{number:012}").parse();
    let context = context.unwrap_or_else(|it| panic!("no id: {it}"));
    let name = Name::new("a").unwrap_or_else(|it| panic!("no name: {it}"));
    Change::RenameContext(context, name)
}

fn failed(number: u32) -> NoticeKey {
    NoticeKey::Failed(change(number))
}

/// Has a change fail, which leaves a notice below the others.
fn fail(window: &mut Shown, number: u32) {
    let state = &mut window.app_mut().app.feed_mut().state;
    assert_eq!(state.run(Command::Change(change(number))), Ok(()));
    state.settle_with(|request| {
        let is_it = matches!(request, Request::Change(..));
        is_it.then(|| request.failed(Error::Service(ServiceError::Timeout)))
    });
    assert!(state.notices().get(&failed(number)).is_some());
}

fn dismiss(window: &mut Shown, key: NoticeKey) {
    let state = &mut window.app_mut().app.feed_mut().state;
    assert_eq!(state.run(Command::Dismiss(key)), Ok(()));
}

fn tell_of_look(window: &mut Shown, said: &str) {
    let feed = window.app_mut().app.feed_mut();
    feed.tell_of_look(Some(said.to_owned()));
}

/// The list open with the look's notice first, and those of two changes.
fn listed() -> Shown {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    tell_of_look(&mut window, "a.toml: not TOML");
    for number in [1, 2] {
        fail(&mut window, number);
    }
    window.app_mut().app.ask(Command::ToggleNotices);
    rest(&mut window);
    assert_eq!(keys(&window), [NoticeKey::Look, failed(1), failed(2)]);
    window
}

fn keys(window: &Shown) -> Vec<NoticeKey> {
    let notices = window.app().app.state().notices();
    notices.iter().map(|(key, _)| key.clone()).collect()
}

/// Presses `id`, with `between` after the press went down, or before it where it has no halves, and with a frame after that
/// where `is_shown`.
fn press(window: &mut Shown, by: By, id: &Id, is_shown: bool, between: impl Fn(&mut Shown)) {
    let at = support::whole(window, id).center();
    match by {
        By::Pointer => {
            window.point(at);
            window.button(at, false, true);
            window.frame();
        }
        By::Finger => {
            window.finger(at, true);
            window.frame();
        }
        By::Key => support::go_to(window, id),
        By::Tool => {}
    }
    between(window);
    if is_shown {
        window.frame();
    }
    match by {
        By::Pointer => window.button(at, false, false),
        By::Finger => window.finger(at, false),
        By::Key => window.press(Key::Enter, Modifiers::NONE),
        By::Tool => window.ask(Action::Click, node_id(id)),
    }
    rest(window);
}

#[test]
fn a_notice_is_dismissed_while_another_comes_goes_or_changes() {
    let own = Id::Notice(InNotices::Dismiss(failed(1)));
    for by in WAYS {
        for beside in [Beside::Comes, Beside::Goes, Beside::Changes] {
            for is_shown in [false, true] {
                let mut window = listed();
                press(&mut window, by, &own, is_shown, |window| match beside {
                    Beside::Comes => fail(window, 3),
                    Beside::Goes => dismiss(window, failed(2)),
                    Beside::Changes => tell_of_look(window, "b.toml: not TOML"),
                });
                let left = match beside {
                    Beside::Comes => vec![NoticeKey::Look, failed(2), failed(3)],
                    Beside::Goes => vec![NoticeKey::Look],
                    Beside::Changes => vec![NoticeKey::Look, failed(2)],
                };
                assert_eq!(keys(&window), left, "{by:?}, {beside:?}, {is_shown}");
            }
        }
    }
}

/// The one above goes, so that the next comes under the pointer: that isn't what was pressed. A key and a tool act on the notice
/// itself, wherever it is by then.
#[test]
fn a_notice_that_moves_is_dismissed_by_what_names_it_and_the_next_in_its_place_never() {
    let own = Id::Notice(InNotices::Dismiss(failed(2)));
    let next = Id::Notice(InNotices::Dismiss(failed(3)));
    for by in WAYS {
        for is_shown in [false, true] {
            let mut window = listed();
            fail(&mut window, 3);
            rest(&mut window);
            let place = support::whole(&window, &own);
            press(&mut window, by, &own, is_shown, |window| {
                dismiss(window, failed(1));
            });
            // Where no frame has shown it moved yet, it is still what is under the pointer.
            let is_done = !is_shown || matches!(by, By::Key | By::Tool);
            let left = if is_done {
                vec![NoticeKey::Look, failed(3)]
            } else {
                assert_eq!(support::whole(&window, &next), place);
                vec![NoticeKey::Look, failed(2), failed(3)]
            };
            assert_eq!(keys(&window), left, "{by:?}, {is_shown}");
        }
    }
}

/// Nor does it follow one: Enter is for the first notice's link only once a frame has shown that it has the focus.
#[test]
fn a_press_on_a_notice_that_has_gone_does_nothing_to_another() {
    let own = Id::Notice(InNotices::Dismiss(failed(1)));
    for by in WAYS {
        for is_shown in [false, true] {
            let mut window = listed();
            press(&mut window, by, &own, is_shown, |window| {
                dismiss(window, failed(1));
            });
            let left = [NoticeKey::Look, failed(2)];
            assert_eq!(keys(&window), left, "{by:?}, {is_shown}");
            let follows = window.app().app.state().dialog().is_some();
            assert_eq!(follows, by == By::Key && is_shown, "{by:?}, {is_shown}");
        }
    }
}

/// What it says now has to be read first. The link leads where it did.
#[test]
fn a_notice_that_says_something_else_by_then_is_followed_and_not_dismissed() {
    let said = |window: &Shown| {
        let notices = window.app().app.state().notices();
        notices.get(&NoticeKey::Look).map(|it| it.text.clone())
    };
    let changes = |window: &mut Shown| tell_of_look(window, "b.toml: not TOML");
    for by in WAYS {
        for is_shown in [false, true] {
            let case = format!("{by:?}, {is_shown}");
            let mut window = listed();
            let dismiss = Id::Notice(InNotices::Dismiss(NoticeKey::Look));
            press(&mut window, by, &dismiss, is_shown, changes);
            // A key and a tool press at once, and by then a frame had shown it.
            let is_read = is_shown && matches!(by, By::Key | By::Tool);
            let left = (!is_read).then(|| "b.toml: not TOML".to_owned());
            assert_eq!(said(&window), left, "{case}");
            if !is_read {
                // A tool presses without it.
                let has_focus = window.app().focus() == Some(&dismiss);
                assert_eq!(has_focus, by != By::Tool, "{case}");
                press(&mut window, by, &dismiss, is_shown, |_| {});
                assert_eq!(said(&window), None, "{case}: read");
            }
            let mut window = listed();
            let follow = Id::Notice(InNotices::Follow(NoticeKey::Look));
            press(&mut window, by, &follow, is_shown, changes);
            let dialog = window.app().app.state().dialog();
            assert_eq!(dialog.map(|it| it.title()), Some("Settings"), "{case}");
        }
    }
}

/// The focus stays on a notice as others come and go. Where its own goes, it goes to the first, and from the last to the bell.
#[test]
fn the_focus_stays_with_its_notice_and_then_goes_to_the_first() {
    let mut window = listed();
    let own = Id::Notice(InNotices::Dismiss(failed(2)));
    support::go_to(&mut window, &own);
    fail(&mut window, 3);
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&own), "another came");
    tell_of_look(&mut window, "b.toml: not TOML");
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&own), "another changed");
    dismiss(&mut window, NoticeKey::Look);
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&own), "the first went");
    support::press(&mut window, Key::Enter);
    assert_eq!(keys(&window), [failed(1), failed(3)]);
    let first = Id::Notice(InNotices::Follow(failed(1)));
    assert_eq!(window.app().focus(), Some(&first), "its own went");
    for number in [1, 3] {
        dismiss(&mut window, failed(number));
    }
    rest(&mut window);
    let bell = Id::Header(InHeader::Notices);
    assert_eq!(window.app().focus(), Some(&bell));
}
