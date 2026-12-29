//! Calls that come, go, or take each other's place as a person presses beneath them: what lies there is compared by its place,
//! until no second press of a double click can come any more.

use super::whole::{MESSAGE, SMALL, opened, places, with};
use super::*;
use mikoshi_state::focus::Act;
use mikoshi_state::settings::Layout;

/// Both small ones, and a window that has room for all.
fn sizes() -> [(f32, f32, TextSize); 3] {
    [SMALL[0], SMALL[1], (1280.0, 800.0, TextSize::Regular)]
}

/// Has the session read again, with other calls, while a press goes on.
fn becomes_under(window: &mut Shown, calls: &[String]) {
    with(calls);
    let feed = window.app_mut().app.feed_mut();
    feed.state.run(Command::Reload).unwrap();
    for _ in 0..3 {
        window.frame();
    }
}

fn hears(window: &mut Shown, post: &Listen, heard: impl IntoIterator<Item = Heard>) {
    for heard in heard {
        window.app_mut().app.feed_mut().state.hear(post, heard);
    }
}

/// Where the button is that approves a call.
fn on_approve(window: &Shown, number: u32) -> Point {
    support::shows(window, &approve(window, number)).center()
}

/// Short ones, so that all of them can show at once.
fn short(number: u32, call: &str) -> String {
    pending(&numbered(number), call, "search", r#"{"query":"ghost"}"#)
}

/// The calls that an app declares, by their numbers.
fn shown(window: &Shown) -> usize {
    let page = window.app().page();
    let ids = page.ids().into_iter();
    ids.filter(|(_, id)| matches!(id, Id::Region(Region::Ask(_))))
        .count()
}

#[test]
fn a_double_click_on_what_sends_is_for_nothing_else_where_its_answer_comes_within_it() {
    for size in sizes() {
        with(&[short(31, "c1")]);
        let mut window = opened(size);
        go_to_approve(&mut window, 31);
        window.rest();
        let at = on_approve(&window, 31);
        window.click(at);
        let [(post, _)] = &posts(&window)[..] else {
            panic!("{size:?}: the first sends");
        };
        // Stop goes from beside the message by itself, as the answer ends.
        let places = |window: &Shown| {
            let stops =
                |id: &Id| matches!(id, Id::View(InView::Message | InView::Send | InView::Stop));
            let all = places(window).into_iter();
            all.filter(|it| !stops(&it.0)).collect::<Vec<_>>()
        };
        let shows = places(&window);
        hears(&mut window, post, [Heard::Started]);
        hears(
            &mut window,
            post,
            [Heard::Update(Update::Ended(Ending::Done))],
        );
        becomes_under(&mut window, &[]);
        assert_eq!(chosen(&window, 31), None, "{size:?}: it is decided");
        assert_eq!(places(&window), shows, "{size:?}: and nothing moves");
        window.click(at);
        assert_eq!(places(&window), shows, "{size:?}: nor by the second");
        assert_eq!(posts(&window), []);
        window.rest();
        assert_eq!(shown(&window), 0, "{size:?}: then it goes");
    }
}

#[test]
fn a_call_that_comes_under_a_held_approve_shows_once_that_is_over() {
    for size in sizes() {
        with(&[short(31, "c1")]);
        let mut window = opened(size);
        go_to_approve(&mut window, 31);
        window.rest();
        let at = on_approve(&window, 31);
        window.point(at);
        window.button(at, false, true);
        window.frame();
        let shows = places(&window);
        becomes_under(&mut window, &[short(31, "c1"), short(32, "c2")]);
        for _ in 0..40 {
            window.frame();
        }
        assert_eq!(chosen(&window, 32), None, "{size:?}: it has come");
        assert_eq!(places(&window), shows, "{size:?}: and moves nothing");
        window.button(at, false, false);
        window.frame();
        assert_eq!(
            chosen(&window, 31),
            None,
            "{size:?}: nor is it for the first"
        );
        window.click(at);
        assert_eq!(
            posts(&window),
            [],
            "{size:?}: who hasn't seen it sends nothing"
        );
        assert_eq!((shown(&window), places(&window)), (1, shows), "{size:?}");
        window.rest();
        assert_eq!(shown(&window), 2, "{size:?}: then it shows");
        assert_eq!(posts(&window), [], "{size:?}");
        assert_eq!(chosen(&window, 32), None, "{size:?}");
    }
}

#[test]
fn a_double_click_on_approve_chooses_on_no_call_that_took_the_place_of_the_first() {
    for size in sizes() {
        let other = short(34, "c4");
        with(&[short(31, "c1"), other.clone()]);
        let mut window = opened(size);
        go_to_approve(&mut window, 31);
        window.rest();
        let at = on_approve(&window, 31);
        window.click(at);
        assert_eq!(chosen(&window, 31), Some(true));
        let shows = places(&window);
        becomes_under(&mut window, &[short(33, "c1"), other]);
        assert_eq!(places(&window), shows, "{size:?}: the first still stands");
        window.click(at);
        assert_eq!(chosen(&window, 33), None, "{size:?}");
        assert_eq!(places(&window), shows, "{size:?}");
        window.rest();
        assert_eq!(chosen(&window, 33), None, "{size:?}");
        // Who has seen it chooses on it.
        go_to_approve(&mut window, 33);
        window.rest();
        window.click(on_approve(&window, 33));
        assert_eq!(chosen(&window, 33), Some(true), "{size:?}");
    }
}

/// A person presses beneath the calls as the last of them is decided, as from another window.
#[test]
fn nothing_beneath_the_calls_moves_under_a_press_as_the_last_is_decided() {
    for size in sizes() {
        for is_composer in [true, false] {
            with(&[]);
            let mut window = opened(size);
            let screen = &mut window.app_mut().app;
            screen.ask(Command::Write(Field::Message, "Go on".to_owned()));
            let send = screen.state().control(&Focus::View(InView::Send)).unwrap();
            screen.ask(send.kind.click().unwrap().clone().unwrap());
            let is_post = |it: &Listen| matches!(it.source, Source::Message(..));
            let mut listens = window.app().app.state().listens().into_iter();
            let post = listens.find(is_post).unwrap();
            // What isn't sent comes back to the field, where nothing else is written.
            let more = Command::Write(Field::Message, "half a".to_owned());
            window.app_mut().app.ask(more);
            let lost = Trouble::Failed(Error::Service(native_core::error::Error::Timeout));
            hears(&mut window, &post, [Heard::Refused(lost)]);
            rest(&mut window);
            let unsent = window.app().app.state().unsent().next().unwrap().id();
            with(&[short(31, "c1")]);
            reload(&mut window);
            window.rest();
            let on = match is_composer {
                true => MESSAGE,
                false => Id::View(InView::Unsent(unsent, Act::Copy)),
            };
            go_to(&mut window, &on);
            window.rest();
            let at = support::shows(&window, &on).center();
            window.point(at);
            window.button(at, false, true);
            window.frame();
            let shows = places(&window);
            assert!(shows.iter().any(|it| it.1.contains(at)));
            becomes_under(&mut window, &[]);
            let case = format!("{size:?}, {is_composer}");
            assert_eq!(chosen(&window, 31), None, "{case}");
            assert_eq!(places(&window), shows, "{case}");
            window.button(at, false, false);
            window.frame();
            window.click(at);
            assert_eq!(places(&window), shows, "{case}: nor under the second");
            assert_eq!(window.app().focus(), Some(&on), "{case}");
            window.rest();
            // One in view says so then, until they press once more.
            window.click(at);
            window.stand();
            assert_eq!(shown(&window), 0, "{case}: then it goes");
        }
    }
}

/// All that a press here can change: what is decided and written, what was sent, and where the person is.
fn stands(window: &Shown) -> String {
    let state = window.app().app.state();
    let chat = state.shown_chat().unwrap();
    let chosen = [31, 32].map(|it| chat.chosen(call(window, it)));
    let open = (
        state.dialog().is_some(),
        state.shows_notices(),
        state.shows_contexts(),
    );
    let sent = posts(window);
    format!(
        "{chosen:?} {:?} {sent:?} {open:?} {}",
        state.draft(),
        state.location()
    )
}

/// Every control that shows, in whichever part.
fn all_places(window: &Shown) -> Vec<(Id, Rect)> {
    let ids = window.app().page().ids().into_iter().map(|(_, id)| id);
    let ids = ids.filter(|id| !matches!(id, Id::Region(_)));
    let ids = ids.filter(|id| !support::is_gone(window, id) && !support::is_away(window, id));
    ids.map(|id| (id.clone(), support::shows(window, &id)))
        .collect()
}

/// A person tries the other layout, and goes back, with one call approved, the note on another and a message half written.
/// All of it stays, and so does what each button is for.
#[test]
fn what_was_chosen_and_written_stays_as_the_layout_changes() {
    for size in sizes() {
        with(&[short(31, "c1"), short(32, "c2")]);
        let mut window = opened(size);
        choose(&mut window, 31, true);
        let note = Command::Write(Field::Note(call(&window, 32)), "not".to_owned());
        window.app_mut().app.ask(note);
        go_to(&mut window, &MESSAGE);
        window.text("half a");
        rest(&mut window);
        let before = stands(&window);
        for layout in [Layout::Places, Layout::Standard] {
            support::lay_out(&mut window, layout);
            rest(&mut window);
            assert_eq!(stands(&window), before, "{size:?} {layout:?}");
            assert_eq!(window.app().focus(), Some(&MESSAGE));
            // A press on a call's button, where it shows now, is for that call alone.
            let other = deny(&window, 31);
            go_to(&mut window, &other);
            window.stand();
            window.click(support::shows(&window, &other).center());
            rest(&mut window);
            let now = [31, 32].map(|it| chosen(&window, it));
            assert_eq!(now, [Some(false), None]);
            choose(&mut window, 31, true);
            go_to(&mut window, &MESSAGE);
            rest(&mut window);
            assert_eq!(stands(&window), before, "{size:?} {layout:?}");
        }
    }
}

/// The layout changes with a button of the pointer down, as by the settings of another window: what comes to lie there isn't
/// pressed as it is let go. A call that waits may stay where it is meanwhile, and then the press is still for it.
#[test]
fn a_press_under_which_the_layout_changes_is_for_nothing_that_came_there() {
    let layouts = [Layout::Standard, Layout::Places];
    let (mut tried, mut stayed) = (0, 0);
    for size in sizes() {
        with(&[short(31, "c1"), short(32, "c2")]);
        let mut window = opened(size);
        choose(&mut window, 31, true);
        go_to(&mut window, &MESSAGE);
        window.text("half a");
        rest(&mut window);
        let before = stands(&window);
        // Where the last press left the view, it is brought back to this.
        let begin = |window: &mut Shown, layout| {
            support::lay_out(window, layout);
            go_to(window, &MESSAGE);
            rest(window);
            all_places(window)
        };
        let shows = layouts.map(|layout| begin(&mut window, layout));
        for (from, to) in [(0, 1), (1, 0)] {
            for (id, place) in &shows[from] {
                let at = place.center();
                let own =
                    |all: &[(Id, Rect)]| all.iter().any(|it| it.0 == *id && it.1.contains(at));
                let is_other = |all: &[(Id, Rect)]| {
                    let mut others = all.iter().filter(|it| it.0 != *id);
                    others.any(|it| it.1.contains(at))
                };
                if !is_other(&shows[to]) {
                    continue;
                }
                assert!(
                    own(&begin(&mut window, layouts[from])),
                    "{size:?} {id:?} isn't there"
                );
                window.point(at);
                window.button(at, false, true);
                window.frame();
                support::lay_out(&mut window, layouts[to]);
                window.frame();
                let lies = all_places(&window);
                let is_own = own(&lies);
                // Theirs is still under the pointer: they let go elsewhere.
                let ends = if is_own { Point::new(1.0, 1.0) } else { at };
                window.point(ends);
                window.button(ends, false, false);
                rest(&mut window);
                assert_eq!(stands(&window), before, "{size:?} {id:?}");
                tried += usize::from(is_other(&lies));
                stayed += usize::from(is_own);
            }
        }
    }
    assert!(tried > 5, "another came to lie there in {tried} only");
    assert!(stayed > 0, "nothing stayed where it was");
}
