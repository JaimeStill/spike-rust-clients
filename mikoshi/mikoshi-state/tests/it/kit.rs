//! What a key means in a place, and the small parts of a view's state, with commands that are only words.

use std::cell::{Cell, RefCell};
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use mikoshi_fixture::server::{SOON, runtime};
use mikoshi_state::kit::bell::Bell;
use mikoshi_state::kit::controls::{Key, Kind, Modifiers, Place, Press, Shortcut, route};
use mikoshi_state::kit::history::{History, LIMIT};
use mikoshi_state::kit::jobs::{Ended, Jobs};
use mikoshi_state::kit::known::Known;
use mikoshi_state::kit::list::{Growing, Rest, again};
use mikoshi_state::kit::load::Load;
use mikoshi_state::kit::notices::{Notice, Notices};
use mikoshi_state::kit::resend::resend;
use mikoshi_state::kit::streams::{End, Piece, Sink, Streams, Taken};
use native_core::error::Error as ServiceError;
use native_core::page::{At, Page, PageRequest};
use native_http::runtime::{Runtime, pause};

const KEYS: [Key; 17] = [
    Key::Enter,
    Key::Space,
    Key::Escape,
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::Home,
    Key::End,
    Key::Char('t'),
    Key::Char('T'),
    Key::Char('?'),
    Key::Char('/'),
    Key::Char('x'),
    Key::Char('é'),
    Key::Char('h'),
    Key::Char('k'),
];

type Word = &'static str;

/// The next piece, waiting for it, with an end acknowledged at once.
fn piece(streams: &mut Streams<u8, u32>, bell: &Bell) -> (u8, Piece<u32>) {
    loop {
        if let Some((request, taken)) = streams.next(|_, _| true) {
            return (request, taken.into_piece(|tag| streams.acknowledge(tag)));
        }
        assert!(bell.wait(Instant::now() + SOON), "nothing comes");
    }
}

/// The next work that has ended, waiting for it.
fn ended(jobs: &mut Jobs<u8, u8>, bell: &Bell) -> Ended<u8, u8> {
    loop {
        if let Some(ended) = jobs.ended() {
            return ended;
        }
        assert!(bell.wait(Instant::now() + SOON), "nothing ends");
    }
}

/// What each key means on a control, by the ARIA Authoring Practices Guide's pattern for it, and not by what the code does. Of a
/// group of radio buttons it has: with none checked the focus is on the first; Space checks the one with the focus; Right and
/// Down go from there to the next and check it, from the last to the first; Left and Up to the one before, from the first to
/// the last.
type Means = Vec<(Key, Word)>;

fn roles() -> Vec<(Kind<Word>, Means)> {
    let options = ["one", "two", "three"]
        .map(|it| (it.to_owned(), it))
        .to_vec();
    let choice = |chosen| Kind::Choice {
        keys: Vec::new(),
        chosen,
        options: options.clone(),
    };
    let alone = |chosen| Kind::Choice {
        keys: Vec::new(),
        chosen,
        options: vec![("only".to_owned(), "only")],
    };
    // Up is this one's own, and Right means nothing here.
    let own = |chosen| Kind::Choice {
        keys: vec![(Key::Up, Some("above")), (Key::Right, None)],
        chosen,
        options: options.clone(),
    };
    let own_means = |down, left| vec![(Key::Up, "above"), (Key::Down, down), (Key::Left, left)];
    vec![
        (Kind::Inert, vec![]),
        (alone(Some(0)), vec![]),
        (
            alone(None),
            [Key::Space, Key::Down, Key::Right, Key::Up, Key::Left]
                .map(|key| (key, "only"))
                .to_vec(),
        ),
        (own(None), {
            let mut keys = own_means("two", "three");
            keys.push((Key::Space, "one"));
            keys
        }),
        (own(Some(1)), own_means("three", "one")),
        (
            Kind::Button("press"),
            vec![(Key::Enter, "press"), (Key::Space, "press")],
        ),
        (Kind::Link("follow"), vec![(Key::Enter, "follow")]),
        (
            Kind::Check {
                checked: true,
                toggle: "toggle",
            },
            vec![(Key::Space, "toggle")],
        ),
        (
            Kind::Field { submit: "submit" },
            vec![(Key::Enter, "submit")],
        ),
        (
            Kind::Area {
                submit: "submit",
                urgent: "urgent",
            },
            vec![(Key::Enter, "submit")],
        ),
        (Kind::Lines, vec![]),
        (
            choice(None),
            vec![
                (Key::Space, "one"),
                (Key::Down, "two"),
                (Key::Right, "two"),
                (Key::Up, "three"),
                (Key::Left, "three"),
            ],
        ),
        (
            choice(Some(0)),
            vec![
                (Key::Up, "three"),
                (Key::Left, "three"),
                (Key::Down, "two"),
                (Key::Right, "two"),
            ],
        ),
        (
            choice(Some(1)),
            vec![
                (Key::Up, "one"),
                (Key::Left, "one"),
                (Key::Down, "three"),
                (Key::Right, "three"),
            ],
        ),
        (
            choice(Some(2)),
            vec![
                (Key::Up, "two"),
                (Key::Left, "two"),
                (Key::Down, "one"),
                (Key::Right, "one"),
            ],
        ),
        (
            Kind::Row {
                activate: Some("choose"),
                moves: vec![(Key::Up, "above"), (Key::End, "last")],
                acts: vec![(Key::Right, "open")],
            },
            vec![
                (Key::Enter, "choose"),
                (Key::Space, "choose"),
                (Key::Up, "above"),
                (Key::End, "last"),
                (Key::Right, "open"),
            ],
        ),
    ]
}

