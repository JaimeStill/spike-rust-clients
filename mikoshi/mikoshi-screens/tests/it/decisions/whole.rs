//! A session that scrolls as one while calls wait in a window too low for them: what a person reads and presses through the
//! two changes, and in which order a call is read.

use super::*;
use native_surface::Wheel;

/// The largest text in a narrow window, and a low window at the regular one.
pub(super) const SMALL: [(f32, f32, TextSize); 2] = [
    (390.0, 720.0, TextSize::Largest),
    (390.0, 500.0, TextSize::Regular),
];

const DELETE: Id = Id::View(InView::Delete);
pub(super) const MESSAGE: Id = Id::View(InView::Message);

/// Twenty turns, each with words of its own.
pub(super) fn talk() -> Vec<String> {
    let turn = |seq| {
        let said = format!("Answer number {seq}.");
        fixture::turn(seq, &[asked("And?"), answered(&said)])
    };
    (1..=20).map(turn).collect()
}

/// The same talk with the calls of [`two`], or with none.
pub(super) fn with(calls: &[String]) {
    keeps(&Held {
        turns: talk(),
        pending: calls.to_vec(),
        ..Held::default()
    });
}

pub(super) fn opened((width, height, text): (f32, f32, TextSize)) -> Shown {
    let mut window = open(start(session(), text), service, width);
    window.resize((width, height));
    rest(&mut window);
    window
}

/// Reads the session again, whose calls are others now, and shows what comes of it.
fn turned(window: &mut Shown, calls: &[String]) {
    with(calls);
    reload(window);
    window.rest();
}

fn is_whole(window: &Shown) -> bool {
    is_there(window, &Id::Region(Region::Listed))
}

/// Has the wheel take the conversation this far down.
fn wheel(window: &mut Shown, points: f32) {
    let place = support::shows(window, &Id::Region(Region::Conversation));
    window.point(place.center());
    window.frame();
    window.wheel(Wheel {
        points: -points,
        lines: 0.0,
    });
    rest(window);
}

/// The first answer that shows whole in the conversation, by its words, and where.
fn first_read(window: &Shown) -> Option<(String, f32)> {
    let view = support::shows(window, &Id::Region(Region::Conversation));
    let shown = (1..=20).map(|seq| format!("Answer number {seq}."));
    let mut shown = shown.filter_map(|said| Some((support::painted(window, &said)?, said)));
    let found = shown.find(|(at, _)| at.top > view.top && at.bottom < view.bottom);
    found.map(|(at, said)| (said, at.top))
}

/// Scrolls on until an answer shows whole, where the view is no higher than a question and its answer.
fn read_one(window: &mut Shown) -> (String, f32) {
    for _ in 0..20 {
        if let Some(read) = first_read(window) {
            return read;
        }
        wheel(window, -30.0);
    }
    panic!("no answer shows whole");
}

#[test]
fn what_a_person_reads_stays_as_calls_come_and_as_the_last_is_decided() {
    for size in SMALL {
        with(&[]);
        let mut window = opened(size);
        assert!(!is_whole(&window));
        wheel(&mut window, -600.0);
        let (said, top) = read_one(&mut window);
        // But for less than a pixel, by which nothing seems to move.
        let stays = |window: &Shown| {
            let now = support::painted(window, &said);
            now.is_some_and(|it| (it.top - top).abs() < 1.0)
        };
        turned(&mut window, &two().pending);
        assert!(is_whole(&window), "{size:?}");
        assert!(stays(&window), "{size:?}: they came");
        turned(&mut window, &[]);
        assert!(!is_whole(&window));
        assert!(stays(&window), "{size:?}: they went");
    }
}

/// At the very top there is nothing further up to hold on to: the session begins there as they come, and what is read then
/// stays as they go.
#[test]
fn who_reads_the_top_as_calls_come_reads_on_there_as_they_go() {
    for size in SMALL {
        with(&[]);
        let mut window = opened(size);
        wheel(&mut window, -1.0e6);
        turned(&mut window, &two().pending);
        let (said, top) = first_read(&window).unwrap();
        turned(&mut window, &[]);
        let now = support::painted(&window, &said).unwrap().top;
        assert!((now - top).abs() < 1.0, "{size:?}: {now}, not {top}");
        assert!(!is_whole(&window));
    }
}

