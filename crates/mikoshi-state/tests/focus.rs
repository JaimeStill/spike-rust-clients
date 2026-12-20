//! Every key and click on every control, in every kind of state there is.

#[cfg(test)]
mod support;

use mikoshi_state::command::{Change, Command, Field, FilterEdit, Kind, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog, InFilter, InHeader, InPane, InView};
use mikoshi_state::kit::router::{Key, Modifiers, Press, Role, route};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::tree::{RowKey, TreeId};
use support::states::{Dice, at, run, states};
use support::{PSYOPS, ROOT, SHARE, TOUR, World, context, gone, item, silence};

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
    Key::Char('n'),
    Key::Char('f'),
    Key::Char('/'),
    Key::Char('?'),
    Key::Char('u'),
    Key::Char('s'),
    Key::Char('x'),
];

fn presses() -> impl Iterator<Item = Press> {
    let modifiers = (0..16).map(|bits| Modifiers {
        shift: bits & 1 != 0,
        control: bits & 2 != 0,
        alt: bits & 4 != 0,
        meta: bits & 8 != 0,
    });
    let held = [(false, false), (true, false), (false, true), (true, true)];
    modifiers.flat_map(move |modifiers| {
        held.into_iter().flat_map(move |(repeated, composed)| {
            KEYS.into_iter().map(move |key| Press {
                key,
                modifiers,
                repeated,
                composed,
            })
        })
    })
}

fn press(state: &State, focus: &Focus, press: &Press) -> Option<Result<Command, Refusal>> {
    route(press, &state.place(focus), &state.shortcuts())
}

fn enter(state: &State, focus: &Focus) -> Option<Result<Command, Refusal>> {
    press(state, focus, &Press::from(Key::Enter))
}

/// Every command a control offers, however it is used.
fn offered(role: Role<Result<Command, Refusal>>) -> Vec<Result<Command, Refusal>> {
    match role {
        Role::Choice { options, .. } => options.into_iter().map(|(_, offer)| offer).collect(),
        Role::Row {
            activate,
            moves,
            acts,
        } => {
            let keyed = moves.into_iter().chain(acts).map(|(_, offer)| offer);
            keyed.chain(activate).collect()
        }
        Role::Field { submit } => vec![submit],
        role => role.click().cloned().into_iter().collect(),
    }
}

/// Whether what is open on top covers a control, as a person sees it.
fn is_covered(state: &State, focus: &Focus) -> bool {
    if state.dialog().is_some() {
        return !matches!(focus, Focus::Dialog(_));
    }
    let has_open_drawer = state.has_drawer() && state.shows_contexts();
    has_open_drawer && !matches!(focus, Focus::Pane(_))
}

/// The controls that may send a change, which is every one a person means to.
fn may_change(focus: &Focus) -> bool {
    use InDialog::{Confirm, Filter, Name};
    matches!(
        focus,
        Focus::Dialog(Confirm | Name | Filter(InFilter::Value(_))) | Focus::View(InView::Retry)
    )
}

#[test]
fn every_key_on_every_control_in_every_state_does_at_most_what_the_control_is_for() {
    let mut tried = 0;
    for (kind, state) in states() {
        let controls = state.controls();
        assert!(!controls.is_empty(), "{kind}");
        for focus in controls.iter().chain([&Focus::Elsewhere]) {
            let role = state.place(focus).role;
            let is_covered = is_covered(&state, focus);
            for pressed in presses() {
                let told = || format!("{kind}: {focus:?} {pressed:?}");
                tried += 1;
                let Some(offer) = press(&state, focus, &pressed) else {
                    continue;
                };
                assert!(!pressed.composed, "{}", told());
                let Ok(command) = offer else { continue };
                assert_eq!(state.check(&command), Ok(()), "{}", told());
                assert_eq!(state.clone().run(command.clone()), Ok(()), "{}", told());
                if pressed.repeated {
                    let goes_on = matches!(command, Command::GoToRow(..))
                        || matches!(role, Role::Choice { .. });
                    assert!(goes_on, "{}", told());
                }
                if matches!(command, Command::Change(_)) {
                    assert!(may_change(focus), "{}", told());
                }
                if is_covered {
                    assert_eq!(
                        (pressed.key, &command),
                        (Key::Escape, &Command::Close),
                        "{}",
                        told()
                    );
                }
                if let Key::Char(_) = pressed.key {
                    let takes = matches!(role, Role::Field { .. } | Role::Choice { .. });
                    assert!(!takes, "{}", told());
                    let Modifiers {
                        control, alt, meta, ..
                    } = pressed.modifiers;
                    assert!(!control && !alt && !meta, "{}", told());
                }
            }
        }
    }
    println!("{tried} presses");
    assert!(tried > 500_000, "{tried}");
}