fn modifiers() -> impl Iterator<Item = Modifiers> {
    (0..16).map(|bits| Modifiers {
        shift: bits & 1 != 0,
        control: bits & 2 != 0,
        alt: bits & 4 != 0,
        meta: bits & 8 != 0,
    })
}

#[test]
fn every_key_in_every_place_means_one_thing_or_nothing() {
    let shortcuts = [('t', "tree"), ('?', "help"), ('/', "find")]
        .map(|(character, command)| Shortcut { character, command });
    let mut tried = 0;
    for (role, means) in roles() {
        for (leave, hears_shortcuts) in [
            (None, false),
            (None, true),
            (Some("leave"), false),
            (Some("leave"), true),
        ] {
            let place = Place {
                kind: role.clone(),
                leave,
                hears_shortcuts,
            };
            for key in KEYS {
                for modifiers in modifiers() {
                    for (repeated, composed) in
                        [(false, false), (true, false), (false, true), (true, true)]
                    {
                        let press = Press {
                            key,
                            modifiers,
                            repeated,
                            composed,
                        };
                        let is_plain = modifiers == Modifiers::NONE;
                        let own = means.iter().find(|(known, _)| *known == key);
                        let own = own.map(|(_, command)| *command).filter(|_| is_plain);
                        let is_command = !modifiers.shift
                            && !modifiers.alt
                            && (modifiers.control != modifiers.meta);
                        let is_area = matches!(role, Kind::Area { .. });
                        let is_urgent = is_area && is_command && key == Key::Enter;
                        let own = if is_urgent { Some("urgent") } else { own };
                        let goes_on = ["one", "two", "three", "only", "above", "last"];
                        let shift_at_most = Modifiers {
                            shift: false,
                            ..modifiers
                        } == Modifiers::NONE;
                        let takes_letters = role.takes_text();
                        let anywhere = match key {
                            Key::Escape if is_plain => leave,
                            Key::Char('t' | 'T') if is_plain => Some("tree"),
                            Key::Char('?') if shift_at_most => Some("help"),
                            Key::Char('/') if shift_at_most => Some("find"),
                            _ => None,
                        };
                        let anywhere = anywhere
                            .filter(|_| key == Key::Escape || (hears_shortcuts && !takes_letters));
                        let expected = match own.or(anywhere) {
                            _ if composed => None,
                            Some(command)
                                if repeated
                                    && (key == Key::Space || !goes_on.contains(&command)) =>
                            {
                                None
                            }
                            command => command,
                        };
                        assert_eq!(
                            route(&press, &place, &shortcuts),
                            expected,
                            "{press:?} {place:?}"
                        );
                        tried += 1;
                    }
                }
            }
        }
    }
    assert_eq!(tried, 16 * 4 * 17 * 16 * 4);
}

#[test]
fn a_click_and_enter_send_the_same_command() {
    for (role, means) in roles() {
        let Some(clicked) = role.click().copied() else {
            continue;
        };
        assert!(
            means.iter().any(|(_, command)| *command == clicked),
            "{role:?}"
        );
        let key = if matches!(role, Kind::Check { .. }) {
            Key::Space
        } else {
            Key::Enter
        };
        let place = Place {
            kind: role,
            leave: None,
            hears_shortcuts: true,
        };
        assert_eq!(route(&Press::from(key), &place, &[]), Some(clicked));
    }
}

#[test]
fn a_choice_is_made_by_picking_one_of_its_options() {
    for (role, _) in roles() {
        let is_choice = matches!(&role, Kind::Choice { options, .. } if options.len() > 1);
        assert_eq!(role.pick(1).copied(), is_choice.then_some("two"));
        assert_eq!(role.pick(3), None);
    }
}

#[test]
fn a_changed_role_keeps_every_way_of_using_it() {
    for (role, means) in roles() {
        let place = Place {
            kind: role.map(str::len),
            leave: None,
            hears_shortcuts: false,
        };
        for key in KEYS {
            let own = means.iter().find(|(known, _)| *known == key);
            let expected = own.map(|(_, command)| command.len());
            assert_eq!(route(&Press::from(key), &place, &[]), expected);
        }
    }
}

#[test]
fn back_and_forward_retrace_the_way_until_a_new_one_is_taken() {
    let mut history = History::default();
    assert_eq!(history.back('a', |_| true), None);
    assert_eq!(history.forward('a', |_| true), None);
    history.leave('a');
    history.leave('b');
    assert_eq!(history.back('c', |_| true), Some('b'));
    assert_eq!(history.back('b', |_| true), Some('a'));
    assert!(!history.has_back(|_| true) && history.has_forward(|_| true));
    assert_eq!(history.forward('a', |_| true), Some('b'));
    history.leave('b');
    assert!(history.has_back(|_| true) && !history.has_forward(|_| true));
    assert_eq!(history.back('d', |_| true), Some('b'));
}