#[test]
fn who_follows_the_end_is_led_to_the_call_and_follows_on_after_it() {
    for size in SMALL {
        with(&[]);
        let mut window = opened(size);
        assert!(support::painted(&window, "Answer number 20.").is_some());
        turned(&mut window, &two().pending);
        let first = Id::Region(Region::Ask(call(&window, 31)));
        let listed = support::whole(&window, &Id::Region(Region::Listed));
        let card = support::extent(&window, &first);
        assert!(listed.contains(card.corner()), "{size:?}: {card:?}");
        // They read to the button that sends, under which the message to send stands.
        let last = deny(&window, 32);
        go_to(&mut window, &last);
        window.rest();
        in_view(&window, &last);
        turned(&mut window, &[]);
        // They go on from what says that the calls are gone, by a press elsewhere.
        window.click(Point::new(2.0, 2.0));
        window.stand();
        let last = support::painted(&window, "Answer number 20.").unwrap();
        let view = support::shows(&window, &Id::Region(Region::Conversation));
        assert!(last.bottom <= view.bottom, "{size:?}: {last:?} in {view:?}");
    }
}

/// The window is made lower and higher over the bound.
#[test]
fn what_a_person_reads_stays_as_the_window_crosses_the_bound() {
    with(&two().pending);
    let mut window = opened((390.0, 560.0, TextSize::Regular));
    assert!(!is_whole(&window));
    wheel(&mut window, -900.0);
    let (said, top) = first_read(&window).unwrap();
    for (height, whole) in [(530.0, true), (560.0, false), (530.0, true)] {
        window.resize((390.0, height));
        rest(&mut window);
        assert_eq!(is_whole(&window), whole);
        let now = support::painted(&window, &said).unwrap().top;
        assert!((now - top).abs() < 1.0, "at {height}: {now}, not {top}");
    }
}

/// Each call is read whole before what decides it, what belongs to a decision comes before its buttons, and the message to send
/// comes after them all.
#[test]
fn a_call_shows_whole_over_its_buttons_and_the_message_to_send_comes_last() {
    for size in SMALL {
        with(&two().pending);
        let mut window = opened(size);
        // As high as all of it, so that every place is known.
        let text = window.app().app.theme().text;
        let ids = |window: &Shown| {
            [31, 32].map(|it| {
                let call = call(window, it);
                let given = Region::AskedPart(call, mikoshi_screens::screen::AskedPart::Given);
                let own = [
                    InView::Always,
                    InView::AddNote,
                    InView::Approve,
                    InView::Deny,
                ];
                (Id::Region(given), own.map(|it| Id::View(it(call))))
            })
        };
        let listed = support::whole(&window, &Id::Region(Region::Listed));
        let [(long, _), _] = ids(&window);
        assert!(support::extent(&window, &long).height() > listed.height());
        let mut last = f32::NEG_INFINITY;
        for (given, own) in ids(&window) {
            for id in &own {
                go_to(&mut window, id);
                window.rest();
                in_view(&window, id);
            }
            let given = support::extent(&window, &given);
            let [always, note, approve, deny] = own.map(|it| support::extent(&window, &it));
            assert!(given.bottom <= always.top && always.top - given.bottom < 6.0 * text);
            assert!(always.bottom <= approve.top && note.bottom <= approve.top);
            assert!(approve.top <= deny.top);
            last = deny.bottom;
        }
        go_to(&mut window, &MESSAGE);
        window.rest();
        let message = support::extent(&window, &MESSAGE);
        assert!(message.top > last - listed.height());
    }
}

/// Where each control shows that a press may be on.
pub(super) fn places(window: &Shown) -> Vec<(Id, Rect)> {
    let drawn = window.app().page();
    let ids = drawn.ids().into_iter().map(|(_, id)| id);
    let ids = ids.filter(|id| matches!(id, Id::View(_) | Id::More));
    let ids = ids.filter(|id| !support::is_gone(window, id) && !support::is_away(window, id));
    let all = ids
        .map(|id| (support::shows(window, &id), id))
        .map(|(at, id)| (id, at));
    all.collect()
}