#[test]
fn what_is_covered_offers_nothing_and_never_keeps_the_focus() {
    let mut covered = 0;
    for (kind, state) in states() {
        for focus in state.controls() {
            let role = state.control(&focus).unwrap().role;
            assert_eq!(state.place(&focus).role, role, "{kind}: {focus:?}");
            let is_covered = is_covered(&state, &focus);
            for offer in offered(role.clone()) {
                let is_refused = offer == Err(Refusal::Covered);
                assert_eq!(is_refused, is_covered, "{kind}: {focus:?} {offer:?}");
            }
            if let Role::Choice { options, .. } = &role {
                for (index, (_, offer)) in options.iter().enumerate() {
                    assert_eq!(role.pick(index), Some(offer));
                }
            }
            let mut state = state.clone();
            state.take_focus();
            state.focus_is(focus.clone());
            assert_eq!(state.focus() == &focus, !is_covered, "{kind}: {focus:?}");
            assert!(
                !self::is_covered(&state, state.focus()),
                "{kind}: {focus:?}"
            );
            covered += usize::from(is_covered);
        }
    }
    assert!(covered > 100, "{covered}");
}

#[test]
fn a_click_is_what_enter_or_space_does_on_every_control_in_every_state() {
    let mut clicked = 0;
    for (kind, state) in states() {
        for focus in state.controls() {
            let control = state.control(&focus).unwrap();
            assert!(!control.label.trim().is_empty(), "{kind}: {focus:?}");
            let place = state.place(&focus);
            let Some(click) = place.role.click() else {
                continue;
            };
            let key = match place.role {
                Role::Check { .. } => Key::Space,
                _ => Key::Enter,
            };
            let pressed = press(&state, &focus, &Press::from(key));
            assert_eq!(pressed.as_ref(), Some(click), "{kind}: {focus:?}");
            clicked += 1;
        }
    }
    assert!(clicked > 200, "{clicked}");
}

#[test]
fn every_control_is_told_from_every_other() {
    for (kind, state) in states() {
        let controls = state.controls();
        for (index, control) in controls.iter().enumerate() {
            assert!(!controls[..index].contains(control), "{kind}: {control:?}");
        }
        assert!(
            state.focus() == &Focus::Elsewhere || controls.contains(state.focus()),
            "{kind}: {:?}",
            state.focus()
        );
    }
}

#[test]
fn tab_stops_at_every_control_and_once_in_each_tree() {
    for (kind, state) in states() {
        let is_row = |focus: &Focus| {
            matches!(
                focus,
                Focus::Pane(InPane::Row(_)) | Focus::Dialog(InDialog::Row(_))
            )
        };
        let current = [TreeId::Side, TreeId::Target].into_iter();
        let current = current.filter_map(|id| Some(Focus::row(id, state.tree(id)?.current())));
        let current: Vec<Focus> = current.collect();
        let mut controls = state.controls();
        controls.retain(|focus| !is_row(focus) || current.contains(focus));
        assert_eq!(state.stops(), controls, "{kind}");
    }
}

#[test]
fn enter_on_cancel_never_creates_and_enter_on_a_row_never_sends_the_dialog() {
    let states = states();
    let find = |kind| &states.iter().find(|(known, _)| *known == kind).unwrap().1;
    let filled = find("create, filled in");
    let close = Focus::Dialog(InDialog::Close);
    assert_eq!(enter(filled, &close), Some(Ok(Command::Close)));
    let name = Focus::Dialog(InDialog::Name);
    let confirm = Focus::Dialog(InDialog::Confirm);
    let create = enter(filled, &name);
    assert!(matches!(
        &create,
        Some(Ok(Command::Change(Change::CreateContext(_))))
    ));
    assert_eq!(enter(filled, &confirm), create);
    assert_eq!(
        enter(find("create, sending"), &confirm),
        Some(Err(Refusal::Busy))
    );

    let chosen = find("move, chosen");
    let row = Focus::row(TreeId::Target, RowKey::Context(context(SHARE)));
    let pick = Some(Ok(Command::ChooseParent(context(SHARE))));
    assert_eq!(enter(chosen, &row), pick);
    let folder = Focus::row(TreeId::Side, RowKey::Context(context(SHARE)));
    let open = Command::Open(Location::Context(context(SHARE)));
    assert_eq!(enter(find("root"), &folder), Some(Ok(open)));
}