#[test]
fn back_lets_go_of_the_oldest_place_past_its_limit_and_knows_the_near_ones() {
    let mut history = History::default();
    for place in 0..LIMIT + 2 {
        history.leave(place);
    }
    assert_eq!(history.near(2).collect::<Vec<_>>(), [&LIMIT, &(LIMIT + 1)]);
    let near: Vec<usize> = history.nearest(2).map(|place| *place).collect();
    assert_eq!(near, [LIMIT + 1, LIMIT]);
    let far: Vec<usize> = history.beyond(2).map(|place| *place).collect();
    assert_eq!(far, (2..LIMIT).collect::<Vec<_>>());
    let mut at = LIMIT + 2;
    while let Some(to) = history.back(at, |_| true) {
        assert_eq!(to, at - 1);
        at = to;
    }
    assert_eq!(at, 2, "the first two are gone");
    history.forward(at, |_| true);
    // The next each way, and no more of either.
    assert_eq!(history.near(1).collect::<Vec<_>>(), [&2, &4]);
    let near: Vec<_> = history.nearest(9).map(|place| *place).collect();
    assert_eq!(near[..2], [2, 4]);
}

/// What is put ahead comes before what was ahead, is taken from there alone, and is let go of last.
#[test]
fn a_place_is_put_just_ahead_and_taken_out_again() {
    let mut history = History::default();
    for place in [1, 2] {
        history.leave(place);
    }
    history.back(3, |_| true);
    history.put_ahead(9);
    assert_eq!(history.near(9).copied().collect::<Vec<_>>(), [1, 3, 9]);
    assert_eq!(history.take_ahead(|it| *it == 3), None);
    assert_eq!(history.take_ahead(|it| *it == 9), Some(9));
    for place in 10..10 + LIMIT {
        history.put_ahead(place);
    }
    assert_eq!(history.near(LIMIT + 1).count(), 1 + LIMIT);
    assert!(!history.has_forward(|it| *it == 3), "the furthest went");
}

#[test]
fn a_place_is_unfolded_into_the_two_that_it_was() {
    let unfold = |history: &mut History<String>| {
        history.unfold(|place| place.find('/').map(|at| place.drain(..=at).collect()));
    };
    let mut history = History::default();
    for place in ["a", "b/c", "d", "e/f"] {
        history.leave(place.to_owned());
    }
    history.back("g".to_owned(), |_| true);
    history.back("e/f".to_owned(), |_| true);
    unfold(&mut history);
    let mut at = "d".to_owned();
    let mut ahead = Vec::new();
    while let Some(to) = history.forward(at.clone(), |_| true) {
        ahead.push(to.clone());
        at = to;
    }
    assert_eq!(ahead, ["e/", "f", "g"]);
    let mut behind = Vec::new();
    while let Some(to) = history.back(at.clone(), |_| true) {
        behind.push(to.clone());
        at = to;
    }
    assert_eq!(behind, ["f", "e/", "d", "c", "b/", "a"]);

    for _ in 0..LIMIT {
        history.leave("x/y".to_owned());
    }
    unfold(&mut history);
    assert_eq!(history.near(usize::MAX).count(), LIMIT);
}

/// A place that shows nothing else is passed and not dropped: it may show something else later.
#[test]
fn back_and_forward_pass_what_shows_nothing_else_and_lose_none_of_it() {
    let mut history = History::default();
    for place in ['a', 'b', 'c', 'd'] {
        history.leave(place);
    }
    let is_other = |it: &char| !['c', 'd'].contains(it);
    assert!(history.has_back(is_other));
    assert_eq!(history.back('e', is_other), Some('b'));
    assert_eq!(history.near(9).collect::<String>(), "aedc");
    assert_eq!(history.forward('b', is_other), Some('e'));
    assert_eq!(history.near(9).collect::<String>(), "abcd");
    // Where nothing else shows, nobody goes anywhere.
    assert!(!history.has_back(|_| false));
    assert_eq!(history.back('e', |_| false), None);
    assert_eq!(history.near(9).collect::<String>(), "abcd");
    assert!(!history.has_forward(|_| true));
}

#[test]
fn what_is_read_again_shows_until_its_answer_comes() {
    let mut load: Load<u8, &str> = Load::Reading(None);
    load.settle(Ok(1));
    load.settle(Ok(2));
    assert_eq!(load, Load::Ready(1));
    load.again();
    load.again();
    assert_eq!((load.shown(), load.is_reading()), (Some(&1), true));
    load.settle(Err("no"));
    assert_eq!((load.shown(), load.error()), (None, Some(&"no")));
    load.again();
    assert_eq!(load, Load::Reading(None));
    // Kept only where whoever takes the answer says so of why it failed, and through each read that fails so.
    load.settle(Ok(3));
    for _ in 0..2 {
        load.again();
        load.settle_or_keep(Err("away"), |why| *why == "away");
        assert_eq!((load.shown(), load.error()), (Some(&3), Some(&"away")));
    }
    load.again();
    load.settle_or_keep(Err("gone"), |why| *why == "away");
    assert_eq!((load.shown(), load.error()), (None, Some(&"gone")));
}

