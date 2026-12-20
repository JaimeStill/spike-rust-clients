//! What a key means in a place, and the small parts of a view's state, with commands that are only words.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use mikoshi_fixture::server::{SOON, runtime};
use mikoshi_state::kit::history::History;
use mikoshi_state::kit::jobs::{Ended, Jobs};
use mikoshi_state::kit::load::Load;
use mikoshi_state::kit::notices::{Notice, Notices};
use mikoshi_state::kit::resend::resend;
use mikoshi_state::kit::router::{Key, Modifiers, Place, Press, Role, Shortcut, route};
use native_sdk::runtime::pause;

const KEYS: [Key; 15] = [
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
];

type Word = &'static str;

/// What each key means on a control.
type Means = Vec<(Key, Word)>;

fn roles() -> Vec<(Role<Word>, Means)> {
    let options = ["one", "two", "three"]
        .map(|it| (it.to_owned(), it))
        .to_vec();
    let choice = |chosen| Role::Choice {
        chosen,
        options: options.clone(),
    };
    vec![
        (Role::Inert, vec![]),
        (
            Role::Button("press"),
            vec![(Key::Enter, "press"), (Key::Space, "press")],
        ),
        (Role::Link("follow"), vec![(Key::Enter, "follow")]),
        (
            Role::Check {
                checked: true,
                toggle: "toggle",
            },
            vec![(Key::Space, "toggle")],
        ),
        (
            Role::Field { submit: "submit" },
            vec![(Key::Enter, "submit")],
        ),
        (
            Role::Area {
                submit: "submit",
                urgent: "urgent",
            },
            vec![(Key::Enter, "submit")],
        ),
        (choice(None), vec![(Key::Down, "one"), (Key::Right, "one")]),
        (
            choice(Some(1)),
            vec![
                (Key::Up, "one"),
                (Key::Left, "one"),
                (Key::Down, "three"),
                (Key::Right, "three"),
            ],
        ),
        (choice(Some(2)), vec![(Key::Up, "two"), (Key::Left, "two")]),
        (
            Role::Row {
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
                role: role.clone(),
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
                        let is_area = matches!(role, Role::Area { .. });
                        let is_urgent = is_area && is_command && key == Key::Enter;
                        let own = if is_urgent { Some("urgent") } else { own };
                        let goes_on = ["one", "two", "three", "above", "last"];
                        let shift_at_most = Modifiers {
                            shift: false,
                            ..modifiers
                        } == Modifiers::NONE;
                        let takes_letters =
                            is_area || matches!(role, Role::Field { .. } | Role::Choice { .. });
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
                            Some(command) if repeated && !goes_on.contains(&command) => None,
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
    assert_eq!(tried, 10 * 4 * 15 * 16 * 4);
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
        let key = if matches!(role, Role::Check { .. }) {
            Key::Space
        } else {
            Key::Enter
        };
        let place = Place {
            role,
            leave: None,
            hears_shortcuts: true,
        };
        assert_eq!(route(&Press::from(key), &place, &[]), Some(clicked));
    }
}

#[test]
fn a_choice_is_made_by_picking_one_of_its_options() {
    for (role, _) in roles() {
        let is_choice = matches!(role, Role::Choice { .. });
        assert_eq!(role.pick(1).copied(), is_choice.then_some("two"));
        assert_eq!(role.pick(3), None);
    }
}

#[test]
fn a_changed_role_keeps_every_way_of_using_it() {
    for (role, means) in roles() {
        let place = Place {
            role: role.map(str::len),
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
    assert_eq!(history.back('a'), None);
    assert_eq!(history.forward('a'), None);
    history.leave('a');
    history.leave('b');
    assert_eq!(history.back('c'), Some('b'));
    assert_eq!(history.back('b'), Some('a'));
    assert!(!history.has_back() && history.has_forward());
    assert_eq!(history.forward('a'), Some('b'));
    history.leave('b');
    assert!(history.has_back() && !history.has_forward());
    assert_eq!(history.back('d'), Some('b'));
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
        |error| (*error == "gone").then_some(0),
        |is_again| {
            assert_eq!(is_again, count.get() > 0);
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
fn whether_it_was_done_is_asked_only_after_a_send_that_got_no_answer() {
    assert_eq!(sent(&[Err("gone")], 2), (Err("gone"), 1));
    assert_eq!(sent(&[Err("lost"), Err("gone")], 2), (Ok(0), 2));
    assert_eq!(
        sent(&[Err("lost"), Err("lost"), Err("gone")], 2),
        (Ok(0), 3)
    );
}

#[test]
fn work_nobody_waits_for_is_cancelled_and_its_answer_never_comes() {
    let (woken, wakes) = channel();
    let runtime = Arc::new(runtime());
    let mut jobs = Jobs::new(runtime, move || _ = woken.send(()));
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
    assert_eq!(
        jobs.wait(Instant::now() + SOON),
        Some(Ended {
            request: 2,
            answer: Some(20)
        })
    );
    assert_eq!(is_dropped.recv_timeout(SOON), Ok(2));
    assert_eq!(wakes.recv_timeout(SOON), Ok(()));
    jobs.keep(vec![1, 3], work);
    jobs.keep(vec![3], work);
    let mut ended = [(); 2].map(|()| is_dropped.recv_timeout(SOON).unwrap());
    ended.sort_unstable();
    assert_eq!(ended, [1, 3]);
    jobs.keep(vec![], work);
    jobs.keep(vec![3], work);
    let third = jobs.wait(Instant::now() + SOON).unwrap();
    assert_eq!((third.request, third.answer), (3, Some(30)));
    assert_eq!(jobs.ended(), None);
    assert_eq!(jobs.wait(Instant::now() + SOON), None);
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
    let mut jobs: Jobs<u8, u8> = Jobs::new(runtime, || {});
    jobs.keep(vec![1], |_| async { panic!("on purpose") });
    let ended = jobs.wait(Instant::now() + SOON).unwrap();
    assert_eq!((ended.request, ended.answer), (1, None));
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
    assert_eq!(read, 6);
}
