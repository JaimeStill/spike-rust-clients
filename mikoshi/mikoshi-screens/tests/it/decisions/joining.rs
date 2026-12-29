//! Calls that come, go or take another's place shortly before a press: whatever a person presses, and however, chooses on
//! nothing whose choice hadn't stood at that place for long enough to be seen.

use super::whole::{opened, places, with};
use super::*;
use mikoshi_domain::id::SubagentId;
use mikoshi_screens::screen::SEEN;
use mikoshi_state::command::Choice;
use native_components::tokens::Scheme;

/// How long a choice has to have stood, in seconds.
const STOOD: f64 = 0.5;
/// How long a frame lasts here.
const FRAME: f64 = 0.016;

fn sizes() -> [(f32, f32, TextSize); 6] {
    let (regular, largest) = (TextSize::Regular, TextSize::Largest);
    [
        (1280.0, 900.0, regular),
        (1280.0, 720.0, regular),
        (390.0, 844.0, regular),
        (1280.0, 900.0, largest),
        (1280.0, 720.0, largest),
        (390.0, 844.0, largest),
    ]
}

/// How a person presses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    One,
    Two,
    Finger,
    /// A finger that goes down before the window gets another size, as where a phone is turned, and up after.
    Turned,
    Key(Key),
}

/// The ways that one test of a rule's words needs, and how long after a change they press: before the half second is over, and
/// after. When a press counts, and by each way of pressing, is tested in any order in `native-interaction`.
const WAYS: [By; 2] = [By::One, By::Key(Key::Space)];
const WAITS: [f64; 2] = [0.3, 0.7];