/// Another try makes nothing new: only a read that comes through does.
#[test]
fn what_couldn_t_be_read_again_is_old_until_a_read_comes_through() {
    let keeps = |why: &&str| *why == "away";
    let mut old: Load<u8, &str> = Load::Ready(1);
    assert_eq!(old.current(), Some(&1));
    old.again();
    assert_eq!(old.current(), Some(&1), "nothing speaks against it");
    old.settle_or_keep(Err("away"), keeps);
    old.again();
    old.again();
    assert_eq!(old, Load::Retrying("away", 1));
    assert!(old.is_reading());
    assert_eq!((old.shown(), old.current()), (Some(&1), None));
    assert_eq!(old.error(), Some(&"away"));

    let mut stopped = old.clone();
    stopped.stop();
    assert_eq!(stopped, Load::Failed("away", Some(1)));
    let mut read = old.clone();
    read.settle_or_keep(Ok(2), keeps);
    assert_eq!(read, Load::Ready(2));
    read.again();
    read.stop();
    assert_eq!(read, Load::Ready(2));
    let mut refused = old.clone();
    refused.settle_or_keep(Err("gone"), keeps);
    assert_eq!(refused, Load::Failed("gone", None));
    // Another asked for in its place has nothing to do with why.
    old.another();
    assert_eq!(old, Load::Reading(Some(1)));
}

#[test]
fn a_notice_is_new_once_and_keeps_its_place() {
    let notice = |text: &str| Notice {
        text: text.to_owned(),
        to: (),
    };
    let mut notices = Notices::default();
    assert!(notices.set('a', notice("1")));
    assert!(notices.set('b', notice("2")));
    assert!(!notices.set('a', notice("3")));
    let texts: Vec<&str> = notices.iter().map(|(_, it)| it.text.as_str()).collect();
    assert_eq!(texts, ["3", "2"]);
    notices.clear(&'a');
    assert_eq!((notices.len(), notices.get(&'a')), (1, None));
    assert!(notices.set('a', notice("4")));
}

/// Sends against `answers`, where `"lost"` is no answer, and says how many sends there were.
fn sent(answers: &[Result<u8, Word>], pauses: usize) -> (Result<u8, Word>, usize) {
    let count = Cell::new(0);
    let pauses = vec![Duration::from_millis(1); pauses];
    let answer = runtime().block_on(resend(
        &pauses,
        |error| *error == "lost",
        pause,
        || {
            let answer = answers[count.get()];
            count.set(count.get() + 1);
            async move { answer }
        },
    ));
    (answer, count.get())
}

#[test]
fn only_what_got_no_answer_is_sent_again() {
    assert_eq!(sent(&[Ok(1)], 2), (Ok(1), 1));
    assert_eq!(sent(&[Err("refused")], 2), (Err("refused"), 1));
    assert_eq!(sent(&[Err("lost"), Ok(1)], 2), (Ok(1), 2));
    assert_eq!(sent(&[Err("lost"), Err("refused")], 2), (Err("refused"), 2));
    assert_eq!(sent(&[Err("lost"); 3], 2), (Err("lost"), 3));
    assert_eq!(sent(&[Err("lost")], 0), (Err("lost"), 1));
}

#[test]
fn work_nobody_waits_for_is_cancelled_and_its_answer_never_comes() {
    let bell = Bell::default();
    let runtime = Arc::new(runtime());
    let rung = bell.clone();
    let mut jobs = Jobs::new(runtime, move || rung.ring());
    let (dropped, is_dropped) = channel();
    let started = RefCell::new(Vec::new());
    let work = |request: &u8| {
        let request = *request;
        started.borrow_mut().push(request);
        let dropped = DropTells(dropped.clone(), request);
        async move {
            if request == 1 {
                pause(SOON * 100).await;
            }
            drop(dropped);
            request * 10
        }
    };
    jobs.keep(vec![1, 2], work);
    let second = ended(&mut jobs, &bell);
    assert_eq!((second.request, second.answer), (2, Some(20)));
    assert_eq!(is_dropped.recv_timeout(SOON), Ok(2));
    jobs.keep(vec![1, 3], work);
    jobs.keep(vec![3], work);
    let mut cancelled = [(); 2].map(|()| is_dropped.recv_timeout(SOON).unwrap());
    cancelled.sort_unstable();
    assert_eq!(cancelled, [1, 3]);
    jobs.keep(vec![], work);
    jobs.keep(vec![3], work);
    let third = ended(&mut jobs, &bell);
    assert_eq!((third.request, third.answer), (3, Some(30)));
    assert_eq!(jobs.ended(), None);
    assert_eq!(*started.borrow(), [1, 2, 3, 3]);
}

struct DropTells(std::sync::mpsc::Sender<u8>, u8);

impl Drop for DropTells {
    fn drop(&mut self) {
        _ = self.0.send(self.1);
    }
}