/// A press that is held as the calls come, or has just ended: nothing moves until no second press can come, and each acts on
/// what it lay on.
#[test]
fn nothing_moves_under_a_press_as_calls_come_or_go() {
    // The dialog, or the menu where there is no room for the action itself.
    let is_asked = |window: &Shown| {
        let mut places = window.app().places().filter(|it| *it.0 == Id::More);
        support::state(window).dialog().is_some() || places.nth(1).is_some()
    };
    for size in SMALL {
        for comes in [true, false] {
            let calls = two().pending;
            let (before, after): (&[String], &[String]) = match comes {
                true => (&[], &calls),
                false => (&calls, &[]),
            };
            with(before);
            let mut window = opened(size);
            let asks = match support::actions(&window).0.contains(&DELETE) {
                true => DELETE,
                false => Id::More,
            };
            go_to(&mut window, &asks);
            window.rest();
            let at = support::shows(&window, &asks).center();
            let shown = places(&window);
            window.point(at);
            window.button(at, false, true);
            window.frame();
            with(after);
            let feed = window.app_mut().app.feed_mut();
            feed.state.run(Command::Reload).unwrap();
            for _ in 0..40 {
                window.frame();
            }
            // The message to send may stand lower by then, by what the line over it says now.
            let is_at = |held: &(Id, Rect)| shown.iter().any(|it| it.0 == held.0);
            let held = places(&window);
            assert!(held.iter().all(is_at), "{size:?}, {comes}: {held:?}");
            let own = |places: &[(Id, Rect)]| places.iter().find(|it| it.0 == asks).cloned();
            assert_eq!(own(&held), own(&shown), "{size:?}, {comes}");
            window.button(at, false, false);
            window.frame();
            assert!(is_asked(&window), "{size:?}, {comes}: it is a click on it");
            press(&mut window, Key::Escape);
            assert!(!is_asked(&window), "{size:?}, {comes}");
            assert_eq!([31, 32].map(|it| chosen(&window, it)), [None; 2]);
            window.rest();
            assert_eq!(is_whole(&window), comes, "{size:?}: and then it turns");
        }
    }
}

/// Who is typing a message goes on in the same field, which stays in view, and reads over it that the answer waits.
#[test]
fn a_call_that_comes_while_a_person_types_leaves_them_their_field_and_says_so() {
    for size in SMALL {
        with(&[]);
        let mut window = opened(size);
        go_to(&mut window, &MESSAGE);
        window.text("And th");
        rest(&mut window);
        turned(&mut window, &two().pending);
        assert!(is_whole(&window));
        in_view(&window, &MESSAGE);
        window.text("en?");
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(&MESSAGE));
        assert_eq!(window.app().app.state().draft(), "And then?");
        in_view(&window, &MESSAGE);
        let said = "The answer waits for your decisions.";
        assert!(says(&window, said), "{size:?}");
        let standing = support::whole(&window, &Id::Region(Region::Standing));
        assert!(standing.bottom <= support::whole(&window, &MESSAGE).top);
        // Once they have stopped, what stands beside the tabs leads them to it, by the keyboard too.
        let to_calls = Id::Region(Region::NextCall);
        for by_key in [false, true] {
            go_to(&mut window, &MESSAGE);
            window.rest();
            if by_key {
                go_to(&mut window, &to_calls);
                press(&mut window, Key::Enter);
            } else {
                window.click(support::whole(&window, &to_calls).center());
            }
            window.rest();
            let first = Id::Region(Region::Ask(call(&window, 31)));
            let listed = support::whole(&window, &Id::Region(Region::Listed));
            assert!(listed.contains(support::extent(&window, &first).corner()));
            assert_eq!(
                window.app().focus(),
                Some(&first),
                "{size:?}, {by_key}: before what they choose"
            );
            assert_eq!(chosen(&window, 31), None);
        }
        assert_eq!(window.app().app.state().draft(), "And then?");
        // Who has the field and typed nothing is led to the call.
        with(&[]);
        let mut window = opened(size);
        go_to(&mut window, &MESSAGE);
        turned(&mut window, &two().pending[..1]);
        let first = Id::Region(Region::Ask(call(&window, 31)));
        let listed = support::whole(&window, &Id::Region(Region::Listed));
        assert!(listed.contains(support::extent(&window, &first).corner()));
        assert!(!is_there(&window, &to_calls), "{size:?}: nor needs more");
    }
}