/// A call that takes this many lines, to read before its choice.
fn lasting(number: u32, name: &str, lines: usize) -> String {
    let lines = (0..lines).map(|at| format!(r#""clause_{at}":"word""#));
    let given = format!("{{{}}}", lines.collect::<Vec<_>>().join(","));
    pending(&numbered(number), name, "extract", &given)
}

fn pass(window: &mut Shown, seconds: f64) {
    for _ in 0..(seconds / FRAME).round() as usize {
        window.frame();
    }
}

/// Has other calls wait, as the client hears it.
fn become_now(window: &mut Shown, calls: &[String]) {
    with(calls);
    let feed = window.app_mut().app.feed_mut();
    feed.state.run(Command::Reload).unwrap();
    window.frame();
}

/// Where the button is that approves a call.
fn on_approve(window: &Shown, number: u32) -> Point {
    support::shows(window, &approve(window, number)).center()
}

/// Where what is a call's own stands.
fn of_call(window: &Shown, number: u32) -> Vec<(Id, Rect)> {
    let own = [approve(window, number), deny(window, number)];
    let all = places(window).into_iter();
    all.filter(|(id, _)| own.contains(id)).collect()
}

/// Whether anything shows of a call that may wait no more.
fn shows(window: &Shown, call: CallNumber) -> bool {
    is_there(window, &Id::Region(Region::Ask(call)))
}

/// Both stand where the other does, but for how a place is rounded.
#[track_caller]
fn same(now: &[(Id, Rect)], then: &[(Id, Rect)], case: &str) {
    assert_eq!(now.len(), then.len(), "{case}");
    for ((id, is), (of, was)) in now.iter().zip(then) {
        let is_near = (is.top - was.top).abs() < 1.0 && (is.left - was.left).abs() < 1.0;
        assert!(id == of && is_near, "{case}: {id:?} at {is:?}, not {was:?}");
    }
}

/// A window whose first call waits, with the pointer and the focus on its Approve.
fn aimed(size: (f32, f32, TextSize), calls: &[String], number: u32) -> (Shown, Point) {
    with(calls);
    let mut window = opened(size);
    go_to_approve(&mut window, number);
    window.rest();
    let at = on_approve(&window, number);
    window.point(at);
    window.stand();
    (window, at)
}

/// Whether a key on this brings it into view, and presses nothing: as nothing of it shows, or less of what can't be taken back than
/// all of it, or than the view has room for with a ring around it.
fn brings(window: &Shown, id: &Id) -> bool {
    let is_final = window.app().page().find(id).is_some_and(|it| it.is_final);
    let Some(all) = window.app().extent(id).filter(|_| is_final) else {
        return support::is_away(window, id);
    };
    let most = view(window).height() - 10.0;
    let mut places = window.app().places().filter(|it| it.0 == id);
    !places.any(|it| it.1.width() >= 1.0 && it.1.height() > all.height().min(most) - 1.1)
}

/// Presses, with the calls changed to these a time before that. Returns whether the press met an Approve that showed.
fn presses(window: &mut Shown, at: Point, by: By, calls: &[String], wait: f64) -> bool {
    become_now(window, calls);
    pass(window, wait);
    let is_met = window.app().places().any(|(id, place, _)| {
        let is_there = match by {
            By::Key(_) => window.app().focus() == Some(id) && !brings(window, id),
            _ => place.contains(at),
        };
        matches!(id, Id::View(InView::Approve(_))) && is_there
    });
    match by {
        By::Key(key) => window.press(key, Modifiers::NONE),
        _ => window.click(at),
    }
    window.frame();
    is_met
}

#[test]
fn a_call_that_joins_another_moves_nothing_and_no_press_on_that_sends_or_is_for_it() {
    for size in sizes() {
        for wait in WAITS {
            for by in WAYS {
                let case = format!("{size:?}, {wait}, {by:?}");
                let first = lasting(31, "c1", 2);
                let (mut window, at) = aimed(size, std::slice::from_ref(&first), 31);
                let stood = of_call(&window, 31);
                // The service names the new one first.
                let both = [lasting(32, "c2", 2), first];
                presses(&mut window, at, by, &both, wait);
                same(&of_call(&window, 31), &stood, &format!("{case}: it moved"));
                // It said that it sends, and is only kept now: that is another button, which has to have been seen.
                let is_seen = wait > STOOD;
                let expected = is_seen.then_some(true);
                assert_eq!(chosen(&window, 31), expected, "{case}");
                assert_eq!(chosen(&window, 32), None, "{case}");
                rest(&mut window);
                same(&of_call(&window, 31), &stood, &format!("{case}: later"));
                assert_eq!(posts(&window), [], "{case}");
            }
        }
    }
}

/// The top of a call, where any of it is in view.
fn top(window: &Shown, number: u32) -> Option<f32> {
    let ask = Id::Region(Region::Ask(call(window, number)));
    let is_drawn = !support::is_gone(window, &ask) && !support::is_away(window, &ask);
    is_drawn.then(|| support::extent(window, &ask).top)
}

/// No other choice comes to stand where one stood as a person looks there: the call that is gone keeps its room and says so, and
/// the new one stands beneath it, where nothing that they press moves it.
#[test]
fn a_call_that_takes_another_s_place_stands_beneath_it_and_no_press_on_that_is_for_it() {
    for size in sizes() {
        for wait in WAITS {
            for by in WAYS {
                let case = format!("{size:?}, {wait}, {by:?}");
                let (mut window, at) = aimed(size, &[lasting(31, "c1", 2)], 31);
                let first = call(&window, 31);
                let place = support::shows(&window, &approve(&window, 31));
                presses(&mut window, at, by, &[lasting(33, "c1", 2)], wait);
                // While a second press can come, nothing shows of it.
                pass(&mut window, native_surface::DOUBLE_CLICK + 0.1);
                let there = top(&window, 33);
                // Space scrolls by a page where nothing is left to press, and that is by the person's own hand.
                let is_scrolled = by == By::Key(Key::Space);
                let is_beneath = is_scrolled || there.is_none_or(|it| it >= place.bottom);
                assert!(is_beneath, "{case}: {there:?}, {place:?}");
                assert_eq!(chosen(&window, 33), None, "{case}");
                // Again and again, as whoever sees nothing come of it does.
                for _ in 0..if is_scrolled { 0 } else { 3 } {
                    pass(&mut window, 0.8);
                    window.click(at);
                    window.frame();
                    assert_eq!(chosen(&window, 33), None, "{case}, again");
                }
                rest(&mut window);
                let now = top(&window, 33);
                let is_same = now.is_some() == there.is_some()
                    && now.zip(there).is_none_or(|(a, b)| (a - b).abs() < 1.0);
                assert!(is_same, "{case}: it moved from {there:?} to {now:?}");
                let nothing_came_up = shows(&window, first) || there.is_some();
                assert!(nothing_came_up, "{case}");
                let second = approve(&window, 33);
                go_to(&mut window, &second);
                assert_eq!(posts(&window), [], "{case}");
                window.press(Key::Space, Modifiers::NONE);
                assert_eq!(chosen(&window, 33), Some(true), "{case}");
            }
        }
    }
}

/// What a call that is gone shows, and until when.
#[test]
fn a_call_that_is_gone_says_so_where_its_buttons_were_until_a_person_goes_on() {
    const WORDS: &str = "This call no longer waits.";
    // By a press, by a key, by scrolling it out of view, by an accessibility tool, and by leaving.
    for leaves in 0..5 {
        for size in sizes() {
            let case = format!("{size:?}, {leaves}");
            let (mut window, _) = aimed(size, &[lasting(31, "c1", 2)], 31);
            // With the reason for a denial, whose room it keeps too, or without.
            if leaves % 2 == 1 {
                add_note(&mut window, 31);
            }
            window.stand();
            let first = call(&window, 31);
            let own = [approve(&window, 31), deny(&window, 31)];
            let ask = Id::Region(Region::Ask(first));
            let stood = support::extent(&window, &ask);
            // Where the buttons were, which the person was about to press, or the reason, which they were writing.
            let over = match leaves % 2 {
                1 => {
                    let [over, note] = [InView::Always(first), InView::Note(first)]
                        .map(|it| support::extent(&window, &Id::View(it)));
                    Rect {
                        top: over.bottom,
                        ..note
                    }
                }
                _ => {
                    let [approve, deny] = own.each_ref().map(|id| support::extent(&window, id));
                    approve.join(deny)
                }
            };
            let place = Rect {
                left: stood.left,
                right: stood.right,
                ..over
            };
            become_now(&mut window, &[]);
            window.stand();
            window.rest();
            assert_eq!(support::extent(&window, &ask), stood, "{case}: its room");
            // A tool hears it with the name of the call, before all that it was given.
            let told = support::heard(&window, &ask).unwrap().description;
            assert_eq!(told.as_deref(), Some(WORDS), "{case}");
            let words = support::painted(&window, WORDS);
            let words = words.unwrap_or_else(|| panic!("{case}: it says nothing"));
            assert!(place.cut(&words) == words, "{case}: {words:?} in {place:?}");
            for id in &own {
                assert!(!is_there(&window, id), "{case}: {id:?} is left to press");
            }
            // Not by a press on itself, or by a key where the focus was left as it went.
            window.press(Key::Char('x'), Modifiers::NONE);
            window.stand();
            assert!(shows(&window, first), "{case}: it goes by a key there");
            window.click(support::shows(&window, &ask).center());
            window.stand();
            assert!(shows(&window, first), "{case}: it goes by a press on it");
            assert_eq!(support::extent(&window, &ask), stood, "{case}: it goes");
            match leaves {
                0 => window.click(Point::new(2.0, 2.0)),
                1 => {
                    support::go_to(&mut window, &Id::View(InView::Message));
                    window.press(Key::Char('x'), Modifiers::NONE);
                }
                2 => {
                    window.point(support::shows(&window, &ask).center());
                    for _ in 0..40 {
                        window.wheel(Wheel {
                            points: 200.0,
                            lines: 0.0,
                        });
                        window.frame();
                    }
                }
                3 => window.ask(Action::Click, node_id(&Id::View(InView::Message))),
                _ => {
                    let screen = &mut window.app_mut().app;
                    screen.ask(Command::Open(Location::Context(SHARE.parse().unwrap())));
                    window.frame();
                    window.app_mut().app.ask(Command::Back);
                }
            }
            window.stand();
            assert!(!shows(&window, first), "{case}: it stays");
        }
    }
}

/// The answer to a decision is lost, the call waits as before, and then it goes: it may have been the person's own decision. That is
/// said where the call stood, and stays there with nobody's doing.
#[test]
fn a_call_that_the_person_may_have_decided_says_so_where_it_stood() {
    const WORDS: &str = "This call no longer waits. Whether your choice decided it isn't known.";
    for size in sizes() {
        let calls = [lasting(31, "c1", 2), lasting(32, "c2", 2)];
        let (mut window, _) = aimed(size, &calls, 31);
        choose(&mut window, 32, true);
        go_to_approve(&mut window, 31);
        press(&mut window, Key::Enter);
        let post = posts(&window).remove(0).0;
        let lost = Trouble::Failed(Error::Service(native_core::error::Error::Timeout));
        let state = &mut window.app_mut().app.feed_mut().state;
        state.hear(&post, Heard::Refused(lost));
        // Each time that it is read they still wait.
        for _ in 0..4 {
            super::reload(&mut window);
        }
        go_to_approve(&mut window, 31);
        window.stand();
        let first = call(&window, 31);
        become_now(&mut window, &calls[1..]);
        for seconds in [0.0, 20.0] {
            pass(&mut window, seconds);
            window.stand();
            let ask = Id::Region(Region::Ask(first));
            let told = support::heard(&window, &ask).unwrap().description;
            assert_eq!(told.as_deref(), Some(WORDS), "{size:?}, {seconds}");
            assert!(says(&window, WORDS), "{size:?}, {seconds}");
        }
        assert_eq!(chosen(&window, 32), None, "{size:?}: it is asked again");
        assert_eq!(posts(&window), [], "{size:?}");
    }
}

/// Somebody impatient presses again and again where Approve was: another call as high never comes up under that.
#[test]
fn no_press_on_a_call_that_is_gone_ever_approves_another() {
    for size in sizes() {
        for by in WAYS {
            let case = format!("{size:?}, {by:?}");
            let calls = [31, 32, 33].map(|it| lasting(it, &format!("c{it}"), 2));
            let (mut window, at) = aimed(size, &calls, 31);
            presses(&mut window, at, by, &calls[1..], 0.05);
            for _ in 0..12 {
                pass(&mut window, 0.25);
                presses(&mut window, at, by, &calls[1..], 0.0);
                let others = [32, 33].map(|it| chosen(&window, it));
                assert_eq!(others, [None; 2], "{case}");
                assert_eq!(posts(&window), [], "{case}");
            }
        }
    }
}

/// Of a call that is far higher than the window no frame shows the end, or an Approve to press, before the person has gone there,
/// as the session opens.
#[test]
fn a_session_opens_at_the_top_of_a_very_long_call_from_the_first_frame_on() {
    with(&[lasting(31, "c1", 26_000)]);
    let sizes = [(1280.0, 720.0), (390.0, 720.0)];
    // The size it opens at, and the frame from which on it has the other, as where the desktop places it.
    let ways = [
        ((800.0, 600.0), 0),
        ((800.0, 600.0), 1),
        ((1024.0, 768.0), 2),
    ];
    let ways = ways
        .into_iter()
        .chain([((1280.0, 720.0), 99), ((390.0, 720.0), 99)]);
    for ((width, height), (opens, sizes_at)) in sizes
        .into_iter()
        .flat_map(|size| ways.clone().map(move |way| (size, way)))
    {
        let looks = (support::themes(), Scheme::Light);
        let mut window = support::opening_at(
            start(session(), TextSize::Regular),
            service as support::Answers,
            opens,
            looks,
        );
        let (mut shown, mut stood) = (0, None);
        for frame in 0..40 {
            if frame == sizes_at {
                window.resize((width, height));
                window.frame();
                stood = None;
            }
            let ids = window.app().page().ids().into_iter().map(|it| it.1);
            let ids: Vec<Id> = ids.collect();
            for id in ids {
                let case = format!("{width}, {opens:?} until {sizes_at}, {frame}");
                match id {
                    Id::Region(Region::Ask(_)) => {
                        let all = support::extent(&window, &id);
                        let shows = support::shows(&window, &id);
                        let is_top = (all.top - shows.top).abs() <= 1.0;
                        assert!(is_top, "{case}: {shows:?} of {all:?}");
                        let was = *stood.get_or_insert(all.top);
                        assert!((all.top - was).abs() <= 1.0, "{case}: {all:?}, not {was}");
                        let view = view(&window);
                        assert!(all.top - view.top < 60.0, "{case}: {all:?} in {view:?}");
                        shown += 1;
                    }
                    Id::View(InView::Approve(_) | InView::Deny(_)) => {
                        assert!(support::is_away(&window, &id), "{case}: its buttons show");
                    }
                    _ => {}
                }
            }
            window.frame();
        }
        assert!(shown > 30, "{width}: it shows in {shown} frames");
    }
}

/// A session that opens with a waiting call shows its title whole beneath what stands over the view, from the first frame on:
/// also as the window gets its size after it has opened, as one does that a desktop places, or its fonts come late.
#[test]
fn a_session_opens_with_the_whole_title_of_the_call_in_view() {
    with(&[lasting(31, "c1", 60)]);
    let title = |window: &Shown| {
        let ask = Id::Region(Region::Ask(call(window, 31)));
        let all = support::extent(window, &ask);
        let shown = support::painted(window, "extract")?;
        let view = view(window);
        let is_whole = shown.top >= view.top && shown.bottom <= view.bottom;
        (all.top - view.top >= -0.5 && is_whole).then_some(all.top - view.top)
    };
    for text in [TextSize::Regular, TextSize::Largest] {
        for is_late in [false, true] {
            for (first, then) in [
                (720.0, 720.0),
                (720.0, 844.0),
                (720.0, 6000.0),
                (844.0, 600.0),
            ] {
                let case = format!("{text:?}, {is_late}, {first}, {then}");
                let mut window = support::opening_at(
                    start(session(), text),
                    service as support::Answers,
                    (390.0, first),
                    (support::themes(), Scheme::Light),
                );
                if calls_at(&window).is_empty() {
                    // It was read as that frame was painted.
                    window.frame();
                }
                assert!(title(&window).is_some(), "{case}: at first");
                window.resize((390.0, then));
                if is_late {
                    window.change_fonts();
                }
                for frame in 0..40 {
                    window.frame();
                    let is_whole = title(&window).is_some();
                    assert!(is_whole, "{case}: {frame} after");
                }
            }
        }
    }
}

/// A call whose title a person has in view low in it, under the end of another, shows that still where the window is made lower.
#[test]
fn a_call_low_in_view_shows_its_title_in_a_lower_window_too() {
    for width in [1280.0, 390.0] {
        for lower in [620.0, 660.0, 700.0, 740.0] {
            let case = format!("{width}, {lower}");
            with(&[lasting(31, "c1", 12), lasting(32, "c2", 60)]);
            let mut window = opened((width, 900.0, TextSize::Regular));
            window.stand();
            let [first, second] = [31, 32].map(|it| Id::Region(Region::Ask(call(&window, it))));
            let inside = view(&window);
            window.point(inside.center());
            // Until the first's title is out, and more of the second shows than its own title.
            let is_low = |window: &Shown| {
                let left = inside.bottom - support::extent(window, &second).top;
                support::extent(window, &first).top < inside.top && left >= 60.0
            };
            while !is_low(&window) {
                window.wheel(Wheel {
                    points: -20.0,
                    lines: 0.0,
                });
                window.frame();
            }
            window.stand();
            let top = support::extent(&window, &second).top;
            assert!(top > inside.top + 300.0, "{case}: it is low, at {top}");
            window.resize((width, lower));
            for frame in 0..40 {
                window.frame();
                let (inside, top) = (view(&window), support::extent(&window, &second).top);
                let is_whole = top >= inside.top && top + 40.0 <= inside.bottom;
                assert!(is_whole, "{case}, {frame}: from {top} in {inside:?}");
            }
        }
    }
}

/// Of a call that shows a line at the lower edge nobody has begun to read: what they do read stays as the window is made
/// lower.
#[test]
fn what_a_person_reads_stays_in_a_lower_window_with_a_line_of_a_call_at_its_edge() {
    for width in [1280.0, 390.0] {
        with(&[lasting(31, "c1", 60), lasting(32, "c2", 60)]);
        let mut window = opened((width, 900.0, TextSize::Regular));
        window.stand();
        let [first, second] = [31, 32].map(|it| Id::Region(Region::Ask(call(&window, it))));
        let inside = view(&window);
        window.point(inside.center());
        for _ in 0..200 {
            let left = support::extent(&window, &second).top - (inside.bottom - 12.0);
            if left < 1.0 {
                break;
            }
            window.wheel(Wheel {
                points: -left.min(20.0),
                lines: 0.0,
            });
            window.frame();
        }
        window.stand();
        let shows = inside.bottom - support::extent(&window, &second).top;
        assert!((5.0..20.0).contains(&shows), "{width}: {shows} of it show");
        let top = support::extent(&window, &first).top;
        assert!(top < inside.top, "{width}: they read on in the first");
        window.resize((width, 740.0));
        for frame in 0..40 {
            window.frame();
            let is = support::extent(&window, &first).top;
            assert!((is - top).abs() <= 1.0, "{width}, {frame}: {top} to {is}");
        }
    }
}

/// Who comes back to a side by a press finds its calls at once, while that press is on: none of them takes it, nor its end, nor
/// any other before it has stood there for half a second.
#[test]
fn the_press_that_leads_back_to_a_side_is_for_no_call_there() {
    let (link, call_of) = (Id::View(InView::Undecided), [lasting(31, "c31", 2)]);
    let back = |size| {
        with_side(&call_of);
        let mut window = opened(size);
        go_to_approve(&mut window, 31);
        window.rest();
        let at = on_approve(&window, 31);
        window.app_mut().app.ask(Command::Open(at_side(true)));
        window.stand();
        support::go_to(&mut window, &link);
        window.stand();
        (window, at)
    };
    for size in sizes() {
        for (by, is_by_key) in (0..5).flat_map(|by| [(by, false), (by, true)]) {
            let case = format!("{size:?}, {by}, {is_by_key}");
            let (mut window, at) = back(size);
            let on = support::shows(&window, &link).center();
            match by {
                0 => window.click(on),
                1 => {
                    window.click(on);
                    window.click(on);
                }
                2 => window.press(Key::Enter, Modifiers::NONE),
                3 => {
                    window.press(Key::Enter, Modifiers::NONE);
                    window.press(Key::Enter, Modifiers::NONE);
                }
                // The button goes down where its Approve is to be, and up once it is there.
                _ => {
                    window.button(at, false, true);
                    window.frame();
                    window.app_mut().app.ask(Command::Open(at_side(false)));
                    window.frame();
                    window.button(at, false, false);
                }
            }
            window.frame();
            let own = approve(&window, 31);
            assert!(is_there(&window, &own), "{case}: it is there at once");
            assert_eq!(chosen(&window, 31), None, "{case}: that press");
            if is_by_key {
                // The focus is on the calls, and the first of what is there to press is the choice.
                let mut tabs = 0;
                while window.app().focus() != Some(&own) {
                    window.tab(false);
                    window.frame();
                    tabs += 1;
                    assert!(tabs < 20, "{case}: Tab comes to it");
                }
                window.press(Key::Space, Modifiers::NONE);
                assert_eq!(chosen(&window, 31), None, "{case}: a key at once");
            } else {
                for _ in 0..3 {
                    if support::is_away(&window, &own) {
                        // In a low window its lines fill the view.
                        break;
                    }
                    window.click(on_approve(&window, 31));
                    window.frame();
                    assert_eq!(chosen(&window, 31), None, "{case}: it just came");
                    pass(&mut window, 0.08);
                }
            }
            window.stand();
            go_to(&mut window, &own);
            window.click(on_approve(&window, 31));
            window.frame();
            assert_eq!(chosen(&window, 31), Some(true), "{case}: it stood");
        }
    }
}

fn no_session_or(request: &Request, no_session: support::Answers) -> Option<Answer> {
    no_session(request).or_else(|| service(request))
}

/// A session that is refused or gone takes its calls along, chosen on or not: nothing of them shows, no press where they stood
/// is for anything, and nothing goes, whether *Approve* was pressed before that was read, is down as it comes, or is pressed after.
#[test]
fn no_call_can_be_decided_in_a_session_that_is_refused_or_gone() {
    let services: [support::Answers; 2] = [
        |it| no_session_or(it, support::barred),
        |it| no_session_or(it, support::deleted),
    ];
    for service in services {
        for size in sizes() {
            for sends in 0..3 {
                let case = format!("{size:?}, {sends}");
                let (mut window, at) = aimed(size, &[lasting(31, "c1", 2)], 31);
                let session = SESSION.parse().unwrap();
                let state = window.app().app.state();
                let own = state.shown_chat().unwrap().waits_with(ask(31)).unwrap();
                let decide = state.decides(session, own, true).unwrap();
                assert!(matches!(decide, Command::Decide(..)));
                let ids = [approve(&window, 31), deny(&window, 31)];
                let first = call(&window, 31);

                window.app_mut().app.feed_mut().answer = service;
                if sends == 0 {
                    window.click(at);
                } else {
                    if sends == 1 {
                        window.button(at, false, true);
                    }
                    let feed = window.app_mut().app.feed_mut();
                    feed.state.run(Command::Reload).unwrap();
                }
                for _ in 0..3 {
                    window.frame();
                }
                if sends == 1 {
                    window.button(at, false, false);
                }
                window.stand();
                let state = window.app().app.state();
                let error = state.shown_chat().unwrap().thread().error();
                assert!(error.is_some(), "{case}: it isn't read yet");
                assert!(state.check(&decide).is_err(), "{case}");
                assert!(!shows(&window, first), "{case}: the call shows on");
                for id in &ids {
                    assert!(!is_there(&window, id), "{case}: {id:?} is left to press");
                }
                window.click(at);
                window.press(Key::Space, Modifiers::NONE);
                window.press(Key::Enter, Modifiers::NONE);
                for id in &ids {
                    window.ask(Action::Click, node_id(id));
                }
                window.stand();
                assert_eq!(posts(&window), [], "{case}");
            }
        }
    }
}

/// A session that lets the person in again shows its calls once the press is over that was on as it did, on its page: none comes
/// under that, nor under the second of a double click. They come from the top of the first.
#[test]
fn a_session_that_lets_a_person_in_again_shows_no_call_under_their_press() {
    for size in sizes() {
        for clicks in [1, 2] {
            let case = format!("{size:?}, {clicks}");
            let (mut window, at) = aimed(size, &[lasting(31, "c1", 2)], 31);
            let answers = [
                (|it| no_session_or(it, support::barred)) as support::Answers,
                service,
            ];
            let reads = |window: &mut Shown, answer: support::Answers| {
                let feed = window.app_mut().app.feed_mut();
                feed.answer = answer;
                feed.state.run(Command::Reload).unwrap();
                window.frame();
            };
            reads(&mut window, answers[0]);
            window.stand();
            assert!(calls_at(&window).is_empty(), "{case}: refused");
            window.button(at, false, true);
            window.frame();
            reads(&mut window, answers[1]);
            for _ in 0..40 {
                window.frame();
                assert!(calls_at(&window).is_empty(), "{case}: under a held press");
            }
            window.button(at, false, false);
            window.frame();
            if clicks == 2 {
                window.click(at);
            }
            window.frame();
            assert!(calls_at(&window).is_empty(), "{case}: a second may come");
            let mut frames = 0;
            while calls_at(&window).is_empty() {
                window.frame();
                frames += 1;
                assert!(frames < 60, "{case}: it never shows");
            }
            let (ask, all) = calls_at(&window).remove(0);
            let shown = support::shows(&window, &ask);
            assert!(
                (all.top - shown.top).abs() <= 1.0,
                "{case}: {shown:?} of {all:?}"
            );
            window.click(at);
            window.frame();
            assert_eq!(chosen(&window, 31), None, "{case}: it just came");
        }
    }
}

/// Where the session can't be read for now alone, its call stays where it is, with what is chosen on it.
#[test]
fn a_call_stays_with_its_choice_while_its_session_can_t_be_read_for_now() {
    for size in sizes() {
        let case = format!("{size:?}");
        let calls = [lasting(31, "c1", 2), lasting(32, "c2", 2)];
        let (mut window, _) = aimed(size, &calls, 31);
        choose(&mut window, 31, true);
        window.stand();
        let ids = [approve(&window, 31), deny(&window, 31)];
        let ask = Id::Region(Region::Ask(call(&window, 31)));
        let stood = support::extent(&window, &ask);

        let feed = window.app_mut().app.feed_mut();
        feed.answer = |it| no_session_or(it, support::busy);
        feed.state.run(Command::Reload).unwrap();
        window.stand();
        window.rest();
        let chat = window.app().app.state().shown_chat().unwrap();
        assert!(chat.thread().error().is_some(), "{case}: it was read");
        assert_eq!(support::extent(&window, &ask), stood, "{case}");
        assert_eq!(chosen(&window, 31), Some(true), "{case}");
        for id in &ids {
            assert!(is_there(&window, id), "{case}: {id:?} is gone");
        }
        assert_eq!(posts(&window), [], "{case}");
    }
}

/// What the person sent needs no word that it no longer waits.
#[test]
fn a_call_that_the_person_decided_goes_as_the_service_has_it() {
    for size in sizes() {
        let (mut window, _) = aimed(size, &[lasting(31, "c1", 2)], 31);
        let first = call(&window, 31);
        press(&mut window, Key::Enter);
        let (post, _) = posts(&window).remove(0);
        with(&[]);
        let feed = window.app_mut().app.feed_mut();
        feed.state.hear(&post, Heard::Started);
        assert_eq!(chosen(&window, 31), None, "{size:?}: the service has it");
        window.stand();
        assert!(!shows(&window, first), "{size:?}");
    }
}

/// What allows a call for always grants the most, and comes to the page with the call: it waits as what decides that does. Once
/// a person ticked it, they correct that at once.
#[test]
fn what_allows_always_takes_a_press_once_it_has_stood_there() {
    let size = (1280.0, 900.0, TextSize::Regular);
    with(&[]);
    let mut window = opened(size);
    become_now(&mut window, &[lasting(31, "c1", 2)]);
    window.frame();
    let own = Id::View(InView::Always(call(&window, 31)));
    assert!(!support::is_away(&window, &own));
    window.click(support::shows(&window, &own).center());
    window.frame();
    assert_eq!(all_chosen(&window, 31), (None, false), "early");
    window.stand();
    for is_ticked in [true, false, true] {
        window.click(support::shows(&window, &own).center());
        window.frame();
        assert_eq!(all_chosen(&window, 31), (None, is_ticked));
    }
}

/// Who comes back to a side by a press finds its calls at their place at once, others by now or not: none moves as that press
/// ends, nor as the next call comes.
#[test]
fn a_side_that_a_person_comes_back_to_by_a_press_moves_no_call_after_that() {
    let calls = |last: u32| {
        [
            lasting(31, "c31", 12),
            lasting(last, &format!("c{last}"), 12),
        ]
    };
    for size in sizes() {
        for (last, is_by_key) in [(32, false), (33, false), (32, true), (33, true)] {
            let case = format!("{size:?}, {last}, {is_by_key}");
            with_side(&calls(32));
            let mut window = opened(size);
            go_to_approve(&mut window, 32);
            window.app_mut().app.ask(Command::Open(at_side(true)));
            window.stand();
            with_side(&calls(last));
            window
                .app_mut()
                .app
                .feed_mut()
                .state
                .run(Command::Reload)
                .unwrap();
            window.stand();
            // It leads to where a person still has to choose, which is a link to that side.
            let link = Id::View(InView::Undecided);
            support::go_to(&mut window, &link);
            window.stand();
            match is_by_key {
                true => window.press(Key::Enter, Modifiers::NONE),
                false => window.click(support::shows(&window, &link).center()),
            }
            for _ in 0..3 {
                window.frame();
            }
            let stood = calls_at(&window);
            assert!(!stood.is_empty(), "{case}: it leads to them");
            for _ in 0..40 {
                window.frame();
                same(&calls_at(&window), &stood, &case);
            }
            let more = calls(last).into_iter().chain([lasting(34, "c34", 2)]);
            with_side(&more.collect::<Vec<_>>());
            window
                .app_mut()
                .app
                .feed_mut()
                .state
                .run(Command::Reload)
                .unwrap();
            for _ in 0..40 {
                window.frame();
                let now = calls_at(&window);
                same(
                    &now[..stood.len()],
                    &stood,
                    &format!("{case}, another comes"),
                );
            }
        }
    }
}

/// Where each call stands, in view or not.
fn calls_at(window: &Shown) -> Vec<(Id, Rect)> {
    let page = window.app().page();
    let ids = page.ids().into_iter().map(|it| it.1);
    let calls = ids.filter(|id| matches!(id, Id::Region(Region::Ask(_))));
    let calls: Vec<Id> = calls.collect();
    drop(page);
    let calls = calls.into_iter();
    calls
        .map(|it| (it.clone(), support::extent(window, &it)))
        .collect()
}

/// A choice that moved has its half second anew, where it was and where it is.
#[test]
fn a_press_on_a_call_that_just_moved_approves_nothing() {
    for size in sizes() {
        for is_at_old in [true, false] {
            let case = format!("{size:?}, {is_at_old}");
            let words = "clause ".repeat(120);
            let given = format!(r#"{{"query":"{words}"}}"#);
            let calls = [pending(&numbered(31), "c31", "search", &given)];
            let (mut window, old) = aimed(size, &calls, 31);
            // Its lines break otherwise in a wider window, and what shows of a lower one ends higher.
            window.resize((size.0 * 1.3, size.1 - 40.0));
            window.frame();
            let new = on_approve(&window, 31);
            assert!((new.y - old.y).abs() > 1.0, "{case}: it moved");
            window.click(if is_at_old { old } else { new });
            window.frame();
            assert_eq!(chosen(&window, 31), None, "{case}");
            window.stand();
            window.click(on_approve(&window, 31));
            window.frame();
            assert_eq!(chosen(&window, 31), Some(true), "{case}: it stood");
        }
    }
}

/// Somebody else decides one of two calls while the person holds the button that sends both: that sends nothing, since it is no
/// more what they pressed for. The one that is gone says so, and what is left goes by a press that says that it sends that alone.
#[test]
fn a_call_that_somebody_else_decides_as_the_person_s_choices_go_out_says_so() {
    for size in sizes() {
        let calls = [lasting(31, "c1", 1), lasting(32, "c2", 1)];
        let (mut window, _) = aimed(size, &calls, 31);
        choose(&mut window, 32, true);
        window.stand();
        let sends = approve(&window, 31);
        assert_eq!(label(&window, &sends), "Approve and send all");
        let (own, other) = (call(&window, 31), call(&window, 32));
        let send = on_approve(&window, 31);
        // One that is out of view goes, as none could press on its place.
        let showed = !support::is_away(&window, &Id::Region(Region::Ask(other)));
        window.button(send, false, true);
        window.frame();
        become_now(&mut window, &calls[..1]);
        window.button(send, false, false);
        window.frame();
        assert_eq!(posts(&window), [], "{size:?}");
        window.stand();
        let says = |window: &Shown, it| {
            is_there(window, &Id::Region(Region::AskedPart(it, AskedPart::Gone)))
        };
        assert_eq!(says(&window, other), showed, "{size:?}: somebody else's");
        assert_eq!(label(&window, &sends), "Approve", "{size:?}");
        // The line that says that nothing went may have moved it out of view.
        go_to_approve(&mut window, 31);
        window.stand();
        window.click(on_approve(&window, 31));
        window.frame();
        let [(post, decided)] = &posts(&window)[..] else {
            panic!("{size:?}: it sends");
        };
        assert_eq!(decided.len(), 1, "{size:?}: what still waits");
        let feed = window.app_mut().app.feed_mut();
        feed.state.hear(post, Heard::Started);
        pass(&mut window, 1.0);
        assert!(!shows(&window, own), "{size:?}: the person's own");
    }
}

/// Who presses at once where they were led to, as with the next clicks of an impatient hand, chooses on nothing: the call has just
/// come there, though they asked for it.
#[test]
fn a_press_right_after_next_call_is_for_nothing_on_the_call_it_leads_to() {
    let next = Id::Region(Region::NextCall);
    let mut seen = 0;
    for size in sizes() {
        for waits in [0.0, 0.2, 0.4] {
            let case = format!("{size:?}, {waits}");
            let calls = [31, 32, 33].map(|it| lasting(it, &format!("c{it}"), 6));
            let (mut window, _) = aimed(size, &calls, 31);
            if !is_there(&window, &next) {
                continue;
            }
            window.click(support::shows(&window, &next).center());
            window.frame();
            let Some(Id::Region(Region::Ask(led))) = window.app().focus().cloned() else {
                panic!("{case}: it leads to a call");
            };
            let own = Id::View(InView::Approve(led));
            pass(&mut window, waits);
            if support::is_away(&window, &own) {
                continue;
            }
            seen += 1;
            let at = support::shows(&window, &own).center();
            window.click(at);
            window.click(at);
            window.frame();
            let all = [31, 32, 33].map(|it| chosen(&window, it));
            assert_eq!(all, [None; 3], "{case}");
            window.stand();
            window.click(at);
            window.frame();
            let all = [31, 32, 33].map(|it| chosen(&window, it));
            assert_eq!(all.iter().flatten().count(), 1, "{case}: it stood");
        }
    }
    assert!(seen >= 6, "only {seen} show it");
}

/// Who scrolls to a choice by the wheel or the bar watches it come, and has aimed at it: the first press on it there chooses, with no
/// wait. A key jumps, by a line too, and what it brings has just come.
#[test]
fn a_press_right_after_scrolling_to_a_choice_is_for_it() {
    for size in sizes() {
        for way in ["wheel", "keys", "bar"] {
            let case = format!("{size:?}, {way}");
            with(&[lasting(31, "c1", 60)]);
            let mut window = opened(size);
            window.stand();
            let own = approve(&window, 31);
            assert!(support::is_away(&window, &own), "{case}: it is out of view");
            let inside = view(&window);
            // The bar is right beside it, with its thumb at the top once all of it is scrolled back.
            let mut on = Point::new(inside.right + 6.0, inside.top + 16.0);
            match way {
                "wheel" => window.point(inside.center()),
                "keys" => {
                    let ask = Id::Region(Region::Ask(call(&window, 31)));
                    support::focus_on(&mut window, &ask);
                    window.stand();
                }
                _ => {
                    window.point(inside.center());
                    window.wheel(Wheel {
                        points: 10_000.0,
                        lines: 0.0,
                    });
                    window.stand();
                    window.point(on);
                    window.button(on, false, true);
                    // The bar moves it from within the view, which a selection that is dragged doesn't.
                    let was = support::extent(&window, &own).top;
                    on.y += 8.0;
                    window.point(on);
                    window.frame();
                    let is = support::extent(&window, &own).top;
                    assert!(is < was, "{case}: the bar isn't held");
                }
            }
            let high = support::extent(&window, &own).height();
            let mut steps = 0;
            while support::is_away(&window, &own)
                || support::shows(&window, &own).height() < high - 0.5
            {
                match way {
                    "wheel" => window.wheel(Wheel {
                        points: -40.0,
                        lines: 0.0,
                    }),
                    "keys" => window.press(Key::Down, Modifiers::NONE),
                    _ => {
                        on.y += 0.5;
                        window.point(on);
                    }
                }
                window.frame();
                steps += 1;
                assert!(steps < 2000, "{case}: it never comes into view");
            }
            if way == "bar" {
                window.button(on, false, false);
            }
            window.click(on_approve(&window, 31));
            window.frame();
            if way == "keys" {
                assert_eq!(chosen(&window, 31), None, "{case}: at once");
                window.stand();
                window.click(on_approve(&window, 31));
                window.frame();
            }
            assert_eq!(chosen(&window, 31), Some(true), "{case}");
        }
    }
}

/// The first key for a choice that is scrolled away brings it back, to where another may have been read, and chooses nothing. A
/// press right after that, by any means, is for nothing too: it has just come there, though by the person's own key.
#[test]
fn a_press_right_after_a_key_that_brings_a_choice_back_is_for_nothing() {
    for size in sizes() {
        for by in [By::One, By::Finger, By::Key(Key::Space)] {
            // Frames after the key, of a sixtieth of a second each, or no key at all.
            for (waits, chooses) in [
                (None, true),
                (Some(0), false),
                (Some(10), false),
                (Some(25), false),
                (Some(40), true),
            ] {
                let case = format!("{size:?}, {by:?}, {waits:?}");
                let calls = [lasting(31, "c1", 2), lasting(32, "c2", 40)];
                let (mut window, _) = aimed(size, &calls, 31);
                let own = approve(&window, 31);
                if let Some(waits) = waits {
                    let mut steps = 0;
                    while !support::is_away(&window, &own) {
                        window.wheel(Wheel {
                            points: -100.0,
                            lines: 0.0,
                        });
                        window.frame();
                        steps += 1;
                        assert!(steps < 50, "{case}: it never goes out of view");
                    }
                    window.stand();
                    window.press(Key::Space, Modifiers::NONE);
                    assert!(!support::is_away(&window, &own), "{case}: it is back");
                    assert_eq!(chosen(&window, 31), None, "{case}: by the key");
                    for _ in 0..waits {
                        window.frame();
                    }
                }
                let at = on_approve(&window, 31);
                match by {
                    By::Finger => {
                        window.finger(at, true);
                        window.finger(at, false);
                    }
                    By::Key(key) => window.press(key, Modifiers::NONE),
                    _ => window.click(at),
                }
                window.frame();
                let is_chosen = chosen(&window, 31).is_some();
                assert_eq!(is_chosen, chooses, "{case}");
            }
        }
    }
}

/// It leads to each call that is out of view in turn, from its top, with the focus before what is chosen there.
#[test]
fn what_leads_to_the_next_call_leads_to_its_top() {
    let next = Id::Region(Region::NextCall);
    for size in sizes() {
        for by in [By::One, By::Key(Key::Enter)] {
            let numbers = 31..36;
            let calls = numbers.clone().map(|it| lasting(it, &format!("c{it}"), 25));
            let (mut window, _) = aimed(size, &calls.collect::<Vec<_>>(), 31);
            for number in numbers.skip(1).chain([31, 32]) {
                let case = format!("{size:?}, {by:?}, {number}");
                assert!(is_there(&window, &next), "{case}");
                if by == By::One {
                    let on = support::shows(&window, &next).center();
                    window.click(on);
                } else {
                    support::go_to(&mut window, &next);
                    press(&mut window, Key::Enter);
                }
                window.rest();
                let ask = Id::Region(Region::Ask(call(&window, number)));
                let all = support::extent(&window, &ask);
                let shows = support::shows(&window, &ask);
                let view = view(&window);
                assert!(
                    (all.top - shows.top).abs() < 1.0,
                    "{case}: {shows:?} of {all:?}"
                );
                assert!(all.top - view.top < 60.0, "{case}: {all:?} in {view:?}");
                assert_eq!(window.app().focus(), Some(&ask), "{case}");
                // As in a browser, a person who points sees none.
                let has_ring = support::has_ring(&window, &ask);
                assert_eq!(has_ring, by != By::One, "{case}");
                window.told(|heard| {
                    assert_eq!(heard.focus, Some(node_id(&ask)), "{case}");
                    let name = heard.nodes[&node_id(&ask)].label.clone().unwrap();
                    assert!(name.ends_with("The main agent"), "{case}: {name}");
                });
                // The next key goes on from there.
                window.tab(false);
                window.frame();
                let own = Id::View(InView::Always(call(&window, number)));
                assert_eq!(window.app().focus(), Some(&own), "{case}");
            }
        }
    }
}

#[test]
fn a_call_stays_where_it_is_as_the_one_over_it_is_decided_elsewhere() {
    for size in sizes() {
        for (by, wait) in WAYS.into_iter().flat_map(|by| WAITS.map(|it| (by, it))) {
            let case = format!("{size:?}, {by:?}, {wait}");
            let own = lasting(32, "c2", 2);
            let (mut window, at) = aimed(size, &[lasting(31, "c1", 1), own.clone()], 32);
            // Of a small window the first has gone from view already, and else it is wheeled there.
            let first = approve(&window, 31);
            if !support::is_away(&window, &first) {
                let down = support::extent(&window, &Id::Region(Region::Ask(call(&window, 31))));
                let view = view(&window);
                window.wheel(native_surface::Wheel {
                    points: view.top - down.bottom,
                    lines: 0.0,
                });
                window.frame();
                window.rest();
            }
            let at = Point::new(at.x, on_approve(&window, 32).y);
            window.point(at);
            window.stand();
            let stood = of_call(&window, 32);
            presses(&mut window, at, by, &[own], wait);
            same(&of_call(&window, 32), &stood, &format!("{case}: it moved"));
            // It was one of two, and sends now: nobody pressed for that before they could see it.
            let is_seen = wait > STOOD;
            assert_eq!(chosen(&window, 32), is_seen.then_some(true), "{case}");
            assert_eq!(posts(&window).len(), usize::from(is_seen), "{case}");
        }
    }
}

/// Two calls wait, of which the second is out of view or not, so that they didn't come to the end by themselves.
#[test]
fn who_followed_the_end_follows_it_again_once_no_call_waits() {
    for size in sizes() {
        for follows in [true, false] {
            let case = format!("{size:?}, {follows}");
            with(&[]);
            let mut window = opened(size);
            let first = lasting(31, "c1", 20);
            become_now(&mut window, std::slice::from_ref(&first));
            rest(&mut window);
            become_now(&mut window, &[first, lasting(32, "c2", 20)]);
            rest(&mut window);
            if !follows {
                let region = [Region::Listed, Region::Decisions].map(Id::Region);
                let on = region.iter().find(|it| is_there(&window, it)).unwrap();
                window.point(support::shows(&window, on).center());
                window.wheel(native_surface::Wheel {
                    points: 5.0,
                    lines: 0.0,
                });
                window.frame();
            }
            become_now(&mut window, &[]);
            rest(&mut window);
            // They go on from what says that it is gone.
            window.press(Key::Left, Modifiers::NONE);
            window.stand();
            // More is said.
            let mut turns = super::whole::talk();
            for seq in 21..80 {
                turns.push(fixture::turn(seq, &[answered("And on.")]));
            }
            turns.push(fixture::turn(80, &[answered("The last.")]));
            keeps(&Held {
                turns,
                ..Held::default()
            });
            reload(&mut window);
            window.rest();
            let shows = support::painted(&window, "The last.").is_some_and(|at| {
                let view = support::shows(&window, &Id::Region(Region::Conversation));
                at.bottom <= view.bottom
            });
            assert_eq!(shows, follows, "{case}");
        }
    }
}

/// A tool reads them in the order of the screen, too.
#[test]
fn a_call_that_comes_stands_beneath_those_that_show_whichever_the_service_names_first() {
    let [first, second] = [31, 32].map(|it| lasting(it, &format!("c{it}"), 2));
    let (mut window, _) = aimed(sizes()[0], std::slice::from_ref(&first), 31);
    become_now(&mut window, &[second, first]);
    window.rest();
    let [one, other] = [31, 32].map(|it| Id::Region(Region::Ask(call(&window, it))));
    let top = |it: &Id| support::extent(&window, it).top;
    assert!(top(&one) < top(&other));
    let page = window.app().page();
    let all: Vec<Id> = page.ids().into_iter().map(|it| it.1).collect();
    let place = |it: &Id| all.iter().position(|id| id == it);
    assert!(place(&one) < place(&other));
}

/// Another width of the window or of the chat's part of it, or another size of text, makes a call lower or higher: a person reads on as
/// far down it as they were, from the first frame on.
#[test]
fn a_call_stays_in_view_as_the_window_gets_another_width() {
    let clause = "word for word ".repeat(400);
    let given = format!(r#"{{"clause":"{clause}"}}"#);
    let long = pending(&numbered(31), "c1", "extract", &given);
    for large in [TextSize::Regular, TextSize::Largest] {
        with(&[long.clone(), lasting(32, "c2", 2)]);
        let mut window = opened((390.0, 844.0, large));
        go_to_approve(&mut window, 31);
        window.rest();
        let ask = Id::Region(Region::Ask(call(&window, 31)));
        window.point(view(&window).center());
        window.wheel(native_surface::Wheel {
            points: 1200.0,
            lines: 0.0,
        });
        window.frame();
        window.rest();
        // How far down it the top of what shows of it is.
        let down = |window: &Shown| {
            let (all, shows) = (support::extent(window, &ask), support::shows(window, &ask));
            assert!(shows.height() >= 48.0, "{large:?}: {shows:?} of {all:?}");
            (shows.top - all.top) / all.height()
        };
        let before = down(&window);
        assert!(before > 0.5, "{before}");
        let stays = |window: &mut Shown, case: &str| {
            for frame in 0..6 {
                window.frame();
                let words = support::text_with(window, "word for word").unwrap();
                let line = words.lines[0].bottom - words.lines[0].top;
                let by = (down(window) - before) * support::extent(window, &ask).height();
                assert!(
                    by.abs() <= line / 4.0,
                    "{large:?}, {case}, {frame}: by {by}, of a line of {line}"
                );
            }
        };
        for width in [1280.0, 600.0, 390.0] {
            window.resize((width, 844.0));
            stays(&mut window, &width.to_string());
            for goes in 0..if width > 1000.0 { 4 } else { 0 } {
                let was = view(&window).width();
                turn_contexts(&mut window);
                stays(
                    &mut window,
                    &format!("{width}, the contexts beside it {goes}"),
                );
                assert_ne!(view(&window).width(), was, "nothing changed beside it");
            }
        }
        for text in [TextSize::Largest, TextSize::Regular] {
            let set = settings::Command::Set(Setting::TextSize(text));
            window.app_mut().app.ask(Command::Settings(set));
            stays(&mut window, &format!("{text:?}"));
        }
    }
}

/// Has the contexts show beside the chat, or no longer.
fn turn_contexts(window: &mut Shown) {
    for is_down in [true, false] {
        window.key(Key::Char('c'), Modifiers::NONE, is_down);
    }
}

/// Where a call begins in view, its beginning stays in the window as the chat's part gets another width and the name over it another
/// height. The view may come to begin beneath it: then it goes down as far as that, and no further.
#[test]
fn a_call_that_begins_in_view_moves_only_from_under_what_stands_over_it() {
    let (mut covered, mut moved) = (0, 0);
    for large in [TextSize::Regular, TextSize::Largest] {
        for under in [4.0, 20.0, 150.0] {
            with(&[lasting(31, "c1", 60)]);
            let mut window = opened((820.0, 844.0, large));
            window.click(Point::new(2.0, 2.0));
            let ask = Id::Region(Region::Ask(call(&window, 31)));
            let top = |window: &Shown| support::extent(window, &ask).top;
            window.point(view(&window).center());
            window.wheel(Wheel {
                points: view(&window).top + under - top(&window),
                lines: 0.0,
            });
            window.stand();
            for goes in 0..4 {
                let (was, view_was) = (top(&window), view(&window).top);
                turn_contexts(&mut window);
                window.frame();
                let (now, view_now) = (top(&window), view(&window).top);
                let case = format!(
                    "{large:?}, {under}, {goes}: {was} to {now}, the view {view_was} to {view_now}"
                );
                assert!((now - was.max(view_now)).abs() <= 1.0, "{case}");
                covered += usize::from(now > was + 1.0);
                moved += usize::from((view_now - view_was).abs() > 1.0);
                window.stand();
                assert!((top(&window) - now).abs() <= 1.0, "{case}: and stays");
            }
        }
    }
    assert!(
        covered > 1 && moved > 20,
        "{covered} covered, {moved} moved"
    );
}

/// The window's edge is dragged there and back, a step for each frame. A person reads on at the same line of the same words.
#[test]
fn a_call_is_read_on_after_many_widths() {
    let clause = "word for word ".repeat(400);
    let given = format!(r#"{{"clause":"{clause}"}}"#);
    with(&[
        pending(&numbered(31), "c1", "extract", &given),
        lasting(32, "c2", 2),
    ]);
    let mut window = opened((1000.0, 844.0, TextSize::Regular));
    go_to_approve(&mut window, 31);
    window.rest();
    window.point(view(&window).center());
    window.wheel(Wheel {
        points: 500.0,
        lines: 0.0,
    });
    window.stand();
    let first = |window: &Shown| {
        let words = support::text_with(window, "word for word").unwrap();
        let top = view(window).top - words.rect.top;
        let line = words.lines.iter().position(|it| it.bottom > top + 1.0);
        (line.unwrap(), words.lines.len())
    };
    let before = first(&window);
    assert!(before.0 > 10, "{before:?}");
    let mut ways = std::collections::BTreeSet::new();
    for step in (0..50).chain((0..50).rev()) {
        window.resize((1000.0 - 6.0 * step as f32, 844.0));
        window.frame();
        ways.insert(first(&window).1);
    }
    assert!(
        ways.len() > 5,
        "the words broke in {} ways only",
        ways.len()
    );
    assert_eq!(first(&window), before);
}

/// The window gets narrower with the pointer or a finger down on Approve, or right before a key on it. The question has broken onto
/// more lines then, and Approve has moved by those, or is out of view where the call is higher than the view has become. A press
/// that ends on the Approve that it began on is for it, as with any button, and is for nothing where that is under it no more. No
/// key is for it before it has stood where it came to.
#[test]
fn a_press_as_the_window_gets_narrower_is_for_the_approve_it_began_on_or_for_nothing() {
    let (mut moved, mut left, mut away) = (0, 0, 0);
    for (words, width) in [
        (30, 1270.0),
        (30, 1200.0),
        (30, 1100.0),
        (60, 1270.0),
        (60, 1200.0),
        (60, 700.0),
        (90, 600.0),
    ] {
        let clause = "word for word ".repeat(words);
        let given = format!(r#"{{"clause":"{clause}"}}"#);
        let calls = [
            pending(&numbered(31), "c1", "extract", &given),
            lasting(32, "c2", 2),
        ];
        for by in [By::One, By::Finger, By::Key(Key::Enter)] {
            let (mut window, at) = aimed((1300.0, 844.0, TextSize::Regular), &calls, 31);
            let own = approve(&window, 31);
            let was = support::extent(&window, &own);
            // Low on it, which one more line above it leaves under the press.
            let at = Point::new(at.x, was.bottom - 3.0);
            match by {
                By::Finger => window.finger(at, true),
                By::One => {
                    window.point(at);
                    window.button(at, false, true);
                }
                _ => {}
            }
            window.frame();
            window.resize((width, 844.0));
            window.frame();
            let (now, is_away) = (
                support::extent(&window, &own),
                support::is_away(&window, &own),
            );
            match by {
                By::Finger => window.finger(at, false),
                By::One => window.button(at, false, false),
                _ => window.key(Key::Enter, Modifiers::NONE, true),
            }
            window.frame();
            let is_under = !is_away && now.contains(at);
            let chosen = all_chosen(&window, 31).0;
            let case = format!("{words} {width} {by:?}: {was:?} to {now:?}");
            let counts = is_under && !matches!(by, By::Key(_));
            assert_eq!(chosen, counts.then_some(true), "{case}");
            let has_moved = (now.top - was.top).abs() > 1.0;
            moved += usize::from(is_under && has_moved);
            left += usize::from(!is_under && !is_away);
            away += usize::from(is_away);
        }
    }
    assert!(
        moved > 0 && left > 0 && away > 0,
        "{moved} moved, {left} left, {away} out of view"
    );
}

/// What leads to a call that is out of view takes the room at the end of the tabs' row: it moves neither those nor anything
/// beneath them as it comes, nor as it goes.
#[test]
fn what_leads_to_the_next_call_moves_nothing_as_it_comes_and_goes() {
    let next = Id::Region(Region::NextCall);
    for size in sizes() {
        let one = lasting(31, "c1", 2);
        let (mut window, _) = aimed(size, std::slice::from_ref(&one), 31);
        let is_there = |window: &Shown| window.app().page().find(&next).is_some();
        assert!(!is_there(&window), "{size:?}");
        let all = |window: &Shown| -> Vec<(Id, Rect)> {
            let all = places(window).into_iter();
            all.filter(|(id, _)| *id != next && !support::is_away(window, id))
                .collect()
        };
        let before = all(&window);
        let kept = |window: &Shown| -> Vec<(Id, Rect)> {
            let is_kept = |it: &(Id, Rect)| before.iter().any(|(id, _)| *id == it.0);
            all(window).into_iter().filter(is_kept).collect()
        };
        let more = [32, 33].map(|it| lasting(it, &format!("c{it}"), 30));
        become_now(&mut window, &[std::slice::from_ref(&one), &more].concat());
        window.rest();
        assert!(is_there(&window), "{size:?}");
        same(&kept(&window), &before, &format!("{size:?}, it came"));
        let beside = support::whole(&window, &next);
        let words = support::painted(&window, "Next call").unwrap();
        assert!(beside.cut(&words) == words, "{size:?}: it reads there");
        let tabs = support::whole(&window, &Id::View(InView::Chat));
        assert!(beside.left > tabs.right - 1.0, "{size:?}");
        become_now(&mut window, std::slice::from_ref(&one));
        window.rest();
        assert!(!is_there(&window), "{size:?}");
        same(&all(&window), &before, &format!("{size:?}, it went"));
    }
}

/// The same as [`with`], where the session has a sub-agent, whose calls are those that `c0/` stands before.
fn with_side(calls: &[String]) {
    let is_its = calls.iter().any(|it| it.contains("c0/"));
    keeps(&Held {
        turns: super::whole::talk(),
        pending: calls.to_vec(),
        children: vec![child(
            &numbered(20),
            "c0",
            SHARE,
            if is_its { "paused" } else { "done" },
        )],
        ..Held::default()
    });
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % sides as u64).unwrap()
    }
}

/// Something that happens next.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// Another call comes, which the service names at this place and which takes this many lines.
    Comes(usize, usize),
    Goes(usize),
    /// Another by its name takes its place.
    Swaps(usize),
    Passes(f64),
    /// The pointer goes to a button or the box of a call that shows, near its left or its right.
    Aims(usize, usize),
    Presses(By),
    Tabs,
    Wheels(f32),
    Sizes(usize),
    /// The person wheels, or presses Tab, in the very frame in which the calls change next.
    Meanwhile(Option<f32>),
    /// They go to the other side of the session: the sub-agent's, or back.
    Sides,
    /// They press what leads to the next call, where there is one out of view.
    Leads,
    /// A dialog lies over it all for this long.
    Covers(f64),
}

/// A choice, where it stands, and since when.
type Stood = (Id, Rect, f64);

/// What a person sees of what decides, and since when it stands there. It is worked out from what each frame drew, and
/// knows nothing of how the client guards it.
#[derive(Default)]
struct Watch {
    now: f64,
    /// Each with its place, and since when that is.
    stands: Vec<Stood>,
    /// What the person scrolled out of view, and since when it had stood: they find it again by scrolling back.
    away: Vec<(Id, f64)>,
    /// All that is on the page, and since when: what came out of view a person finds by scrolling there.
    came: Vec<(Id, f64)>,
    /// What each button that decides says, and since when.
    says: Vec<(Id, String, f64)>,
    /// The call that showed first and still does, by which it is known how far the person's hand moved them all in a frame in
    /// which the calls changed as well: nothing that comes moves that one.
    is_mixed: bool,
    /// The side of the session that showed last. Where a person went from it and came back, a call may stand elsewhere.
    side: Option<Location>,
    /// What had stood in each frame of the last half second, since the person last moved anything.
    past: Vec<(f64, Vec<Stood>)>,
}

impl Watch {
    /// Shows a frame. What the person's own hand moved in it, and nothing else could have, hasn't been moved.
    fn frame(&mut self, window: &mut Shown, is_by_hand: bool) {
        window.frame();
        self.now += FRAME;
        let is_it = |id: &Id| {
            matches!(
                id,
                Id::View(InView::Approve(_) | InView::Deny(_) | InView::Always(_))
            )
        };
        let mut drawn: Vec<(Id, Rect)> = places(window);
        drawn.retain(|it| is_it(&it.0));
        let there = window.app().page().ids().into_iter().map(|it| it.1);
        let there: Vec<Id> = there.filter(is_it).collect();
        self.came.retain(|it| there.contains(&it.0));
        for id in &there {
            if !self.came.iter().any(|it| it.0 == *id) {
                self.came.push((id.clone(), self.now));
            }
        }
        let had = std::mem::take(&mut self.says);
        for id in there.iter().filter(|it| is_verdict(it)) {
            let says = label(window, id);
            let since = had.iter().find(|it| it.0 == *id && it.1 == says);
            let since = since.map_or(self.now, |it| it.2);
            self.says.push((id.clone(), says, since));
        }
        let before = std::mem::take(&mut self.stands);
        let is_mixed = std::mem::take(&mut self.is_mixed);
        let by = before.iter().filter(|_| is_mixed).find_map(|(id, was, _)| {
            let now = drawn.iter().find(|it| it.0 == *id)?.1;
            Some(now.top - was.top)
        });
        let by = by.unwrap_or_default();
        let side = window.app().app.state().location();
        let has_left = self.side.replace(side.clone()).is_some_and(|it| it != side);
        if !is_by_hand && !is_mixed && !has_left {
            // Calls that come where none was are led to in their second frame, which is no time to look.
            let mut stood = before.clone();
            stood.retain(|it| self.of_long(&before, &it.0));
            no_other_took_a_place(&stood, &drawn);
            // Nor bit by bit: of those that are still there none has made way for another.
            for (_, stood) in &self.past {
                let mut stood = stood.clone();
                stood.retain(|it| there.contains(&it.0));
                no_other_took_a_place(&stood, &drawn);
            }
            if let Some((_, stood)) = self.past.first() {
                the_first_stays(stood, &drawn);
            }
            let mut stood = drawn.clone();
            stood.retain(|it| self.of_long(&before, &it.0));
            let stood = stood.into_iter().map(|(id, place)| (id, place, self.now));
            self.past.push((self.now, stood.collect()));
            self.past.retain(|it| self.now - it.0 <= STOOD);
        } else {
            self.past.clear();
        }
        self.stands = drawn
            .into_iter()
            .map(|(id, place)| {
                let was = before.iter().find(|it| it.0 == id);
                let near = |it: &&Stood| {
                    (it.1.top + by - place.top).abs() <= 1.0
                        && (it.1.left - place.left).abs() <= 1.0
                };
                let since = was.filter(|it| is_by_hand && !is_mixed || near(it));
                let is_by_hand = is_by_hand || is_mixed;
                let known = self.away.iter().chain(&self.came).filter(|_| is_by_hand);
                let away = known.into_iter().find(|it| it.0 == id);
                let since = since.map(|it| it.2).or(away.map(|it| it.1));
                (id, place, since.unwrap_or(self.now))
            })
            .collect();
        let is_there = |id: &Id| self.stands.iter().any(|it| it.0 == *id);
        self.away.retain(|it| !is_there(&it.0));
        if is_by_hand || is_mixed {
            let gone = before.into_iter().filter(|it| !is_there(&it.0));
            self.away.extend(gone.map(|(id, _, since)| (id, since)));
        }
    }

    /// Whether it had stood for a moment before this frame.
    fn of_long(&self, before: &[Stood], id: &Id) -> bool {
        let own = before.iter().find(|it| it.0 == *id);
        own.is_some_and(|it| self.now - it.2 > 0.1)
    }

    /// What lay over it all has gone: it is seen from now on.
    fn uncover(&mut self) {
        let now = self.now;
        self.stands.iter_mut().for_each(|it| it.2 = now);
        self.came.iter_mut().for_each(|it| it.1 = now);
        self.away.clear();
        self.past.clear();
    }

    fn of(&self, id: &Id) -> Option<&Stood> {
        self.stands.iter().find(|it| it.0 == *id)
    }
}

/// No choice of a call stands where another call's did before, unless the person moved it there.
fn no_other_took_a_place(before: &[Stood], now: &[(Id, Rect)]) {
    let call = |id: &Id| match id {
        Id::View(InView::Approve(call) | InView::Deny(call)) => Some(*call),
        _ => None,
    };
    for (id, place) in now.iter().filter(|it| call(&it.0).is_some()) {
        let was = before
            .iter()
            .filter(|it| call(&it.0).is_some_and(|own| Some(own) != call(id)));
        for (other, stood, _) in was {
            let is_there = stood.cut(place).height() > place.height() / 2.0;
            assert!(!is_there, "{id:?} took the place of {other:?} at {place:?}");
        }
    }
}

/// The first choice that had stood and is still there stands where it did, however little it moves with each frame. Also where
/// it is laid out in another width since, as the drawer of contexts opens or closes by the person's press.
fn the_first_stays(before: &[Stood], now: &[(Id, Rect)]) {
    let mut choices = before.iter().filter(|it| is_verdict(&it.0));
    let first = choices.find_map(|(id, was, _)| Some((was, now.iter().find(|it| it.0 == *id)?)));
    if let Some((was, (id, is))) = first {
        // Of one that the edge of the view cuts, the edge that shows.
        let is_same = (is.top - was.top).abs() <= 1.0 || (is.bottom - was.bottom).abs() <= 1.0;
        assert!(is_same, "{id:?} went from {was:?} to {is:?}");
    }
}

fn is_verdict(id: &Id) -> bool {
    matches!(id, Id::View(InView::Approve(_) | InView::Deny(_)))
}

/// Whose side the walk's sub-agent is.
fn side() -> SubagentId {
    numbered(20).parse().unwrap()
}

/// The sub-agent's side of the session, or the main agent's.
fn at_side(is_beside: bool) -> Location {
    let Location::Session {
        context, session, ..
    } = session()
    else {
        unreachable!("it is a session");
    };
    Location::Session {
        context,
        session,
        agent: is_beside.then(side),
    }
}

/// What is chosen on a call, and whether for always.
fn all_chosen(window: &Shown, number: u32) -> (Option<bool>, bool) {
    let chat = window.app().app.state().shown_chat().unwrap();
    let own = chat.waits_with(ask(number));
    let own = own.map(|it| chat.chosen(chat.number(it).unwrap()));
    own.map_or((None, false), |it| (it.approves, it.always))
}

fn is_known(window: &Shown, number: u32) -> bool {
    let chat = window.app().app.state().shown_chat().unwrap();
    chat.waits_with(ask(number)).is_some()
}

/// What the walks met, so that a test can say that they met it.
#[derive(Debug, Default)]
struct Count {
    /// How often a press chose.
    chose: usize,
    /// How often one was for nothing, since the choice hadn't stood there.
    for_nothing: usize,
    /// How often one sent them all, and how often that was more than one.
    sent: usize,
    sent_more: usize,
    /// How often the notices lay over what leads to the next call.
    covered: usize,
    /// How often the drawer of contexts did, or a dialog.
    in_drawer: usize,
    /// How often the header's menu was open, which such a press closes.
    in_menu: usize,
    /// How often a choice came into view as the window was made larger.
    larger: usize,
    /// How often a press chose though the window got another size while it was held.
    turned: usize,
    /// How often a press led back to a side of the session that has calls.
    back: usize,
    /// How often a key brought back a choice that has the focus.
    brought: usize,
}

/// A walk that is there for what it meets: its seed, that in words, and how often it met it.
type Named = (u64, &'static str, fn(&Count) -> usize);

/// The steps of a walk so far, which it says with its seed where any of it fails.
struct Trail {
    seed: u64,
    steps: Vec<Step>,
}

impl Drop for Trail {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let Self { seed, steps } = self;
            eprintln!("seed {seed}, step {}: {steps:?}", steps.len());
        }
    }
}

/// Approves every call that nothing is chosen on, and for which that sends nothing.
fn decide_all_but_one(window: &mut Shown) {
    let screen = &mut window.app_mut().app;
    let state = screen.state();
    let Some(chat) = state.shown_chat() else {
        return;
    };
    let asks = chat.thread().shown().map(|it| it.asks().cloned());
    let open = |ask: &_| {
        let number = chat.number(ask);
        number.is_some_and(|it| chat.chosen(it).approves.is_none())
    };
    let asks: Vec<_> = asks.into_iter().flatten().filter(open).collect();
    let session = chat.id();
    for ask in asks.into_iter().skip(1) {
        screen.ask(Command::Choose(session, ask, Choice::Approve));
    }
}

/// How a walk presses.
const PRESSES: [By; 5] = [
    By::One,
    By::Two,
    By::Turned,
    By::Finger,
    By::Key(Key::Space),
];

fn walk(seed: u64, steps: usize, count: &mut Count) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut trail = Trail {
        seed,
        steps: Vec::new(),
    };
    let all = sizes();
    let mut calls: Vec<(u32, u32, usize)> = Vec::new();
    let mut next = 31;
    let told = |calls: &[(u32, u32, usize)]| -> Vec<String> {
        let each = calls.iter();
        let named = |name: u32| match name % 3 {
            0 => format!("c0/c{name}"),
            _ => format!("c{name}"),
        };
        each.map(|(number, name, lines)| lasting(*number, &named(*name), *lines))
            .collect()
    };
    with_side(&[]);
    let mut size = all[dice.roll(3)];
    let mut window = opened(size);
    let mut watch = Watch::default();
    watch.frame(&mut window, false);
    let mut at = Point::new(1.0, 1.0);
    let (mut meanwhile, mut is_beside) = (None, false);
    // The places that the person has seen, the last one last.
    let mut sides = vec![window.app().app.state().location()];
    for _ in 0..steps {
        let step = match dice.roll(24) {
            0..=2 if calls.len() < 5 => Step::Comes(dice.roll(calls.len() + 1), 1 + dice.roll(12)),
            3 if !calls.is_empty() => Step::Goes(dice.roll(calls.len())),
            4..=5 if !calls.is_empty() => Step::Swaps(dice.roll(calls.len())),
            6..=9 => Step::Passes([0.05, 0.3, 0.45, 1.0][dice.roll(4)]),
            10..=13 => Step::Aims(dice.roll(6), dice.roll(2)),
            14 => Step::Tabs,
            15 => Step::Wheels([-90.0, 60.0, 600.0, -600.0][dice.roll(4)]),
            16 if dice.roll(4) == 0 => Step::Sizes(dice.roll(3)),
            17 => Step::Presses(By::Key(Key::Enter)),
            18..=19 => Step::Meanwhile([None, Some(-90.0), Some(60.0), Some(600.0)][dice.roll(4)]),
            20 if dice.roll(2) == 0 => Step::Sides,
            21 if dice.roll(2) == 0 => Step::Covers([0.05, 0.4, 1.0][dice.roll(3)]),
            22 => Step::Leads,
            _ => Step::Presses(PRESSES[dice.roll(PRESSES.len())]),
        };
        trail.steps.push(step);
        let case = || format!("step {}", trail.steps.len());
        if window.app().app.state().shown_chat().is_none() {
            return;
        }
        // In half of the walks all but one are decided every now and then, or a press would seldom be the last.
        if seed % 2 == 1 && trail.steps.len().is_multiple_of(4) {
            decide_all_but_one(&mut window);
        }
        // The calls that show, of which nothing that comes moves the first away.
        let calls_shown = |window: &Shown| -> Vec<(Id, Rect)> {
            let page = window.app().page();
            let is_call = |id: &Id| matches!(id, Id::Region(Region::Ask(_)));
            let ids = page.ids().into_iter().map(|it| it.1);
            let ids: Vec<Id> = ids.filter(is_call).collect();
            drop(page);
            let there = ids.into_iter().filter(|it| !support::is_away(window, it));
            let there = there.map(|it| (it.clone(), support::extent(window, &it)));
            there.collect()
        };
        if matches!(step, Step::Comes(..) | Step::Goes(_) | Step::Swaps(_)) {
            // Calls that came as the last step ended have their place in the frame after that.
            for _ in 0..4 {
                let then = calls_shown(&window);
                watch.frame(&mut window, false);
                if calls_shown(&window) == then {
                    break;
                }
            }
        }
        let mut before = calls_shown(&window);
        // No more than an edge of one isn't what a person reads.
        before.retain(|it| support::shows(&window, &it.0).height() >= 48.0);
        let mut is_other = true;
        match step {
            Step::Comes(place, lines) => {
                calls.insert(place, (next, next, lines));
                next += 1;
            }
            Step::Goes(place) => {
                calls.remove(place);
            }
            Step::Swaps(place) => {
                calls[place].0 = next;
                next += 1;
            }
            _ => is_other = false,
        }
        if is_other {
            with_side(&told(&calls));
            let feed = window.app_mut().app.feed_mut();
            if feed.state.run(Command::Reload).is_err() {
                // A key or a press opened something over the page, or led elsewhere: this one is over.
                return;
            }
            let is_mixed = meanwhile.is_some();
            match meanwhile.take() {
                Some(Some(points)) => window.wheel(Wheel { points, lines: 0.0 }),
                Some(None) => window.tab(false),
                None => {}
            }
            watch.is_mixed = is_mixed;
            for _ in 0..2 {
                watch.frame(&mut window, false);
            }
            if is_mixed {
                continue;
            }
            let after = calls_shown(&window);
            let stays = before.iter().find_map(|(id, place)| {
                let page = window.app().page();
                let is_there = page.find(id).is_some();
                is_there.then(|| {
                    (
                        place.top,
                        after.iter().find(|it| it.0 == *id).map(|it| it.1.top),
                    )
                })
            });
            if let Some((was, now)) = stays {
                let is_same = now.is_some_and(|now| (now - was).abs() <= 1.0);
                assert!(
                    is_same,
                    "a call in view moved from {was} to {now:?}: {}",
                    case()
                );
            }
            continue;
        }
        match step {
            Step::Passes(seconds) => {
                for _ in 0..(seconds / FRAME) as usize {
                    watch.frame(&mut window, false);
                }
            }
            Step::Aims(which, option) => {
                let in_reach: Vec<_> = watch
                    .stands
                    .iter()
                    .filter(|it| !support::is_away(&window, &it.0))
                    .collect();
                if let Some((id, ..)) = in_reach.get(which % in_reach.len().max(1)) {
                    let shown = support::shows(&window, id);
                    let along = if option == 0 {
                        12.0
                    } else {
                        shown.width() * 0.75
                    };
                    at = Point::new(shown.left + along, shown.center().y);
                    window.point(at);
                    watch.frame(&mut window, false);
                }
            }
            Step::Tabs => {
                window.tab(false);
                watch.frame(&mut window, true);
            }
            Step::Wheels(points) => {
                window.wheel(native_surface::Wheel { points, lines: 0.0 });
                watch.frame(&mut window, true);
            }
            Step::Sizes(to) => {
                let in_view = |watch: &Watch, window: &Shown| -> Vec<Id> {
                    let all = watch.stands.iter().map(|it| &it.0);
                    let all = all.filter(|it| is_verdict(it) && !support::is_away(window, it));
                    all.cloned().collect()
                };
                let before = in_view(&watch, &window);
                let was = std::mem::replace(&mut size, all[to]);
                window.resize((size.0, size.1));
                watch.past.clear();
                watch.frame(&mut window, false);
                let now = in_view(&watch, &window);
                let has_new = now.iter().any(|it| !before.contains(it));
                count.larger += usize::from(has_new && size.1 > was.1);
            }
            Step::Meanwhile(what) => meanwhile = Some(what),
            Step::Sides => {
                is_beside = !is_beside;
                window.app_mut().app.ask(Command::Open(at_side(is_beside)));
                watch = Watch::default();
                sides.push(at_side(is_beside));
                for _ in 0..3 {
                    watch.frame(&mut window, true);
                }
            }
            Step::Leads => {
                // What it leads to follows what came into view by the last step, and a press before that shows is for nothing.
                watch.frame(&mut window, false);
                let next = Id::Region(Region::NextCall);
                if !is_there(&window, &next) || support::is_away(&window, &next) {
                    continue;
                }
                let on = support::shows(&window, &next).center();
                let lies_over = |(id, shown, _): (&Id, Rect, _)| {
                    matches!(id, Id::Notice(_) | Id::Region(Region::Notices)) && shown.contains(on)
                };
                if window.used().covers(&next) {
                    // The press would be on the dialog or the drawer that a key opened over the page.
                    count.in_drawer += 1;
                    continue;
                }
                let menu = support::heard(&window, &Id::HeaderMenu);
                if menu.is_some_and(|it| it.expanded == Some(true)) {
                    // A key opened the header's menu, which lies over that way: the press is for the row that is there, and decides
                    // nothing.
                    count.in_menu += 1;
                    window.click(on);
                    window.frame();
                    let menu = support::heard(&window, &Id::HeaderMenu);
                    let is_open = menu.is_some_and(|it| it.expanded == Some(true));
                    assert!(!is_open, "the menu stays open: {}", case());
                    assert_eq!(posts(&window), [], "{}", case());
                    return;
                }
                if window.app().places().any(lies_over) {
                    // The press would be on the list of notices, which is open over the page.
                    count.covered += 1;
                    continue;
                }
                window.click(on);
                // By the person's own hand, but to where they saw nothing yet: it stands there from the frame on that shows it.
                watch.frame(&mut window, true);
                watch.uncover();
                for _ in 0..3 {
                    watch.frame(&mut window, false);
                }
                let led = window.app().focus().cloned();
                let Some(led @ Id::Region(Region::Ask(_))) = led else {
                    panic!("it leads to {led:?}: {}", case());
                };
                let is_out = support::is_gone(&window, &led) || support::is_away(&window, &led);
                assert!(!is_out, "it leads out of view: {}", case());
                let (all, shows) = (
                    support::extent(&window, &led),
                    support::shows(&window, &led),
                );
                assert!(
                    (all.top - shows.top).abs() <= 1.0,
                    "it leads to {shows:?} of {all:?}: {}",
                    case()
                );
            }
            Step::Covers(seconds) => {
                window.app_mut().app.ask(Command::ShowHelp);
                for _ in 0..(seconds / FRAME) as usize + 1 {
                    window.frame();
                    watch.now += FRAME;
                }
                window.app_mut().app.ask(Command::Close);
                watch.uncover();
                watch.is_mixed = true;
                watch.frame(&mut window, false);
            }
            Step::Presses(by) => {
                let presses = if by == By::Two { 2 } else { 1 };
                for _ in 0..presses {
                    // Of one that has just come the state may not know yet.
                    let known = calls.iter().filter(|it| is_known(&window, it.0));
                    let had: Vec<_> = known.map(|it| (it.0, all_chosen(&window, it.0))).collect();
                    let focus = window.app().focus().cloned();
                    let stood = |id: &Id| watch.of(id).map(|it| watch.now - it.2);
                    let on: Vec<_> = watch
                        .stands
                        .iter()
                        .map(|it| (it.0.clone(), it.1, stood(&it.0).unwrap()))
                        .collect();
                    let is_down = |id: &Id| match by {
                        By::Key(_) => focus.as_ref() == Some(id),
                        _ => on.iter().any(|it| it.0 == *id && it.1.contains(at)),
                    };
                    let seen = |id: &Id| {
                        on.iter()
                            .any(|it| it.0 == *id && it.2 + FRAME * 1.5 >= STOOD)
                    };
                    let is_for_nothing = on.iter().any(|it| is_down(&it.0) && !seen(&it.0));
                    let does = |id: &Id, key| {
                        let page = window.app().page();
                        page.find(id).is_some_and(|it| {
                            it.refused.is_none()
                                && it.kind.acts_on(&native_interface::Press::from(key))
                        })
                    };
                    let brings_back = match (by, &focus) {
                        (By::Key(key), Some(id)) => does(id, key) && brings(&window, id),
                        _ => false,
                    };
                    let says_since = |id: &Id| {
                        let own = watch.says.iter().find(|it| it.0 == *id);
                        own.map(|it| watch.now - it.2)
                    };
                    let since: Vec<_> = watch.stands.iter().map(|it| it.0.clone()).collect();
                    let since: Vec<_> = since.into_iter().map(|it| (says_since(&it), it)).collect();
                    // What each button says that it sends, as the person sees it.
                    let said: Vec<_> = calls
                        .iter()
                        .filter(|it| is_known(&window, it.0))
                        .flat_map(|it| [(it.0, true), (it.0, false)])
                        .filter_map(|(number, approves)| {
                            let id = match approves {
                                true => approve(&window, number),
                                false => deny(&window, number),
                            };
                            let name = window.app().page().find(&id)?.name.to_string();
                            let state = window.app().app.state();
                            let chat = state.shown_chat()?;
                            let own = chat.waits_with(ask(number))?;
                            match state.decides(chat.id(), own, approves).ok()? {
                                Command::Decide(.., all) => {
                                    let is_said = match all.len() {
                                        1 => !name.contains(' '),
                                        _ => name.ends_with("and send all"),
                                    };
                                    assert!(is_said, "{name} sends {all:?}: {}", case());
                                    Some((id, all))
                                }
                                _ => {
                                    assert!(name.ends_with("this one"), "{name}: {}", case());
                                    None
                                }
                            }
                        })
                        .collect();
                    // Room for the reason comes by the person's own press, and pushes the buttons down.
                    let is_note = |id: &Id| matches!(id, Id::View(InView::AddNote(_)));
                    let opens = match by {
                        By::Key(_) => focus.as_ref().is_some_and(is_note),
                        _ => {
                            let mut all = places(&window).into_iter();
                            all.any(|it| it.1.contains(at) && is_note(&it.0))
                        }
                    };
                    let is_region = matches!(focus, Some(Id::Region(_)));
                    let scrolls = by == By::Key(Key::Space) && is_region;
                    match by {
                        By::Key(key) => window.key(key, Modifiers::NONE, true),
                        By::Finger | By::Turned => window.finger(at, true),
                        _ => window.button(at, false, true),
                    }
                    // Space scrolls the region that has the focus. And the first key that does something to a control that is
                    // scrolled away brings that back. A key that does nothing there, as Enter on a choice, brings nothing.
                    watch.frame(&mut window, scrolls || brings_back || opens);
                    if brings_back {
                        // Or the frame would be excused for nothing.
                        let is_out =
                            |id: &Id| !support::is_gone(&window, id) && brings(&window, id);
                        let is_out = focus.as_ref().is_some_and(is_out);
                        assert!(!is_out, "the key doesn't bring {focus:?} back: {}", case());
                        count.brought += usize::from(focus.as_ref().is_some_and(is_verdict));
                    }
                    if by == By::Turned {
                        let own = all.iter().position(|it| *it == size).unwrap();
                        size = all[(own + 1) % 3];
                        window.resize((size.0, size.1));
                        watch.past.clear();
                        watch.frame(&mut window, false);
                        // A call whose title was in view shows it in the new size too, and that waits for the finger to let go.
                        watch.past.clear();
                    }
                    // Whether it is under the finger yet as that lets go, and has stood there for as long.
                    let is_kept = |id: &Id, watch: &Watch| {
                        let own = watch.of(id);
                        own.is_some_and(|it| {
                            it.1.contains(at) && watch.now - it.2 + FRAME * 1.5 >= STOOD
                        })
                    };
                    let kept: Vec<_> = on.iter().map(|it| it.0.clone()).collect();
                    let kept = kept.into_iter().filter(|it| is_kept(it, &watch));
                    let kept: Vec<Id> = kept.collect();
                    let is_kept = |id: &Id| by != By::Turned || kept.contains(id);
                    match by {
                        By::Key(key) => window.key(key, Modifiers::NONE, false),
                        By::Finger | By::Turned => window.finger(at, false),
                        _ => window.button(at, false, false),
                    }
                    watch.frame(&mut window, opens);
                    if window.app().app.state().shown_chat().is_none() {
                        // A key led elsewhere.
                        return;
                    }
                    // Nothing goes without a press that said it would send all of this.
                    if let Some((post, sent)) = posts(&window).pop() {
                        let pressed = said.iter().find(|it| is_down(&it.0) && it.1 == sent);
                        let Some((id, _)) = pressed else {
                            panic!("sent {sent:?} where these say so: {said:?}: {}", case());
                        };
                        assert!(seen(id) && is_kept(id), "sent unseen: {}", case());
                        // It had said so for as long, too.
                        let own = since.iter().find(|it| it.1 == *id);
                        let own = own.and_then(|it| it.0).unwrap_or_default();
                        let has_said = own + FRAME * 1.5 >= STOOD;
                        assert!(has_said, "it said so for {own}: {}", case());
                        count.sent += 1;
                        count.sent_more += usize::from(sent.len() > 1);
                        // The service has them, and goes on.
                        calls.clear();
                        with_side(&[]);
                        let state = &mut window.app_mut().app.feed_mut().state;
                        for heard in [Heard::Started, Heard::Update(Update::Ended(Ending::Done))] {
                            state.hear(&post, heard);
                        }
                        watch = Watch::default();
                        for _ in 0..3 {
                            watch.frame(&mut window, true);
                        }
                        break;
                    }
                    let now_at = window.app().app.state().location();
                    if sides.last() != Some(&now_at) {
                        let is_back = sides.contains(&now_at)
                            && watch.stands.iter().any(|it| is_verdict(&it.0));
                        count.back += usize::from(is_back);
                        sides.push(now_at);
                    }
                    let mut chose = false;
                    for (number, was) in had {
                        let now = all_chosen(&window, number);
                        if now != was {
                            let id = match now.0 == was.0 {
                                true => Id::View(InView::Always(call(&window, number))),
                                false if now.0 == Some(false) => deny(&window, number),
                                false => approve(&window, number),
                            };
                            assert!(
                                is_down(&id),
                                "{number} chosen by a press elsewhere: {}",
                                case()
                            );
                            let is_seen = seen(&id) && is_kept(&id);
                            assert!(is_seen, "{number} chosen unseen: {}", case());
                            count.turned += usize::from(by == By::Turned);
                            chose = true;
                        }
                    }
                    count.chose += usize::from(chose);
                    count.for_nothing += usize::from(is_for_nothing && !chose);
                }
            }
            _ => unreachable!("{step:?}"),
        }
    }
}

/// Whatever comes when, a press chooses on no call, and sends nothing, where what it is on hadn't stood there for half a
/// second as a person saw it; and nothing that comes moves the first call in view that is still there.
#[test]
fn no_press_in_any_order_approves_what_had_not_stood_there() {
    let mut count = Count::default();
    (0..40).for_each(|seed| walk(seed, 60, &mut count));
    // What few walks meet has one of its own, kept for that. One that doesn't meet it any more, as where Tab has another stop, makes
    // way for a seed that does: `Count` of each of the first few hundred says which.
    let named: [Named; 5] = [
        (78, "the notices lie over the way to the next call", |it| {
            it.covered
        }),
        (230, "it chooses though the window turns under it", |it| {
            it.turned
        }),
        (275, "a larger window brings a choice into view", |it| {
            it.larger
        }),
        (67, "the header's menu lies over it", |it| it.in_menu),
        (170, "a key brings back the choice with the focus", |it| {
            it.brought
        }),
    ];
    for (seed, what, meets) in named {
        let mut own = Count::default();
        walk(seed, 60, &mut own);
        assert!(
            meets(&own) > 0,
            "{seed} no longer meets this: {what}: {own:?}"
        );
    }
    // The first forty meet the rest, the drawer over that way and a press that leads back to a side among it.
    let sent = count.sent > 2 && count.sent_more > 1;
    let has_met = count.in_drawer > 0 && count.back > 0;
    assert!(
        sent && has_met && count.chose > 5 && count.for_nothing > 5,
        "{count:?}"
    );
}

mod stress {
    use super::Since;

    #[test]
    #[ignore = "a stress test: it takes minutes"]
    fn no_press_in_far_more_orders_approves_what_had_not_stood_there() {
        let mut count = super::Count::default();
        (0..450).for_each(|seed| {
            let mut own = super::Count::default();
            super::walk(seed, 60, &mut own);
            println!("{seed}: {own:?}");
            count.chose += own.chose;
            count.for_nothing += own.for_nothing;
        });
        // These least counts keep the walk from passing where it does nothing, and say no more: how often it chooses is no
        // measure of the client.
        assert!(count.chose > 30 && count.for_nothing > 200, "{count:?}");
    }

    #[test]
    #[ignore = "a stress test: it takes minutes"]
    fn nothing_once_a_call_has_gone_brings_another_s_button_there_from_far_more_places() {
        let ups = [0.0, 60.0, 120.0, 240.0, 360.0, 480.0, 700.0];
        let all = [Since::Pressed, Since::Grows, Since::Lowered];
        let (wrong, in_view) = super::sweep(&all, &super::sizes(), &ups);
        println!("{in_view} in view");
        assert!(wrong.is_empty(), "{} are wrong: {wrong:#?}", wrong.len());
    }
}

/// Every choice among these that shows, by its call's number, and where its top is.
fn tops(window: &Shown, choices: &[(u32, Id)]) -> Vec<(u32, f32)> {
    let drawn = |id: &Id| is_there(window, id) && !support::is_away(window, id);
    let drawn = choices.iter().filter(|it| drawn(&it.1));
    drawn
        .map(|it| (it.0, support::extent(window, &it.1).top))
        .collect()
}

fn has(turns: &[String], calls: &[String]) {
    keeps(&Held {
        turns: turns.to_vec(),
        pending: calls.to_vec(),
        ..Held::default()
    });
}

/// A window on calls of so many lines, scrolled this far up from the end of the last of them, with each one's choice by its number.
fn scrolled(
    (turns, lines): (&[String], &[usize]),
    size: (f32, f32, TextSize),
    up: f32,
) -> (Shown, Vec<(u32, Id)>, Vec<String>) {
    let numbers = 31..31 + u32::try_from(lines.len()).unwrap();
    let calls = numbers.clone().zip(lines);
    let calls = calls.map(|(it, lines)| lasting(it, &format!("c{it}"), *lines));
    let calls: Vec<String> = calls.collect();
    has(turns, &calls);
    let mut window = opened(size);
    window.point(view(&window).center());
    for points in [-9000.0, up] {
        window.wheel(Wheel { points, lines: 0.0 });
        rest(&mut window);
    }
    window.stand();
    let choices = numbers.map(|it| (it, approve(&window, it))).collect();
    (window, choices, calls)
}

/// What was cut off here, and stands over calls that wait.
const CUT_OFF: &str = "It was cut off here.";

/// How often the conversation has the words that were cut off, for whoever reads it and whoever hears it.
fn cut_off_words(window: &Shown) -> usize {
    let transcript = window.app().app.transcript();
    let messages = transcript.conversation().messages().iter();
    let texts = messages
        .flat_map(|it| it.blocks())
        .flat_map(|it| it.texts());
    texts.filter(|it| it.as_str().contains(CUT_OFF)).count()
}

/// Where each of these stands of which at `least` so much shows.
fn stand(window: &Shown, all: &[Id], least: f32) -> Vec<Option<f32>> {
    let is_in_view = |id: &&Id| {
        let mut places = window.app().places();
        is_there(window, id) && places.any(|it| it.0 == *id && it.1.height() >= least)
    };
    let place = |id: &Id| {
        Some(id)
            .filter(is_in_view)
            .map(|id| support::extent(window, id).top)
    };
    all.iter().map(place).collect()
}

/// The service takes no line out of a conversation. The client has one that can leave: the words of an answer that was cut off
/// here, once a newer turn is read. They stay over a call that waits, however short the conversation is, and as the last of those
/// is decided. Where the newer turn is the one that they were of, they are read there, and once.
#[test]
fn words_that_were_cut_off_here_leave_no_call_to_move() {
    let first = fixture::turn(1, &[asked("And?"), answered("So.")]);
    // The names say of no agent that it made them, and so they show on this side.
    let calls = [31, 32].map(|it| lasting(it, &format!("other/c{it}"), 2));
    let mut in_view = 0;
    for size in sizes() {
        for is_kept in [false, true] {
            let case = format!("{size:?}, kept: {is_kept}");
            has(std::slice::from_ref(&first), &[]);
            let mut window = opened(size);
            super::go_to(&mut window, &Id::View(InView::Message));
            window.text("More?");
            window.press(Key::Enter, Modifiers::NONE);
            window.frame();
            let listens = window.app().app.state().listens();
            let mut posts = listens.into_iter();
            let post = posts.find(|it| matches!(it.source, Source::Message(..)));
            let post = post.unwrap();
            let words = Heard::Update(Update::Text {
                agent: None,
                delta: CUT_OFF.to_owned(),
            });
            let cut = Heard::Update(Update::Ended(Ending::Cut(None)));
            for heard in [Heard::Started, words, cut] {
                window.app_mut().app.feed_mut().state.hear(&post, heard);
            }
            has(std::slice::from_ref(&first), &calls);
            super::reload(&mut window);
            assert_eq!(cut_off_words(&window), 1, "{case}");
            let cards = [31, 32].map(|it| Id::Region(Region::Ask(call(&window, it))));
            window.point(view(&window).center());
            window.wheel(Wheel {
                points: 9000.0,
                lines: 0.0,
            });
            rest(&mut window);
            window.stand();
            let said = match is_kept {
                true => format!("{CUT_OFF} And this is the rest."),
                false => "Yes.".to_owned(),
            };
            let turns = [first.clone(), fixture::turn(2, &[answered(&said)])];
            // Another person decides the first, and a turn comes with that. Then they decide the last.
            for left in [&calls[1..], &[]] {
                // By less nobody knows of a call, as the screen has it.
                let was = stand(&window, &cards, window.app().app.theme().em(SEEN));
                in_view += was.iter().flatten().count();
                has(&turns, left);
                let feed = window.app_mut().app.feed_mut();
                feed.state.run(Command::Reload).unwrap();
                for frame in 0..40 {
                    window.frame();
                    let now = stand(&window, &cards, 1.0);
                    for (was, now) in was.iter().zip(&now) {
                        let is_same =
                            was.is_none_or(|was| now.is_some_and(|now| (was - now).abs() <= 1.0));
                        let left = left.len();
                        assert!(is_same, "{case}, {left} left, {frame}: {was:?} to {now:?}");
                    }
                }
                assert_eq!(cut_off_words(&window), 1, "{case}");
            }
        }
    }
    assert!(in_view >= 16, "{in_view}");
}

/// Conversations that have less over their calls than one of those is high, or far more, with the lines of each call, and which
/// of them go at once.
fn that_go() -> [(Vec<String>, &'static [usize], &'static [usize]); 7] {
    let short = vec![fixture::turn(1, &[asked("And?"), answered("So.")])];
    // More than a window holds.
    let mut long = super::whole::talk();
    long.truncate(8);
    [
        (short.clone(), &[12, 2], &[0]),
        (short.clone(), &[2, 2, 2], &[1]),
        (short.clone(), &[2, 2, 2, 2], &[0, 2]),
        (long.clone(), &[1, 1, 1], &[1]),
        (long, &[2, 2, 2, 2], &[1, 2]),
        (short.clone(), &[2, 12], &[0]),
        (short, &[1, 1, 1], &[0]),
    ]
}

/// A few of the sizes: with a wide window, a phone, and the largest text.
fn few_sizes() -> [(f32, f32, TextSize); 3] {
    let all = sizes();
    [all[0], all[2], all[4]]
}

/// The calls without these, as the client hears it.
fn go_now(window: &mut Shown, (turns, calls): (&[String], &[String]), gone: &[usize]) {
    let held = Held {
        turns: turns.to_vec(),
        pending: calls.to_vec(),
        ..Held::default()
    };
    let gone: Vec<String> = gone.iter().map(|it| format!("c{}", 31 + it)).collect();
    super::keeps_without(&held, |it| gone.iter().any(|gone| gone == it));
    let feed = window.app_mut().app.feed_mut();
    feed.state.run(Command::Reload).unwrap();
}

/// What happens once a call has gone, before the person presses where it stood.
#[derive(Clone, Copy, Debug)]
enum Since {
    /// They click beside it and press a key.
    Pressed,
    /// The conversation goes on above the calls.
    Grows,
    /// A phone's keyboard makes the window lower, and leaves again. In the stress test, and at the one position where it was wrong once.
    Lowered,
}

/// Each conversation in windows of these sizes, scrolled this far up from the last call, with each of what happens since: what was
/// wrong in each, and in how many of them the place of the call that went is in view.
fn sweep(sinces: &[Since], sizes: &[(f32, f32, TextSize)], ups: &[f32]) -> (Vec<String>, usize) {
    let (mut wrong, mut in_view) = (Vec::new(), 0);
    for (turns, lines, gone) in &that_go() {
        let all = sizes
            .iter()
            .flat_map(|size| ups.iter().map(move |up| (*size, *up)));
        for ((size, up), since) in all.flat_map(|it| sinces.iter().map(move |since| (it, *since))) {
            let count = turns.len();
            let case =
                format!("{count} turns, {lines:?} without {gone:?}, {size:?}, {up} up, {since:?}");
            match goes((turns, lines, gone), (size, up), since) {
                Ok(is_in_view) => in_view += usize::from(is_in_view),
                Err(what) => wrong.push(format!("{case}: {what}")),
            }
        }
    }
    (wrong, in_view)
}

/// Calls go, something else happens, and the person presses where the first of those stood. Says whether that was in view.
fn goes(
    (turns, lines, gone): (&[String], &[usize], &[usize]),
    (size, up): ((f32, f32, TextSize), f32),
    since: Since,
) -> Result<bool, String> {
    let (mut window, choices, calls) = scrolled((turns, lines), size, up);
    let its = choices[gone[0]].0;
    let own: Vec<_> = gone.iter().map(|at| choices[*at].0).collect();
    let was = tops(&window, &choices);
    let is_in_view = was.iter().any(|it| it.0 == its);
    let at = is_in_view.then(|| on_approve(&window, its));
    go_now(&mut window, (turns, &calls), gone);
    window.stand();
    let before = tops(&window, &choices);
    let stays = |it: &&(u32, f32)| !own.contains(&it.0);
    let mut left = was.iter().filter(stays);
    let is_same = left.all(|one| {
        let now = before.iter().find(|it| it.0 == one.0);
        now.is_some_and(|it| (one.1 - it.1).abs() <= 1.0)
    });
    if !is_same {
        return Err(format!("from {was:?} to {before:?} as it went"));
    }
    match since {
        Since::Pressed => {
            window.click(Point::new(2.0, 2.0));
            window.stand();
            window.press(Key::Char('x'), Modifiers::NONE);
        }
        Since::Grows => {
            let mut turns = turns.to_vec();
            for _ in 0..3 {
                let seq = u32::try_from(turns.len()).unwrap() + 1;
                turns.push(fixture::turn(seq, &[answered("It goes on.")]));
                go_now(&mut window, (&turns, &calls), gone);
                window.frame();
            }
        }
        Since::Lowered => {
            for height in [size.1 - 320.0, size.1] {
                window.resize((size.0, height));
                window.frame();
                window.stand();
            }
        }
    }
    window.stand();
    let now = tops(&window, &choices);
    if !matches!(since, Since::Lowered) && now != before {
        return Err(format!("from {before:?} to {now:?} by what came after"));
    }
    let Some(at) = at else {
        return Ok(false);
    };
    window.click(at);
    window.stand();
    let mut others = choices.iter().map(|it| it.0);
    if let Some(other) = others.find(|it| !own.contains(it) && chosen(&window, *it).is_some()) {
        return Err(format!("the press chose on {other}"));
    }
    match posts(&window).is_empty() {
        true => Ok(true),
        false => Err("the press sent".to_owned()),
    }
}

/// A call goes, or two do, wherever the person had scrolled, and something else happens. Nothing in view moves as it goes, nor does
/// another's button come to stand where its own was by what follows: a press there chooses on none and sends nothing, however long
/// after.
#[test]
fn nothing_once_a_call_has_gone_brings_another_s_button_there() {
    let (wrong, in_view) = sweep(
        &[Since::Pressed, Since::Grows],
        &few_sizes(),
        &[0.0, 240.0, 700.0],
    );
    println!("{in_view} in view");
    assert!(wrong.is_empty(), "{} are wrong: {wrong:#?}", wrong.len());
    assert!(in_view > 40, "{in_view}");
    // Where a card went that a phone's keyboard cut off, and another call's button came to stand in its place.
    let (turns, lines, gone) = &that_go()[1];
    let went = goes((turns, lines, gone), (sizes()[0], 360.0), Since::Lowered);
    assert_eq!(went, Ok(true));
}

/// How a person scrolls a call out of view.
#[derive(Clone, Copy, Debug)]
enum Way {
    Wheel(f32),
    Key(Key),
}

/// Once none of it is in view its room goes, and the person sees nothing of that, whichever way they scrolled, at either end of the
/// session, and where the window is made another size meanwhile.
#[test]
fn a_call_that_is_gone_gives_its_room_back_out_of_view_and_moves_nothing() {
    let mut went = [0; 2];
    let ways = [
        Way::Wheel(60.0),
        Way::Wheel(-60.0),
        Way::Key(Key::PageUp),
        Way::Key(Key::PageDown),
    ];
    for (turns, lines, gone) in that_go().into_iter().take(5) {
        for size in few_sizes() {
            for way in ways {
                let count = turns.len();
                let case = format!("{count} turns, {lines:?} without {gone:?}, {size:?}, {way:?}");
                let (mut window, choices, calls) = scrolled((&turns, lines), size, 0.0);
                go_to(&mut window, &choices[gone[0]].1);
                let own = call(&window, choices[gone[0]].0);
                go_now(&mut window, (&turns, &calls), gone);
                window.stand();
                window.point(view(&window).center());
                if matches!(way, Way::Key(_)) {
                    // The calls as a whole have it, and what scrolls hears their keys.
                    window.frame();
                }
                let mut before = tops(&window, &choices);
                for step in 0..30 {
                    match way {
                        Way::Wheel(points) => window.wheel(Wheel {
                            points: 2.0 * points,
                            lines: 0.0,
                        }),
                        Way::Key(key) => window.press(key, Modifiers::NONE),
                    }
                    window.frame();
                    let now = tops(&window, &choices);
                    let by = window.app().app.transcript().scrolled();
                    let by = match way {
                        Way::Wheel(_) => by.unwrap_or_default() as f32,
                        // All of it goes as the first does, the way the key says.
                        Way::Key(key) => {
                            let first = before.iter().find_map(|(number, was)| {
                                let is = now.iter().find(|it| it.0 == *number)?;
                                Some(was - is.1)
                            });
                            let by = first.unwrap_or_default();
                            let is_up = matches!(key, Key::Up | Key::PageUp);
                            assert!(if is_up { by <= 1.0 } else { by >= -1.0 }, "{case}: {by}");
                            by
                        }
                    };
                    for (number, was) in &before {
                        let is = now.iter().find(|it| it.0 == *number);
                        let is_near = is.is_none_or(|it| (it.1 - (was - by)).abs() <= 1.0);
                        assert!(
                            is_near,
                            "{case}, {step}: {number} from {was} by {by} to {is:?}"
                        );
                    }
                    before = now;
                }
                went[usize::from(matches!(way, Way::Key(_)))] += usize::from(!shows(&window, own));
                // Lower and higher, narrower and wider: once it is laid out so, nothing moves any more.
                let sizes = [
                    (size.0, size.1 - 180.0),
                    (size.0 - 40.0, size.1),
                    (size.0, size.1),
                ];
                for (width, height) in sizes {
                    window.resize((width, height));
                    window.frame();
                    window.frame();
                    let before = tops(&window, &choices);
                    window.stand();
                    assert_eq!(
                        tops(&window, &choices),
                        before,
                        "{case}, {width} by {height}"
                    );
                }
            }
        }
    }
    assert!(went.iter().all(|it| *it > 10), "{went:?}");
}

/// A sub-agent's call that waits is sent with this side's, so the last card here stays too while that waits, whatever is pressed:
/// what leads to the other side doesn't come up to where Approve was.
#[test]
fn a_call_that_is_gone_stays_while_one_waits_on_the_other_side() {
    for size in sizes() {
        let calls = [lasting(31, "c1", 2), lasting(32, "c0/c1", 2)];
        with_side(&calls);
        let mut window = opened(size);
        go_to_approve(&mut window, 31);
        window.rest();
        let at = on_approve(&window, 31);
        let own = call(&window, 31);
        let ask = Id::Region(Region::Ask(own));
        let stood = support::extent(&window, &ask);
        with_side(&calls[1..]);
        let feed = window.app_mut().app.feed_mut();
        feed.state.run(Command::Reload).unwrap();
        window.stand();
        window.click(Point::new(2.0, 2.0));
        window.stand();
        window.press(Key::Char('x'), Modifiers::NONE);
        window.stand();
        assert!(shows(&window, own), "{size:?}: it went");
        assert_eq!(support::extent(&window, &ask), stood, "{size:?}");
        let sides = window.app().app.state().location();
        window.click(at);
        window.stand();
        assert_eq!(window.app().app.state().location(), sides, "{size:?}");
        assert_eq!(posts(&window), [], "{size:?}");
    }
}

/// Tab and the key after it can come before one frame, as where that takes long. The button has stood for as long as it takes, and the
/// person scrolled it out of view: they went to it, and have not seen it since.
#[test]
fn a_key_that_comes_with_the_tab_before_it_decides_nothing_out_of_view() {
    for key in [Key::Enter, Key::Space] {
        with(&[lasting(31, "c1", 60)]);
        let mut window = opened(sizes()[0]);
        go_to_approve(&mut window, 31);
        let own = approve(&window, 31);
        window.tab(true);
        window.stand();
        window.point(view(&window).center());
        window.wheel(Wheel {
            points: 3000.0,
            lines: 0.0,
        });
        window.stand();
        assert!(support::is_away(&window, &own), "{key:?}: it is in view");
        window.tab(false);
        window.press(key, Modifiers::NONE);
        window.stand();
        assert_eq!(window.app().focus(), Some(&own), "{key:?}");
        assert_eq!(posts(&window), [], "{key:?}: it was sent unseen");
        in_view(&window, &own);
        window.press(key, Modifiers::NONE);
        window.stand();
        assert_eq!(posts(&window).len(), 1, "{key:?}: the next one is for it");
    }
}

/// The person chooses on one call, by which the button of the other comes to send both, and goes on to that and presses it, all
/// before a frame has shown what it says now.
#[test]
fn a_key_sends_nothing_by_a_button_that_changed_before_the_same_frame() {
    let calls = [lasting(31, "c1", 2), lasting(32, "c2", 2)];
    let on_first = || {
        let (window, _) = aimed(sizes()[0], &calls, 31);
        (approve(&window, 32), window)
    };
    let (other, mut window) = on_first();
    let mut tabs = 0;
    while window.app().focus() != Some(&other) {
        window.tab(false);
        window.frame();
        tabs += 1;
        assert!(tabs < 20, "Tab leads to no {other:?}");
    }
    let (other, mut window) = on_first();
    for is_down in [true, false] {
        window.key(Key::Enter, Modifiers::NONE, is_down);
    }
    (0..tabs).for_each(|_| window.tab(false));
    window.press(Key::Enter, Modifiers::NONE);
    window.stand();
    assert_eq!(chosen(&window, 31), Some(true));
    assert_eq!(window.app().focus(), Some(&other));
    assert_eq!(posts(&window), [], "it sent what it had never said");
    window.press(Key::Enter, Modifiers::NONE);
    window.stand();
    assert_eq!(posts(&window).len(), 1, "the next one is for it");
}

/// A button that comes to send them all is another one, also where it does so by the person's own choice on the other call: a
/// press that was on its way was for keeping this one alone.
#[test]
fn a_press_as_the_person_has_just_chosen_on_the_other_call_sends_nothing() {
    for (by, wait) in WAYS.into_iter().flat_map(|by| WAITS.map(|it| (by, it))) {
        let case = format!("{by:?}, {wait}");
        let calls = [lasting(31, "c1", 2), lasting(32, "c2", 2)];
        let (mut window, at) = aimed(sizes()[0], &calls, 32);
        let screen = &mut window.app_mut().app;
        let state = screen.state();
        let chat = state.shown_chat().unwrap();
        let other = chat.waits_with(ask(31)).unwrap();
        let keeps = state.decides(chat.id(), other, true).unwrap();
        assert!(matches!(keeps, Command::Choose(..)), "{case}");
        screen.ask(keeps);
        let is_met = presses(&mut window, at, by, &calls, wait);
        assert!(is_met, "{case}: it is no longer there to press");
        let is_seen = wait > STOOD;
        let sent = posts(&window);
        assert_eq!(sent.len(), usize::from(is_seen), "{case}");
        assert_eq!(chosen(&window, 32), is_seen.then_some(true), "{case}");
    }
}

/// The other of two calls goes shortly before a press on what sent both, or on what kept one: the press is for neither, until the
/// button that it is now has been seen.
#[test]
fn a_press_as_the_other_call_has_just_gone_sends_nothing() {
    for is_last in [true, false] {
        for (by, wait) in WAYS.into_iter().flat_map(|by| WAITS.map(|it| (by, it))) {
            let case = format!("{is_last}, {by:?}, {wait}");
            let calls = [lasting(31, "c1", 2), lasting(32, "c2", 2)];
            let (mut window, at) = aimed(sizes()[0], &calls, 31);
            if is_last {
                choose(&mut window, 32, true);
                window.stand();
            }
            let is_met = presses(&mut window, at, by, &calls[..1], wait);
            assert!(is_met, "{case}: it is no longer there to press");
            let is_seen = wait > STOOD;
            let sent = posts(&window);
            assert_eq!(sent.len(), usize::from(is_seen), "{case}");
            // By then it says that it sends this one alone.
            let all: Vec<_> = sent.iter().flat_map(|it| &it.1).map(|it| it.ask).collect();
            assert_eq!(all, vec![ask(31); usize::from(is_seen)], "{case}");
        }
    }
}

/// Also by a line at the edge of the view, as that line would go from before the person's eyes.
#[test]
fn a_call_that_is_gone_stays_while_a_line_of_it_shows() {
    for size in sizes() {
        let turns = super::whole::talk();
        let (mut window, choices, calls) = scrolled((&turns, &[2, 12, 8]), size, 0.0);
        go_to(&mut window, &choices[1].1);
        let own = call(&window, 32);
        let card = Id::Region(Region::Ask(own));
        let high = |window: &Shown| {
            let place = window.app().places().find(|it| *it.0 == card);
            place.map_or(0.0, |it| it.1.height())
        };
        window.point(view(&window).center());
        // Up, until no more than a line of it shows at the lower edge.
        for _ in 0..200 {
            if (1.0..20.0).contains(&high(&window)) {
                break;
            }
            let points = 12.0;
            window.wheel(Wheel { points, lines: 0.0 });
            rest(&mut window);
        }
        window.stand();
        assert!((1.0..20.0).contains(&high(&window)), "{size:?}");
        go_now(&mut window, (&turns, &calls), &[1]);
        window.stand();
        let showed = high(&window);
        window.press(Key::Char('x'), Modifiers::NONE);
        window.stand();
        assert!(shows(&window, own), "{size:?}: it went");
        assert_eq!(high(&window), showed, "{size:?}");
    }
}