#[test]
fn work_that_panics_ends_with_no_answer() {
    let runtime = Arc::new(runtime());
    let bell = Bell::default();
    let rung = bell.clone();
    let mut jobs: Jobs<u8, u8> = Jobs::new(runtime, move || rung.ring());
    jobs.keep(vec![1], |_| async { panic!("on purpose") });
    let ended = ended(&mut jobs, &bell);
    assert_eq!((ended.request, ended.answer), (1, None));
}

/// A step taken on one request whose work ends at once, in the test of every order below.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// `keep` with the request wanted.
    Want,
    /// `keep` with nothing wanted.
    Drop,
    /// `ended`, which delivers its answer.
    Take,
    /// `acknowledge`, with the tag last taken.
    Acknowledge,
}

/// Where the request stands, as the rules say.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stands {
    /// Started, with its answer on the way.
    Running,
    /// Its answer was taken, and not yet acknowledged.
    Delivered,
    /// Acknowledged or cancelled: wanted again, it is a new request.
    Done,
}

/// Every order of six steps.
fn orders() -> Vec<Vec<Step>> {
    let steps = [Step::Want, Step::Drop, Step::Take, Step::Acknowledge];
    let mut orders: Vec<Vec<Step>> = vec![Vec::new()];
    for _ in 0..6 {
        let longer = orders.iter().flat_map(|order| {
            steps
                .iter()
                .map(move |step| [order.as_slice(), &[*step]].concat())
        });
        orders = longer.collect();
    }
    orders
}

#[test]
fn an_answer_taken_holds_its_request_until_it_is_acknowledged_in_every_order() {
    // The rules, each seen to fail once:
    // 1. Work is started only for a request that is done: a delivered one is held, wanted or not.
    // 2. An answer is delivered once, and a request that nobody wants before it is taken is cancelled.
    // 3. Once acknowledged, a request wanted again is started again.
    // Its limits: one request; its work always ends before the next step, so no answer is still on the way when it
    // is taken; and no tag is dropped unacknowledged.
    let runtime = Arc::new(runtime());
    for order in orders() {
        let bell = Bell::default();
        let rung = bell.clone();
        let mut jobs: Jobs<u8, u8> = Jobs::new(Arc::clone(&runtime), move || rung.ring());
        let started = Cell::new(0);
        let work = |request: &u8| {
            started.set(started.get() + 1);
            let request = *request;
            async move { request * 10 }
        };
        let mut stands = Stands::Done;
        let mut tag = None;
        for step in &order {
            let before = started.get();
            let should_start = matches!(step, Step::Want) && stands == Stands::Done;
            match step {
                Step::Want => {
                    jobs.keep(vec![1], work);
                    if stands == Stands::Done {
                        stands = Stands::Running;
                    }
                }
                Step::Drop => {
                    jobs.keep(vec![], work);
                    if stands == Stands::Running {
                        stands = Stands::Done;
                    }
                }
                Step::Take => {
                    let taken = jobs.ended();
                    if stands == Stands::Running {
                        let taken = taken.unwrap_or_else(|| panic!("{order:?}: nothing delivered"));
                        assert_eq!((taken.request, taken.answer), (1, Some(10)), "{order:?}");
                        tag = Some(taken.tag);
                        stands = Stands::Delivered;
                    } else {
                        assert_eq!(taken, None, "{order:?}: delivered twice");
                    }
                }
                Step::Acknowledge => {
                    if let Some(tag) = tag.take() {
                        jobs.acknowledge(tag);
                        stands = Stands::Done;
                    }
                }
            }
            let is_started = started.get() > before;
            assert_eq!(is_started, should_start, "{order:?}: at {step:?}");
            assert!(
                started.get() <= before + 1,
                "{order:?}: started twice at once"
            );
            if is_started {
                // The work ends at once; its answer is on the way before the next step.
                assert!(bell.wait(Instant::now() + SOON), "{order:?}: nothing ends");
            }
        }
    }
}

#[test]
fn an_end_taken_holds_its_stream_until_it_is_acknowledged_in_every_order() {
    // The rules, each seen to fail once, as for jobs, with a stream's end in the place of an answer:
    // 1. A stream is started only for a request that is done: one whose end was delivered is held, wanted or not.
    // 2. An end is delivered once, and a stream that nobody wants before it is taken is cancelled.
    // 3. Once acknowledged, a request wanted again is started again.
    // Its limits: one request; its work gives no piece and ends before the next step; no tag is dropped
    // unacknowledged.
    let runtime = Arc::new(runtime());
    for order in orders() {
        let (mut streams, bell) = streams(&runtime);
        let started = Cell::new(0);
        let work = |_: &u8, sink: Sink<u32>| {
            started.set(started.get() + 1);
            async move { sink }
        };
        let mut stands = Stands::Done;
        let mut tag = None;
        for step in &order {
            let before = started.get();
            let should_start = matches!(step, Step::Want) && stands == Stands::Done;
            match step {
                Step::Want => {
                    streams.keep(vec![1], work);
                    if stands == Stands::Done {
                        stands = Stands::Running;
                    }
                }
                Step::Drop => {
                    streams.keep(vec![], work);
                    if stands == Stands::Running {
                        stands = Stands::Done;
                    }
                }
                Step::Take => {
                    let taken = streams.next(|_, _| true);
                    if stands == Stands::Running {
                        let taken = taken.unwrap_or_else(|| panic!("{order:?}: no end delivered"));
                        let (1, Taken::End(End::Finished, taken)) = taken else {
                            panic!("{order:?}: {taken:?}");
                        };
                        tag = Some(taken);
                        stands = Stands::Delivered;
                    } else {
                        assert_eq!(taken, None, "{order:?}: delivered twice");
                    }
                }
                Step::Acknowledge => {
                    if let Some(tag) = tag.take() {
                        streams.acknowledge(tag);
                        stands = Stands::Done;
                    }
                }
            }
            let is_started = started.get() > before;
            assert_eq!(is_started, should_start, "{order:?}: at {step:?}");
            assert!(
                started.get() <= before + 1,
                "{order:?}: started twice at once"
            );
            if is_started {
                // The work ends at once; its end is there before the next step.
                assert!(bell.wait(Instant::now() + SOON), "{order:?}: nothing ends");
            }
        }
    }
}

