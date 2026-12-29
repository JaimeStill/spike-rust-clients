//! Calls that come, go, or take each other's place as a person presses beneath them: what lies there is compared by its place,
//! until no second press of a double click can come any more.

use super::whole::{MESSAGE, SMALL, opened, places, with};
use super::*;
use mikoshi_state::focus::{Act, InPane};
use mikoshi_state::settings::Layout;
use native_interface::aria::Node;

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
/// pressed as it is let go.
#[test]
fn a_press_under_which_the_layout_changes_is_for_nothing_that_came_there() {
    let layouts = [Layout::Standard, Layout::Places];
    let mut tried = 0;
    for size in sizes() {
        with(&[short(31, "c1"), short(32, "c2")]);
        let mut window = opened(size);
        choose(&mut window, 31, true);
        go_to(&mut window, &MESSAGE);
        window.text("half a");
        rest(&mut window);
        let shows = layouts.map(|layout| {
            support::lay_out(&mut window, layout);
            rest(&mut window);
            all_places(&window)
        });
        let before = stands(&window);
        for (from, to) in [(0, 1), (1, 0)] {
            for (id, place) in &shows[from] {
                let at = place.center();
                let mut others = shows[to].iter().filter(|it| it.1.contains(at));
                if !others.any(|it| it.0 != *id) {
                    continue;
                }
                support::lay_out(&mut window, layouts[from]);
                rest(&mut window);
                window.point(at);
                window.button(at, false, true);
                window.frame();
                support::lay_out(&mut window, layouts[to]);
                window.frame();
                window.button(at, false, false);
                rest(&mut window);
                assert_eq!(stands(&window), before, "{size:?} {id:?}");
                tried += 1;
            }
        }
    }
    assert!(tried > 0, "nothing came to lie where another control was");
}

/// On a phone the contexts lie over all of the window, and the call under them is painted in no frame. As they close it stands
/// where it did, and it is new to who sees it: its half second begins then, for a click and for a key, one that was held over
/// the closing among them.
#[test]
fn a_call_that_comes_back_from_under_the_contexts_takes_no_press_at_once() {
    let close = Id::Pane(InPane::Close);
    for size in [SMALL[0], SMALL[1], (390.0, 844.0, TextSize::Regular)] {
        for (closes, held) in [(Key::Escape, false), (Key::Enter, true), (Key::Space, true)] {
            let case = format!("{size:?}, {closes:?}");
            with(&[short(31, "c1"), short(32, "c2")]);
            let mut window = opened(size);
            go_to_approve(&mut window, 31);
            window.rest();
            let button = approve(&window, 31);
            let at = on_approve(&window, 31);
            let (stands, page) = (places(&window), told(&window, &button));
            assert!(page.is_some(), "{case}");
            press(&mut window, Key::Char('c'));
            window.rest();
            assert!(window.app().app.state().has_drawer(), "{case}");
            assert!(sees(&window, "Contexts") || sees(&window, "root"), "{case}");
            assert_eq!(told(&window, &button), None, "{case}: nor can a tool");
            assert!(!sees(&window, "Approve"), "{case}: nobody sees it");
            if held {
                support::go_to(&mut window, &close);
            }
            window.key(closes, Modifiers::NONE, true);
            window.frame();
            assert!(!window.app().app.state().shows_contexts(), "{case}");
            assert_eq!(window.app().focus(), Some(&button), "{case}");
            for _ in 0..3 {
                window.key(closes, Modifiers::NONE, true);
                window.frame();
            }
            assert_eq!(places(&window), stands, "{case}: it is where it was");
            window.key(closes, Modifiers::NONE, false);
            window.click(at);
            assert_eq!(chosen(&window, 31), None, "{case}: a click");
            press(&mut window, Key::Enter);
            assert_eq!(chosen(&window, 31), None, "{case}: a key");
            window.rest();
            assert_eq!(
                told(&window, &button),
                page,
                "{case}: a tool hears what it did"
            );
            press(&mut window, Key::Enter);
            assert_eq!(chosen(&window, 31), Some(true), "{case}: then it does");
            assert_eq!(posts(&window), [], "{case}");
        }
    }
}

/// The key that closes the contexts and the next one can come before one frame. The call has the focus again by then, and nobody has
/// seen it yet.
#[test]
fn a_key_in_the_frame_in_which_the_contexts_close_chooses_nothing() {
    for (size, next) in [(SMALL[0], Key::Enter), (SMALL[1], Key::Space)] {
        let case = format!("{size:?}, {next:?}");
        with(&[short(31, "c1"), short(32, "c2")]);
        let mut window = opened(size);
        go_to_approve(&mut window, 31);
        window.rest();
        let button = approve(&window, 31);
        press(&mut window, Key::Char('c'));
        window.rest();
        assert!(window.app().app.state().shows_contexts(), "{case}");
        for key in [Key::Escape, next] {
            for is_down in [true, false] {
                window.key(key, Modifiers::NONE, is_down);
            }
        }
        window.frame();
        assert!(!window.app().app.state().shows_contexts(), "{case}");
        assert_eq!(window.app().focus(), Some(&button), "{case}");
        assert_eq!(chosen(&window, 31), None, "{case}");
        window.rest();
        assert_eq!(chosen(&window, 31), None, "{case}: nor later");
        press(&mut window, next);
        assert_eq!(chosen(&window, 31), Some(true), "{case}: then it does");
        assert_eq!(posts(&window), [], "{case}");
    }
}

/// An answer goes on under the contexts, and is there as they close: only what is painted waits.
#[test]
fn an_answer_that_streams_under_the_contexts_is_there_as_they_close() {
    with(&[short(31, "c1")]);
    let mut window = opened((390.0, 844.0, TextSize::Regular));
    go_to_approve(&mut window, 31);
    window.rest();
    window.click(on_approve(&window, 31));
    let [(post, _)] = &posts(&window)[..] else {
        panic!("it sends");
    };
    press(&mut window, Key::Char('c'));
    window.frame();
    assert!(window.app().app.state().has_drawer());
    let ended = Heard::Update(Update::Ended(Ending::Done));
    with(&[]);
    hears(&mut window, post, [Heard::Started, ended]);
    window.rest();
    assert!(!sees(&window, "And?"), "nobody sees the chat meanwhile");
    press(&mut window, Key::Escape);
    window.rest();
    assert_eq!(shown(&window), 0, "the call is gone with its answer");
    assert_eq!(posts(&window), []);
}

/// Whether anything shows of a text that has these words in it.
fn sees(window: &Shown, words: &str) -> bool {
    let mut texts = support::texts(window).filter(|it| it.text.contains(words));
    texts.any(|it| {
        let shown = it.rect.cut(&it.clip);
        shown.width() > 0.0 && shown.height() > 0.0
    })
}

/// What a tool hears of the button, where it can reach it.
fn told(window: &Shown, id: &Id) -> Option<Node> {
    let view = support::heard(window, &Id::Region(Region::View)).unwrap();
    support::heard(window, id).filter(|_| !view.hidden)
}
