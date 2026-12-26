//! Calls that come, go or take another's place shortly before a press: whatever a person presses, and however, chooses on
//! nothing whose choice hadn't stood at that place for long enough to be seen.

use super::whole::{opened, places, with};
use super::*;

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
    /// The button goes down before the calls change, and up after.
    Held,
    Finger,
    Key(Key),
}

const ALL: [By; 5] = [By::One, By::Two, By::Held, By::Finger, By::Key(Key::Space)];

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

/// Where the first option of a call's choice is.
fn approve(window: &Shown, number: u32) -> Point {
    let choice = support::shows(window, &verdict(window, number));
    Point::new(choice.left + 12.0, choice.center().y)
}

/// Where what is a call's own stands.
fn of_call(window: &Shown, number: u32) -> Vec<(Id, Rect)> {
    let call = call(window, number);
    let own = |id: &Id| {
        let is_part =
            matches!(id, Id::Region(Region::Ask(it) | Region::AskedPart(it, _)) if *it == call);
        is_part || matches!(id, Id::View(InView::Verdict(it)) if *it == call)
    };
    let all = places(window).into_iter();
    all.filter(|(id, _)| own(id)).collect()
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

/// A window whose first call waits, with the pointer on its Approve and the focus on its choice.
fn aimed(size: (f32, f32, TextSize), calls: &[String], number: u32) -> (Shown, Point) {
    with(calls);
    let mut window = opened(size);
    go_to_verdict(&mut window, number);
    window.rest();
    let at = approve(&window, number);
    window.point(at);
    window.stand();
    (window, at)
}

/// Presses, with the calls changed to these a time before that.
fn presses(window: &mut Shown, at: Point, by: By, calls: &[String], wait: f64) {
    if by == By::Held {
        window.button(at, false, true);
        window.frame();
    }
    become_now(window, calls);
    pass(window, wait);
    match by {
        By::One => window.click(at),
        By::Two => {
            window.click(at);
            window.click(at);
        }
        By::Held => window.button(at, false, false),
        By::Finger => {
            window.finger(at, true);
            window.frame();
            window.finger(at, false);
        }
        By::Key(key) => window.press(key, Modifiers::NONE),
    }
    window.frame();
}

#[test]
fn a_call_that_joins_another_moves_nothing_and_is_never_chosen_on_by_a_press_on_that() {
    for size in sizes() {
        for wait in [0.05, 0.3, 1.0] {
            for by in ALL {
                let case = format!("{size:?}, {wait}, {by:?}");
                let first = lasting(31, "c1", 2);
                let (mut window, at) = aimed(size, std::slice::from_ref(&first), 31);
                let stood = of_call(&window, 31);
                // The service names the new one first.
                let both = [lasting(32, "c2", 2), first];
                presses(&mut window, at, by, &both, wait);
                same(&of_call(&window, 31), &stood, &format!("{case}: it moved"));
                assert_eq!(
                    chosen(&window, 31),
                    Some(true),
                    "{case}: it is a press on it"
                );
                assert_eq!(chosen(&window, 32), None, "{case}");
                rest(&mut window);
                same(&of_call(&window, 31), &stood, &format!("{case}: later"));
                assert_eq!(posts(&window), [], "{case}");
            }
        }
    }
}

#[test]
fn a_call_that_took_the_place_of_another_is_chosen_on_once_it_has_stood_there() {
    for size in sizes() {
        for wait in [0.05, 0.3, 1.0] {
            for by in ALL {
                let case = format!("{size:?}, {wait}, {by:?}");
                let (mut window, at) = aimed(size, &[lasting(31, "c1", 2)], 31);
                presses(&mut window, at, by, &[lasting(33, "c1", 2)], wait);
                let is_there = is_there(&window, &verdict(&window, 33));
                let is_on = is_there && !support::is_away(&window, &verdict(&window, 33));
                let is_under = is_on && approve(&window, 33) == at;
                let is_apart = matches!(by, By::Held | By::Key(_));
                assert!(is_apart || is_under, "{case}: it stands there");
                // No key presses it: the focus is on none that a person hasn't gone to.
                let is_seen = wait > STOOD && matches!(by, By::One | By::Two | By::Finger);
                assert_eq!(chosen(&window, 33), is_seen.then_some(true), "{case}");
                rest(&mut window);
                assert_eq!(chosen(&window, 33), is_seen.then_some(true), "{case}");
                assert_ne!(window.app().focus(), Some(&SEND), "{case}");
            }
        }
    }
}

#[test]
fn a_call_stays_where_it_is_as_the_one_over_it_is_decided_elsewhere() {
    for size in sizes() {
        for by in ALL {
            let case = format!("{size:?}, {by:?}");
            let own = lasting(32, "c2", 2);
            let (mut window, at) = aimed(size, &[lasting(31, "c1", 1), own.clone()], 32);
            // Of a small window the first has gone from view already, and else it is wheeled there.
            let first = verdict(&window, 31);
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
            let at = Point::new(at.x, approve(&window, 32).y);
            window.point(at);
            window.stand();
            let stood = of_call(&window, 32);
            presses(&mut window, at, by, &[own], 0.3);
            same(&of_call(&window, 32), &stood, &format!("{case}: it moved"));
            assert_eq!(chosen(&window, 32), Some(true), "{case}");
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

/// Another width makes a call lower or higher: a person reads on as far down it as they were, from the first frame on.
#[test]
fn a_call_stays_in_view_as_the_window_gets_another_width() {
    let clause = "word for word ".repeat(400);
    let given = format!(r#"{{"clause":"{clause}"}}"#);
    let long = pending(&numbered(31), "c1", "extract", &given);
    for large in [TextSize::Regular, TextSize::Largest] {
        with(&[long.clone(), lasting(32, "c2", 2)]);
        let mut window = opened((390.0, 844.0, large));
        go_to_verdict(&mut window, 31);
        window.rest();
        window.wheel(native_surface::Wheel {
            points: 200.0,
            lines: 0.0,
        });
        window.rest();
        let ask = Id::Region(Region::Ask(call(&window, 31)));
        // How far down it the top of what shows of it is.
        let down = |window: &Shown| {
            let (all, shows) = (support::extent(window, &ask), support::shows(window, &ask));
            assert!(shows.height() >= 48.0, "{large:?}: {shows:?} of {all:?}");
            (shows.top - all.top) / all.height()
        };
        let before = down(&window);
        assert!(before > 0.5, "{before}");
        for width in [1280.0, 600.0, 390.0] {
            window.resize((width, 844.0));
            for frame in 0..6 {
                window.frame();
                let now = down(&window);
                assert!(
                    (now - before).abs() < 0.1,
                    "{large:?}, {width}, {frame}: {now}"
                );
            }
        }
    }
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
            // What sends them stands beneath the last of the calls.
            let own = |id: &Id| [&next, &SEND].contains(&id);
            let all = places(window).into_iter();
            all.filter(|(id, _)| !own(id) && !support::is_away(window, id))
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
    /// The pointer goes to an option of a call that shows, or of what sends.
    Aims(usize, usize),
    Presses(By),
    Tabs,
    Wheels(f32),
    Sizes(usize),
}

/// What a person sees of what decides, and since when it stands there. It is worked out from what each frame drew, and
/// knows nothing of how the client guards it.
#[derive(Default)]
struct Watch {
    now: f64,
    /// Each with its place, and since when that is.
    stands: Vec<(Id, Rect, f64)>,
    /// What the person scrolled out of view, and since when it had stood: they find it again by scrolling back.
    away: Vec<(Id, f64)>,
    /// All that is on the page, and since when: what came out of view a person finds by scrolling there.
    came: Vec<(Id, f64)>,
}

impl Watch {
    /// Shows a frame. What the person's own hand moved in it, and nothing else could have, hasn't been moved.
    fn frame(&mut self, window: &mut Shown, is_by_hand: bool) {
        window.frame();
        self.now += FRAME;
        let is_it = |id: &Id| matches!(id, Id::View(InView::Verdict(_) | InView::Decide));
        let mut drawn: Vec<(Id, Rect)> = places(window);
        drawn.retain(|it| is_it(&it.0));
        let there = window.app().page().ids().into_iter().map(|it| it.1);
        let there: Vec<Id> = there.filter(is_it).collect();
        self.came.retain(|it| there.contains(&it.0));
        for id in there {
            if !self.came.iter().any(|it| it.0 == id) {
                self.came.push((id, self.now));
            }
        }
        let before = std::mem::take(&mut self.stands);
        self.stands = drawn
            .into_iter()
            .map(|(id, place)| {
                let was = before.iter().find(|it| it.0 == id);
                let near = |it: &&(Id, Rect, f64)| {
                    (it.1.top - place.top).abs() <= 1.0 && (it.1.left - place.left).abs() <= 1.0
                };
                let since = was.filter(|it| is_by_hand || near(it));
                let known = self.away.iter().chain(&self.came).filter(|_| is_by_hand);
                let away = known.into_iter().find(|it| it.0 == id);
                let since = since.map(|it| it.2).or(away.map(|it| it.1));
                (id, place, since.unwrap_or(self.now))
            })
            .collect();
        let is_there = |id: &Id| self.stands.iter().any(|it| it.0 == *id);
        self.away.retain(|it| !is_there(&it.0));
        if is_by_hand {
            let gone = before.into_iter().filter(|it| !is_there(&it.0));
            self.away.extend(gone.map(|(id, _, since)| (id, since)));
        }
    }

    fn of(&self, id: &Id) -> Option<&(Id, Rect, f64)> {
        self.stands.iter().find(|it| it.0 == *id)
    }
}

fn is_known(window: &Shown, number: u32) -> bool {
    let chat = window.app().app.state().shown_chat().unwrap();
    chat.waits_with(ask(number)).is_some()
}

/// How often a press chose, and how often one was for nothing since the choice hadn't stood there.
type Count = (usize, usize);

fn walk(seed: u64, steps: usize, count: &mut Count) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut trail: Vec<Step> = Vec::new();
    let all = sizes();
    let mut calls: Vec<(u32, u32, usize)> = Vec::new();
    let mut next = 31;
    let told = |calls: &[(u32, u32, usize)]| -> Vec<String> {
        let each = calls.iter();
        each.map(|(number, name, lines)| lasting(*number, &format!("c{name}"), *lines))
            .collect()
    };
    with(&[]);
    let mut window = opened(all[dice.roll(3)]);
    let mut watch = Watch::default();
    watch.frame(&mut window, false);
    let mut at = Point::new(1.0, 1.0);
    for _ in 0..steps {
        let step = match dice.roll(20) {
            0..=2 if calls.len() < 5 => Step::Comes(dice.roll(calls.len() + 1), 1 + dice.roll(12)),
            3 if !calls.is_empty() => Step::Goes(dice.roll(calls.len())),
            4..=5 if !calls.is_empty() => Step::Swaps(dice.roll(calls.len())),
            6..=9 => Step::Passes([0.05, 0.3, 0.45, 1.0][dice.roll(4)]),
            10..=13 => Step::Aims(dice.roll(6), dice.roll(2)),
            14 => Step::Tabs,
            15 => Step::Wheels([-90.0, 60.0, 600.0, -600.0][dice.roll(4)]),
            16 if dice.roll(4) == 0 => Step::Sizes(dice.roll(3)),
            17 => Step::Presses(By::Key(Key::Enter)),
            _ => Step::Presses(ALL[dice.roll(ALL.len())]),
        };
        trail.push(step);
        let case = || format!("seed {seed}: {trail:?}");
        if window.app().app.state().shown_chat().is_none() {
            return;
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
            with(&told(&calls));
            let feed = window.app_mut().app.feed_mut();
            if feed.state.run(Command::Reload).is_err() {
                // A key or a press opened something over the page, or led elsewhere: this one is over.
                return;
            }
            for _ in 0..2 {
                watch.frame(&mut window, false);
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
            Step::Sizes(size) => {
                let (width, height, _) = all[size];
                window.resize((width, height));
                watch.frame(&mut window, false);
            }
            Step::Presses(by) => {
                let presses = if by == By::Two { 2 } else { 1 };
                for _ in 0..presses {
                    // Of one that has just come the state may not know yet.
                    let known = calls.iter().filter(|it| is_known(&window, it.0));
                    let had: Vec<_> = known.map(|it| (it.0, chosen(&window, it.0))).collect();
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
                    match by {
                        By::Key(key) => window.key(key, Modifiers::NONE, true),
                        By::Finger => window.finger(at, true),
                        _ => window.button(at, false, true),
                    }
                    // Space scrolls the region that has the focus.
                    let is_key = matches!(by, By::Key(_));
                    let scrolls = is_key && matches!(focus, Some(Id::Region(_)));
                    watch.frame(&mut window, scrolls);
                    match by {
                        By::Key(key) => window.key(key, Modifiers::NONE, false),
                        By::Finger => window.finger(at, false),
                        _ => window.button(at, false, false),
                    }
                    watch.frame(&mut window, false);
                    let listens = window.app().app.state().listens();
                    if listens
                        .iter()
                        .any(|it| matches!(it.source, Source::Decisions(..)))
                    {
                        assert!(is_down(&SEND) && seen(&SEND), "sent unseen: {}", case());
                        return;
                    }
                    if window.app().app.state().shown_chat().is_none() {
                        // A key led elsewhere.
                        return;
                    }
                    let mut chose = false;
                    for (number, was) in had {
                        if chosen(&window, number) != was {
                            let id = verdict(&window, number);
                            assert!(
                                is_down(&id),
                                "{number} chosen by a press elsewhere: {}",
                                case()
                            );
                            assert!(seen(&id), "{number} chosen unseen: {}", case());
                            chose = true;
                        }
                    }
                    count.0 += usize::from(chose);
                    count.1 += usize::from(is_for_nothing && !chose);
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
    let mut count = (0, 0);
    (0..40).for_each(|seed| walk(seed, 60, &mut count));
    assert!(count.0 > 10 && count.1 > 5, "{count:?}");
}

mod stress {
    #[test]
    #[ignore = "a stress test: it takes minutes"]
    fn no_press_in_far_more_orders_approves_what_had_not_stood_there() {
        let mut count = (0, 0);
        (100..400).for_each(|seed| super::walk(seed, 60, &mut count));
        println!("chose {}, for nothing {}", count.0, count.1);
        assert!(count.0 > 100 && count.1 > 100, "{count:?}");
    }
}