const FEW: NonZeroUsize = NonZeroUsize::new(3).unwrap();

fn streams(runtime: &Arc<Runtime>) -> (Streams<u8, u32>, Bell) {
    let bell = Bell::default();
    let rung = bell.clone();
    (
        Streams::new(Arc::clone(runtime), FEW, move || rung.ring()),
        bell,
    )
}

async fn count(to: u32, mut sink: Sink<u32>) -> Sink<u32> {
    for number in 0..to {
        sink.send(number).await;
    }
    sink
}

#[test]
fn a_stream_gives_every_piece_in_order_and_then_its_end_once() {
    let runtime = Arc::new(runtime());
    let (mut streams, bell) = streams(&runtime);
    streams.keep(vec![1, 2], |_, sink| count(500, sink));
    let mut given = [0, 0];
    let mut open = 2;
    while open > 0 {
        let (request, piece) = piece(&mut streams, &bell);
        let next = &mut given[usize::from(request) - 1];
        match piece {
            Piece::Item(number) => {
                assert_eq!(number, *next);
                *next += 1;
            }
            Piece::End(end) => {
                assert_eq!((end, *next), (End::Finished, 500));
                open -= 1;
            }
        }
    }
    assert_eq!(streams.next(|_, _| true), None);
}

#[test]
fn a_slow_reader_holds_the_work_back_and_loses_nothing() {
    let runtime = Arc::new(runtime());
    let (mut streams, bell) = streams(&runtime);
    let sent = Arc::new(AtomicU32::new(0));
    let sends = Arc::clone(&sent);
    streams.keep(vec![1], move |_, mut sink| {
        let sends = Arc::clone(&sends);
        async move {
            for number in 0..100 {
                sink.send(number).await;
                sends.fetch_add(1, Ordering::SeqCst);
            }
            sink
        }
    });
    for taken in 0..100 {
        let (_, piece) = piece(&mut streams, &bell);
        assert_eq!(piece, Piece::Item(taken));
        assert!(sent.load(Ordering::SeqCst) <= taken + 1 + 3, "{taken}");
    }
    assert_eq!(piece(&mut streams, &bell), (1, Piece::End(End::Finished)));
}

/// The reader is away for as long as the work goes on, as a hidden window is. Only where the work stands is kept.
#[test]
fn what_is_shown_gives_way_to_the_next_and_holds_nothing_back() {
    let runtime = Arc::new(runtime());
    let (mut streams, bell) = streams(&runtime);
    let (done, is_done) = channel();
    streams.keep(vec![1], move |_, mut sink| {
        let done = done.clone();
        async move {
            let slot = sink.slot();
            (0..1000).for_each(|number| slot.show(number));
            sink.send(5000).await;
            (6000..7000).for_each(|number| slot.show(number));
            _ = done.send(slot);
            sink
        }
    });
    let slot = is_done.recv_timeout(SOON).unwrap();
    for expected in [999, 5000, 6999] {
        assert_eq!(piece(&mut streams, &bell), (1, Piece::Item(expected)));
    }
    let taken = loop {
        if let Some(taken) = streams.next(|_, _| true) {
            break taken;
        }
        assert!(bell.wait(Instant::now() + SOON), "no end");
    };
    let (1, Taken::End(End::Finished, tag)) = taken else {
        panic!("{taken:?}");
    };
    slot.show(1);
    assert_eq!(
        streams.next(|_, _| true),
        None,
        "nothing comes after the end, while it is held"
    );
    streams.acknowledge(tag);
    slot.show(2);
    assert_eq!(
        streams.next(|_, _| true),
        None,
        "nor once it is acknowledged"
    );
}

#[test]
fn a_fast_stream_leaves_the_others_their_turn() {
    let runtime = Arc::new(runtime());
    let (mut streams, bell) = streams(&runtime);
    let (filled, is_filled) = channel();
    let work = |request: &u8, mut sink: Sink<u32>| {
        let (request, filled) = (*request, filled.clone());
        async move {
            for number in 0..3 {
                sink.send(number).await;
            }
            _ = filled.send(request);
            count(3, sink).await
        }
    };
    streams.keep(vec![1, 2], work);
    for _ in 0..2 {
        is_filled.recv_timeout(SOON).unwrap();
    }
    let requests = [(); 6].map(|()| piece(&mut streams, &bell).0);
    assert_eq!(requests, [1, 2, 1, 2, 1, 2]);
}