#[test]
fn an_input_methods_enter_and_escape_do_nothing_more() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    run(&mut state, [Command::Write(Field::Search, "幽霊".into())]);
    let search = Focus::Header(InHeader::Search);
    for key in [Key::Enter, Key::Escape] {
        let composed = Press {
            composed: true,
            ..Press::from(key)
        };
        assert_eq!(press(&state, &search, &composed), None);
    }
    assert!(matches!(enter(&state, &search), Some(Ok(Command::Open(_)))));
    let escape = press(&state, &search, &Press::from(Key::Escape));
    assert_eq!(escape, Some(Ok(Command::LeaveSearch)));
}

#[test]
fn escape_closes_what_is_on_top_first() {
    let world = World::new();
    let mut state = world.open_as(Start {
        is_wide: false,
        ..Start::default()
    });
    let escape = |state: &State| press(state, state.focus(), &Press::from(Key::Escape));
    assert_eq!(escape(&state), None);
    run(
        &mut state,
        [Command::ToggleContexts, Command::Begin(Task::CreateContext)],
    );
    assert_eq!(escape(&state), Some(Ok(Command::Close)));
    run(&mut state, [Command::Close]);
    assert!(state.dialog().is_none() && state.shows_contexts());
    let opener = Focus::Pane(InPane::Begin(Task::CreateContext));
    assert_eq!(state.focus(), &opener);
    run(&mut state, [Command::Close]);
    assert!(!state.shows_contexts());
    assert_eq!(state.focus(), &Focus::Header(InHeader::Contexts));
    assert_eq!(escape(&state), None);
}

#[test]
fn the_arrows_go_through_a_tree_as_a_tree_view_does() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let key = |number| RowKey::Context(context(number));
    let row = |key| Focus::row(TreeId::Side, key);
    let root = RowKey::Context(ROOT);
    let to = |key| Some(Ok(Command::GoToRow(TreeId::Side, key)));
    for (from, pressed, expected) in [
        (root, Key::Up, None),
        (root, Key::Down, to(key(SHARE))),
        (root, Key::Right, to(key(SHARE))),
        (root, Key::End, to(RowKey::More(ROOT))),
        (key(SHARE), Key::Right, to(key(PSYOPS))),
        (
            key(SHARE),
            Key::Left,
            Some(Ok(Command::Collapse(TreeId::Side, context(SHARE)))),
        ),
        (
            key(PSYOPS),
            Key::Right,
            Some(Ok(Command::Expand(TreeId::Side, context(PSYOPS)))),
        ),
        (key(PSYOPS), Key::Left, to(key(SHARE))),
        (key(TOUR), Key::Up, to(key(PSYOPS))),
        (key(TOUR), Key::Left, to(root)),
        (key(TOUR), Key::Home, to(root)),
        (RowKey::More(ROOT), Key::Down, None),
        (
            RowKey::More(ROOT),
            Key::Enter,
            Some(Ok(Command::ReadMore(TreeId::Side, ROOT))),
        ),
    ] {
        let given = press(&state, &row(from), &Press::from(pressed));
        assert_eq!(given, expected, "{from:?} {pressed:?}");
    }
    run(&mut state, [Command::GoToRow(TreeId::Side, key(TOUR))]);
    assert_eq!(state.take_focus(), Some(row(key(TOUR))));
    assert_eq!(
        state.selected(),
        context(PSYOPS),
        "going to a row opens nothing"
    );
}