#[test]
fn a_piece_that_is_not_let_through_waits_and_so_do_those_after_it() {
    let runtime = Arc::new(runtime());
    let (mut streams, bell) = streams(&runtime);
    streams.keep(vec![1], |_, sink| count(2, sink));
    assert!(bell.wait(Instant::now() + SOON));
    let not_yet = |_: &u8, piece: &Piece<u32>| *piece != Piece::Item(0);
    assert_eq!(streams.next(not_yet), None);
    let pieces = [(); 3].map(|()| piece(&mut streams, &bell).1);
    let expected = [Piece::Item(0), Piece::Item(1), Piece::End(End::Finished)];
    assert_eq!(pieces, expected);
}

#[test]
fn a_stream_nobody_listens_to_is_cancelled_and_its_pieces_never_come() {
    let runtime = Arc::new(runtime());
    let (mut streams, bell) = streams(&runtime);
    let (dropped, is_dropped) = channel();
    let work = |request: &u8, sink: Sink<u32>| {
        let dropped = DropTells(dropped.clone(), *request);
        async move {
            let sink = count(1000, sink).await;
            drop(dropped);
            sink
        }
    };
    streams.keep(vec![1, 2], work);
    assert!(bell.wait(Instant::now() + SOON));
    streams.keep(vec![2], work);
    assert_eq!(is_dropped.recv_timeout(SOON), Ok(1));
    for number in 0..10 {
        assert_eq!(piece(&mut streams, &bell), (2, Piece::Item(number)));
    }
    streams.keep(vec![], work);
    assert_eq!(is_dropped.recv_timeout(SOON), Ok(2));
    assert_eq!(streams.next(|_, _| true), None);
    streams.keep(vec![1], work);
    assert_eq!(piece(&mut streams, &bell), (1, Piece::Item(0)));
    drop(streams);
    assert_eq!(is_dropped.recv_timeout(SOON), Ok(1));
}

#[test]
fn a_stream_that_panics_gives_what_it_had_and_says_it_is_lost() {
    let runtime = Arc::new(runtime());
    let (mut streams, bell) = streams(&runtime);
    streams.keep(vec![1], |_, sink| async move {
        _ = count(2, sink).await;
        panic!("on purpose")
    });
    for number in 0..2 {
        assert_eq!(piece(&mut streams, &bell), (1, Piece::Item(number)));
    }
    assert_eq!(piece(&mut streams, &bell), (1, Piece::End(End::Lost)));
}

/// A page of the numbers from `from` on.
fn page(from: u32, count: u32, next: Option<&str>) -> Page<u32> {
    Page {
        items: (from..from + count).collect(),
        size: 2,
        more: next.is_some(),
        next: next.map(str::to_owned),
        page: None,
        total: None,
    }
}

#[test]
fn a_list_longer_than_a_page_shows_whole_until_it_is_read_again_as_far() {
    let mut list: Growing<u32, ServiceError> = Growing::reading();
    list.settle(&PageRequest::default(), Ok(page(0, 250, Some("more"))));
    let answer = |list: &mut Growing<_, _>, read| {
        let asked = list.awaited().unwrap().clone();
        list.settle(&asked, read);
        asked.at
    };
    list.restart(again(250, 20, 100));
    answer(&mut list, Ok(page(1, 100, Some("a"))));
    assert_eq!(list.entries()[0], 0, "the old ones show");
    assert_eq!(
        answer(&mut list, Err(ServiceError::Timeout)),
        At::After("a".into())
    );
    assert_eq!(list.entries().len(), 250);
    assert!(matches!(list.rest(), Rest::Failed(..)));
    list.read_on();
    answer(&mut list, Ok(page(101, 100, Some("b"))));
    assert_eq!(list.entries()[0], 0);
    answer(&mut list, Ok(page(201, 100, Some("c"))));
    assert_eq!(list.entries(), Vec::from_iter(1..=300));
    assert!(list.has_more());
    list.read_on();
    assert_eq!(
        answer(&mut list, Ok(page(301, 1, None))),
        At::After("c".into())
    );
    assert_eq!(list.entries().len(), 301);

    list.restart(again(301, 20, 100));
    answer(&mut list, Ok(page(0, 100, Some("a"))));
    answer(&mut list, Ok(page(100, 3, None)));
    assert_eq!(list.entries().len(), 103, "the rest of it is gone");
    list.restart(again(103, 20, 100));
    answer(&mut list, Ok(page(0, 100, Some("a"))));
    list.restart(again(103, 20, 100));
    answer(&mut list, Ok(page(0, 100, Some("a"))));
    answer(&mut list, Ok(page(100, 3, None)));
    assert_eq!(
        list.entries().len(),
        103,
        "nothing is left of one that was begun"
    );
}

/// Else a service whose every page is empty and names a next one is asked without end, with nobody there.
#[test]
fn a_list_that_is_read_again_stops_at_a_page_that_brings_nothing() {
    let mut list: Growing<u32, ServiceError> = Growing::reading();
    list.settle(&PageRequest::default(), Ok(page(0, 250, None)));
    list.restart(again(250, 20, 100));
    for (count, next) in [(100, "a"), (0, "b")] {
        let asked = list.awaited().unwrap().clone();
        list.settle(&asked, Ok(page(1, count, Some(next))));
    }
    assert_eq!(list.awaited(), None);
    assert_eq!(list.entries(), Vec::from_iter(1..=100));
    assert!(list.has_more(), "a person may ask for more");
}

/// As a person looks for something else in it: the first page is enough to show, however long the one before was.
#[test]
fn another_list_takes_the_place_of_one_with_its_first_page_or_as_it_fails() {
    let first = PageRequest::default();
    let mut list: Growing<u32, ServiceError> = Growing::reading();
    list.settle(&first, Ok(page(0, 50, Some("more"))));
    list.replace();
    assert_eq!((list.entries().len(), list.is_replaced()), (50, true));
    list.settle(&first, Ok(page(100, 2, Some("a"))));
    assert_eq!(
        (list.entries(), list.is_replaced()),
        (&[100, 101][..], false)
    );
    assert!(list.has_more());
    list.replace();
    // What happens meanwhile has it read again.
    list.restart(again(2, 1, 100));
    let asked = list.awaited().unwrap().clone();
    list.settle(&asked, Err(ServiceError::Timeout));
    assert_eq!((list.entries(), list.is_replaced()), (&[][..], true));
    list.read_on();
    list.settle(&asked, Ok(page(7, 1, None)));
    assert_eq!((list.entries(), list.rest()), (&[7][..], &Rest::End));
}

#[test]
fn a_list_is_read_again_to_its_last_entry_and_no_further() {
    for (held, pages) in [(99, 1), (100, 1), (101, 2), (200, 2), (201, 3)] {
        let mut list: Growing<u32, ServiceError> = Growing::reading();
        list.settle(&PageRequest::default(), Ok(page(0, held, Some("more"))));
        list.restart(again(held.try_into().unwrap(), 20, 100));
        let mut read = 0;
        while let Some(asked) = list.awaited().cloned() {
            let size = asked.size.map_or(20, |size| size.get().into());
            read += 1;
            let next = read.to_string();
            list.settle(&asked, Ok(page(read * size, size, Some(&next))));
        }
        assert_eq!(read, pages, "{held}");
        assert!(list.entries().len() >= held.try_into().unwrap(), "{held}");
    }
}

#[test]
fn a_list_grows_and_is_read_again_without_shrinking() {
    let mut list: Growing<u32, ServiceError> = Growing::reading();
    let first = PageRequest::default();
    list.settle(&first, Ok(page(0, 2, Some("a"))));
    assert_eq!((list.entries(), list.awaited()), (&[0, 1][..], None));
    list.read_on();
    let second = list.awaited().unwrap().clone();
    assert_eq!(second.at, At::After("a".into()));
    list.settle(&first, Ok(page(7, 1, None)));
    assert_eq!(list.entries(), [0, 1], "an answer to another page");
    list.settle(&second, Err(ServiceError::Timeout));
    assert!(matches!(list.rest(), Rest::Failed(page, _) if *page == second));
    list.read_on();
    list.settle(&second, Ok(page(2, 2, None)));
    assert_eq!(
        (list.entries(), list.rest()),
        (&[0, 1, 2, 3][..], &Rest::End)
    );
    let whole = again(list.entries().len(), 2, 100);
    assert_eq!(whole.size.map(|it| it.get()), Some(4));
    list.restart(whole.clone());
    assert_eq!(list.entries().len(), 4);
    list.settle(&whole, Ok(page(1, 3, None)));
    assert_eq!(list.entries(), [1, 2, 3]);
    assert_eq!(again(500, 20, 100).size.map(|it| it.get()), Some(100));
    assert_eq!(again(20, 20, 100), PageRequest::default());
}

#[test]
fn what_waits_goes_on_once_it_is_told_enough() {
    let known: Known<u8, u32> = Known::default();
    known.tell(1, Some(5));
    let (sender, ended) = channel();
    let (waits, runtime) = (known.clone(), runtime());
    let _task = runtime.spawn(async move {
        waits.until(&1, |told| *told == 7).await;
        _ = sender.send(());
    });
    for (key, value) in [(2, Some(7)), (1, Some(6)), (1, None)] {
        known.tell(key, value);
        assert!(ended.recv_timeout(Duration::from_millis(20)).is_err());
    }
    known.tell(1, Some(7));
    assert_eq!(ended.recv_timeout(SOON), Ok(()));
    runtime.block_on(known.until(&1, |told| *told == 7));
}

#[test]
fn the_kit_names_nothing_of_mikoshis() {
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/kit");
    let mut read = 0;
    for file in std::fs::read_dir(kit).unwrap() {
        let path = file.unwrap().path();
        let source = std::fs::read_to_string(&path).unwrap();
        for line in source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
        {
            let names =
                line.contains("mikoshi") || line.contains("crate::") || line.contains("super::");
            assert!(!names, "{}: {line}", path.display());
        }
        read += 1;
    }
    assert_eq!(read, 11);
}