#[test]
fn a_control_that_is_gone_does_nothing() {
    let state = World::new().open("/");
    for gone in [
        Focus::View(InView::Delete),
        Focus::View(InView::Item(item(99))),
        Focus::View(InView::Origin(7)),
        Focus::Dialog(InDialog::Confirm),
        Focus::Dialog(InDialog::Filter(InFilter::Remove(3))),
        Focus::row(TreeId::Side, RowKey::Context(context(99))),
        Focus::row(TreeId::Target, RowKey::Context(ROOT)),
        Focus::Pane(InPane::Close),
    ] {
        assert_eq!(state.control(&gone), None, "{gone:?}");
        assert_eq!(state.place(&gone).role, Role::Inert);
        assert_eq!(enter(&state, &gone), None);
    }
}

/// What one of the offers in `state` is, whether it can be taken or not.
fn offers(state: &State) -> Vec<Command> {
    let mut offers = vec![
        Command::Back,
        Command::Forward,
        Command::Reload,
        Command::Undo,
        Command::Close,
        Command::ToggleNotices,
        Command::Begin(Task::MoveContext),
        Command::Write(Field::Name, "walked".into()),
        Command::Write(Field::Search, "walked".into()),
        Command::ChooseKind(Kind::Query),
        Command::EditFilter(FilterEdit::Remove(0)),
    ];
    for focus in state.controls() {
        offers.extend(offered(state.place(&focus).role).into_iter().flatten());
    }
    offers
}

#[test]
fn no_walk_of_commands_and_answers_in_any_order_ends_in_a_contradiction() {
    for seed in 1..=300 {
        let mut dice = Dice(seed * 0x9e37_79b9);
        let world = World::new();
        let mut state = State::default();
        let mut late: Vec<(Wait, Answer)> = Vec::new();
        for step in 0..80 {
            let told = format!("seed {seed}, step {step}");
            match dice.roll(6) {
                0 | 1 => {
                    let offers = offers(&state);
                    let command = offers[dice.roll(offers.len())].clone();
                    let before = state.clone();
                    let allowed = state.check(&command);
                    assert_eq!(state.run(command), allowed, "{told}");
                    if allowed.is_err() {
                        assert_eq!(state, before, "{told}");
                    }
                }
                2 => {
                    let waits = state.waits_for();
                    if !waits.is_empty() {
                        let wait = waits[dice.roll(waits.len())].clone();
                        let answer = match dice.roll(7) {
                            0 => wait.request.failed(gone()),
                            1 => wait.request.failed(silence()),
                            2 => wait.request.died(),
                            _ => world.answer(&wait.request).unwrap(),
                        };
                        late.push((wait.clone(), answer.clone()));
                        state.answer(&wait, answer);
                    }
                }
                3 => state.set_wide(dice.roll(2) == 0),
                4 => {
                    state.take_focus();
                    let controls = state.controls();
                    state.focus_is(controls[dice.roll(controls.len())].clone());
                }
                _ if late.is_empty() => {}
                _ => {
                    let (wait, answer) = late[dice.roll(late.len())].clone();
                    let before = state.clone();
                    let is_awaited = state.waits_for().contains(&wait);
                    state.answer(&wait, answer);
                    assert!(is_awaited || state == before, "{told}: {wait:?} was late");
                }
            }
            let waits = state.waits_for();
            for (index, request) in waits.iter().enumerate() {
                assert!(
                    !waits[..index].contains(request),
                    "{told}: {request:?} twice"
                );
            }
            let tree = state.tree(TreeId::Side).unwrap();
            let rows = tree.rows().map(|row| tree.index(row.key));
            assert!(
                rows.eq((0..tree.count()).map(Some)),
                "{told}: the layout is old"
            );
            let location = state.location();
            assert_eq!(Location::read(&location.to_string()), location, "{told}");
            if let Some(context) = location.context() {
                assert_eq!(state.selected(), context, "{told}");
            }
            let control = state.control(state.focus());
            assert!(control.is_some(), "{told}: {:?}", state.focus());
            let focus = state.focus();
            assert!(!is_covered(&state, focus), "{told}: {focus:?} is covered");
            let has_drawer = state.has_drawer() && state.shows_contexts();
            assert!(
                !(has_drawer && state.shows_notices()),
                "{told}: two are open"
            );
            let place = state.place(state.focus());
            assert!(
                place.hears_shortcuts || place.leave.is_some(),
                "{told}: nothing leaves {:?}",
                state.focus()
            );
        }
        world.settle(&mut state);
        assert_eq!(state.sending(), None);
    }
}
