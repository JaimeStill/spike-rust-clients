//! Every key and click on every control, in every kind of state there is.

use crate::support;

use crate::support::Frame;
use crate::support::chat::{
    chat_path, committed, damaged, ended, happened, here, quiet, text, took, waiting, waits,
};
use crate::support::files::{placed, sending, step as stage};
use crate::support::states::{Dice, at, of_item, run, states};
use crate::support::{
    PAGE, PLAIN, PSYOPS, ROOT, SHARE, TOUR, World, context, detail, gone, item, silence,
};
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::copy;
use mikoshi_domain::content::pdf::PageError;
use mikoshi_domain::content::recording::Event;
use mikoshi_domain::events::{Happening, Heard as Told, Put};
use mikoshi_domain::id::SessionId;
use mikoshi_domain::signals::Signal;
use mikoshi_domain::stages::Step;
use mikoshi_domain::time::Timestamp;
use mikoshi_domain::time::Zone;
use mikoshi_domain::uploads::{Cancelled, Reached};
use mikoshi_fixture::relay::{Passed, Run};
use mikoshi_fixture::speaker::Fault;
use mikoshi_state::adding::Adding;
use mikoshi_state::area::{Area, Areas};
use mikoshi_state::command::{
    Address, Change, Command, Field, FilterEdit, Kind, Pick, Refusal, Task,
};
use mikoshi_state::details::Fit;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::disk::Noted;
use mikoshi_state::focus::{Focus, InDialog, InFilter, InHeader, InPane, InView};
use mikoshi_state::handed::{Handed, NotTaken};
use mikoshi_state::kit::controls::{Key, Kind as Does, Modifiers, Press, route};
use mikoshi_state::kit::load::Load;
use mikoshi_state::location::Location;
use mikoshi_state::picker::Picker;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Trouble, Wait};
use mikoshi_state::rules::RuleDraft;
use mikoshi_state::settings::{self, SetName, Setting, Settings};
use mikoshi_state::signals::SignalsView;
use mikoshi_state::state::{Live, Start, State};
use mikoshi_state::tree::{RowKey, TreeId};
use mikoshi_state::uploads::{Stage, UploadId};
use mikoshi_state::view::Lead;
use native_open::opener::Answer as Handover;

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
fn offered(kind: Does<Result<Command, Refusal>>) -> Vec<Result<Command, Refusal>> {
    match kind {
        Does::Choice { options, .. } => options.into_iter().map(|(_, offer)| offer).collect(),
        Does::Select { options, .. } => options.into_iter().map(|it| it.sends).collect(),
        Does::Row {
            activate,
            moves,
            acts,
        } => {
            let keyed = moves.into_iter().chain(acts).map(|(_, offer)| offer);
            keyed.chain(activate).collect()
        }
        Does::Field { submit } => vec![submit],
        Does::Area { submit, urgent } => vec![submit, urgent],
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

/// The key that opens the contexts, the notices or an item's details closes them too, where they lie over the page as well as beside
/// it. Under what lies over the page no other key of it does anything, nor says that it can't.
#[test]
fn a_key_that_opens_something_closes_it_wherever_that_stands() {
    let world = World::new();
    let shows = |state: &State| {
        [
            state.shows_contexts(),
            state.shows_notices(),
            state.shows_details(),
        ]
    };
    for is_wide in [true, false] {
        for (at, key) in ['c', 'n', 'i'].into_iter().enumerate() {
            let mut state = world.open(&of_item(PLAIN));
            let fit = if is_wide { Fit::Beside } else { Fit::Drawer };
            run(
                &mut state,
                [Command::SetWide(is_wide), Command::FitDetails(fit)],
            );
            let before = shows(&state);
            for turned in [true, false] {
                let case = format!("{key:?}, wide: {is_wide}, {turned}");
                let of = |state: &State, key| {
                    press(state, &Focus::Elsewhere, &Press::from(Key::Char(key)))
                };
                let command = of(&state, key).unwrap().unwrap();
                world.run(&mut state, command);
                let mut expected = before;
                expected[at] ^= turned;
                assert_eq!(shows(&state), expected, "{case}");
                if state.has_modal() {
                    let others = ['c', 'n', 'i', 'u', 's', '?', '/', 'f'].into_iter();
                    let heard = others.filter(|it| of(&state, *it).is_some());
                    assert_eq!(heard.collect::<Vec<_>>(), [key], "{case}");
                }
            }
        }
    }
}

/// The controls that may send a change, which is every one a person means to.
fn may_change(focus: &Focus) -> bool {
    use InDialog::{Answer, AnswerName, Confirm, Filter, Name, RemoveRule};
    matches!(
        focus,
        Focus::Dialog(
            Confirm | Name | Answer(_) | AnswerName(_) | Filter(InFilter::Value(_)) | RemoveRule(_)
        ) | Focus::View(InView::Retry)
    )
}

/// The controls that may send what a person wrote or chose, reach for the disk, or change how the client is.
fn may_send(command: &Command, focus: &Focus) -> bool {
    use InView::{Approve, Deny, Message, Send};
    match command {
        Command::Say(..) => matches!(focus, Focus::View(Message | Send)),
        Command::Decide(..) => matches!(focus, Focus::View(Approve(_) | Deny(_))),
        Command::Pick(Pick::Files(_)) => *focus == Focus::Dialog(InDialog::Choose),
        Command::Pick(Pick::Place(_)) | Command::StopSaving(_) => {
            *focus == Focus::View(InView::Save)
        }
        // Only the system can name a file: what it hands over is listed, and goes by this alone.
        Command::Upload(..) => *focus == Focus::Dialog(InDialog::Confirm),
        Command::Take(_) | Command::Save(..) => false,
        // No control has them yet.
        Command::OpenCopy(_) | Command::StopOpening(_) => false,
        Command::Pause(id) | Command::GoOn(id) => *focus == Focus::Dialog(InDialog::Pause(*id)),
        Command::Cancel(id) | Command::Clear(id) => *focus == Focus::Dialog(InDialog::Cancel(*id)),
        Command::Settings(settings::Command::Set(_)) => {
            use InDialog::{
                CodeLines, Layout, Letters, Palette, Scheme, Shortcuts, Space, TextSize,
            };
            let mut controls = [
                Palette, Scheme, Space, Letters, TextSize, CodeLines, Layout, Shortcuts,
            ]
            .into_iter();
            controls.any(|control| *focus == Focus::Dialog(control))
        }
        _ => true,
    }
}

#[test]
fn every_key_on_every_control_in_every_state_does_at_most_what_the_control_is_for() {
    let mut tried = 0;
    for (kind, state) in states() {
        let controls = state.controls();
        assert!(!controls.is_empty(), "{kind}");
        for focus in controls.iter().chain([&Focus::Elsewhere]) {
            let role = state.place(focus).kind;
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
                    let goes_on = matches!(command, Command::GoToRow(..) | Command::GoToSetting(_))
                        || matches!(role, Does::Choice { .. });
                    assert!(goes_on, "{}", told());
                }
                if matches!(command, Command::Change(_)) {
                    assert!(may_change(focus), "{}", told());
                }
                assert!(may_send(&command, focus), "{}", told());
                if let Command::Stop(_) = command {
                    let is_free = !state.has_modal() && !state.shows_notices();
                    let is_meant = *focus == Focus::View(InView::Stop)
                        || (is_free && pressed.key == Key::Escape);
                    assert!(is_meant, "{}", told());
                }
                if matches!(role, Does::Area { .. }) && pressed.modifiers.shift {
                    assert_ne!(pressed.key, Key::Enter, "{}", told());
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
                    assert!(state.settings().has_shortcuts, "{}", told());
                    let takes = role.takes_text() || matches!(role, Does::Select { .. });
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

/// A palette and a script go through the same check as a control does.
#[test]
fn what_a_dialog_is_not_for_is_out_of_reach_under_it() {
    let states = states();
    let find = |kind| &states.iter().find(|(known, _)| *known == kind).unwrap().1;
    let dark = Command::Settings(settings::Command::Set(Setting::Palette(SetName::new(
        "github",
    ))));
    assert_eq!(find("help").check(&dark), Err(Refusal::Covered));
    assert_eq!(find("settings").check(&dark), Ok(()));
    let id = find("uploads").uploads()[2].id();
    let id = [Command::GoOn(id), Command::Cancel(id)];
    for command in id {
        assert_eq!(find("uploads").check(&command), Ok(()));
        let mut under = find("uploads, closed").clone();
        run(&mut under, [Command::ShowSettings]);
        assert_eq!(under.check(&command), Err(Refusal::Covered));
    }
}

#[test]
fn what_is_covered_offers_nothing() {
    let mut covered = 0;
    for (kind, state) in states() {
        for focus in state.controls() {
            let own = state.control(&focus).unwrap().kind;
            let role = state.place(&focus).kind;
            let is_covered = is_covered(&state, &focus);
            assert_eq!(state.covers(&focus), is_covered, "{kind}: {focus:?}");
            if !is_covered {
                assert_eq!(role, own, "{kind}: {focus:?}");
            }
            for offer in offered(own) {
                let is_hidden = offer == Err(Refusal::Covered);
                assert!(!is_hidden, "{kind}: {focus:?} hides why, or that it can");
            }
            for offer in offered(role.clone()) {
                let is_refused = offer == Err(Refusal::Covered);
                assert_eq!(is_refused, is_covered, "{kind}: {focus:?} {offer:?}");
            }
            if let Does::Choice { options, .. } = &role {
                for (index, (_, offer)) in options.iter().enumerate() {
                    assert_eq!(role.pick(index), Some(offer));
                }
            }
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
            let Some(click) = place.kind.click() else {
                continue;
            };
            let key = match place.kind {
                Does::Check { .. } => Key::Space,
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
        assert_eq!(state.order(), controls, "{kind}");
        controls.retain(|focus| !state.is_heading(focus));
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
        ..Start::in_zone(Zone::UTC)
    });
    // Where the focus is, the UI says with each press: here, where the dialog opens.
    let escape = |state: &State, at: &Focus| press(state, at, &Press::from(Key::Escape));
    let name = Focus::Dialog(InDialog::Name);
    let opener = Focus::Pane(InPane::Close);
    assert_eq!(escape(&state, &Focus::View(InView::Top)), None);
    run(
        &mut state,
        [Command::ToggleContexts, Command::Begin(Task::CreateContext)],
    );
    assert_eq!(escape(&state, &name), Some(Ok(Command::Close)));
    run(&mut state, [Command::Close]);
    assert!(state.dialog().is_none() && state.shows_contexts());
    assert_eq!(escape(&state, &opener), Some(Ok(Command::Close)));
    run(&mut state, [Command::Close]);
    assert!(!state.shows_contexts());
    assert_eq!(escape(&state, &Focus::Header(InHeader::Contexts)), None);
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
        (root, Key::End, to(RowKey::More(ROOT, PAGE.get()))),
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
        (RowKey::More(ROOT, PAGE.get()), Key::Down, None),
        (
            RowKey::More(ROOT, PAGE.get()),
            Key::Enter,
            Some(Ok(Command::ReadMore(TreeId::Side, ROOT))),
        ),
    ] {
        let given = press(&state, &row(from), &Press::from(pressed));
        assert_eq!(given, expected, "{from:?} {pressed:?}");
    }
    run(&mut state, [Command::GoToRow(TreeId::Side, key(TOUR))]);
    assert_eq!(state.take().focus, Some(row(key(TOUR))));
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
        Focus::View(InView::Origin(Lead::Context)),
        Focus::Dialog(InDialog::Confirm),
        Focus::Dialog(InDialog::Filter(InFilter::Remove(3))),
        Focus::row(TreeId::Side, RowKey::Context(context(99))),
        Focus::row(TreeId::Target, RowKey::Context(ROOT)),
        Focus::Pane(InPane::Close),
    ] {
        assert_eq!(state.control(&gone), None, "{gone:?}");
        assert_eq!(state.place(&gone).kind, Does::Inert);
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
        Command::Open(Location::Chats),
        Command::Write(Field::Chats, "share".into()),
        Command::ChooseKind(Kind::Query),
        Command::EditFilter(FilterEdit::Remove(0)),
        Command::Begin(Task::EditRules),
        Command::Write(Field::Message, "walked".into()),
        Command::Open(Location::read(&chat_path(quiet()))),
        Command::Open(Location::read(&chat_path(waiting()))),
        Command::Stop(quiet()),
        Command::Stop(waiting()),
        Command::Save(Box::new(detail(item(PLAIN)).item), "a".into()),
        Command::OpenCopy(item(PLAIN)),
        Command::StopOpening(item(PLAIN)),
        Command::Settings(settings::Command::Set(Setting::Palette(SetName::new(
            "github",
        )))),
        Command::Settings(settings::Command::Set(Setting::Palette(SetName::new(
            "catppuccin",
        )))),
        Command::Begin(Task::Upload),
        Command::Take(Handed::dropped(
            ["/f", "/g"].map(Into::into).into(),
            vec![NotTaken::new("h", "It is a folder")],
        )),
        Command::Open(Location::read(&support::states::of_item(PLAIN))),
    ];
    if let Some(view) = state.signals() {
        let jobs = view.flow().jobs();
        offers.extend(jobs.map(|job| Command::ShowJob(job.id.clone())));
    }
    for focus in state.controls() {
        offers.extend(offered(state.place(&focus).kind).into_iter().flatten());
    }
    offers
}

/// What a stream gives next, as the dice have it. A session that is made is made in `world` too.
fn next_heard(dice: &mut Dice, world: &World, state: &State, listen: &Listen) -> Heard {
    match &listen.source {
        Source::Upload(..) => {
            return match dice.roll(8) {
                0 => Heard::Failed(silence()),
                1 => Heard::Failed(gone()),
                2 => Heard::Lost,
                3 => placed(item(1), dice.roll(2) == 0),
                4 => sending(9, Reached::Arrived(item(1))),
                _ => sending(9, Reached::Nothing),
            };
        }
        Source::Cancel(..) => {
            return match dice.roll(4) {
                0 => Heard::Failed(silence()),
                1 => Heard::Cancelled(Cancelled::Arrived(item(1))),
                _ => Heard::Cancelled(Cancelled::Stopped),
            };
        }
        Source::Copy(_) => {
            let handed = |answer| {
                Heard::Handed(copy::Handed {
                    answer,
                    changed: Vec::new(),
                })
            };
            return match dice.roll(6) {
                0 => Heard::Failed(silence()),
                1 => Heard::Lost,
                2 => handed(Handover::Opened),
                3 => handed(Handover::Dismissed),
                4 => Heard::Copy(copy::Step::Handed),
                _ => Heard::Copy(copy::Step::Fetched(1)),
            };
        }
        Source::Content(..) | Source::Save(..) => {
            return match dice.roll(5) {
                0 => Heard::Failed(silence()),
                1 => Heard::Lost,
                2 => Heard::Saved("a".into()),
                3 => Heard::Preview(Preview::Empty),
                _ => Heard::Read(9),
            };
        }
        Source::Page(page) => {
            return match dice.roll(3) {
                0 => Heard::Lost,
                1 => Heard::Page(page.came(Err(PageError::TooSlow))),
                _ => Heard::Page(page.came(Err(PageError::Damaged))),
            };
        }
        Source::Recording(_) => {
            return match dice.roll(3) {
                0 => Heard::Lost,
                1 => Heard::Recording(Event::Ended),
                _ => Heard::Recording(Event::Failed(Fault::ServerGone.into())),
            };
        }
        Source::Stages(_) => {
            return match dice.roll(5) {
                0 => Heard::Stage(Told::Connected { missed: true }),
                1 => Heard::Stage(Told::Lost(silence())),
                2 => stage(Step::Retried),
                3 => stage(Step::Ingested),
                _ => stage(Step::Queued),
            };
        }
        Source::Signals => {
            let run = Run::new([1, 2, 3][dice.roll(3)], "a", 0);
            let event = |passed: Passed| Told::Event(Signal::read(&passed.json));
            let heard = match dice.roll(6) {
                0 => return Heard::Lost,
                1 if state.signals().map(SignalsView::live) == Some(&Live::Connected) => {
                    Told::Reconnecting
                }
                1 => Told::Lost(silence()),
                2 => Told::Connected { missed: true },
                3 => event(run.queued(0)),
                4 => event(run.started(5, 2)),
                _ => event(run.committed(9, 1)),
            };
            return Heard::Signal(heard, Timestamp::now());
        }
        Source::Events | Source::Message(..) | Source::Decisions(..) => {}
    }
    let Source::Events = &listen.source else {
        let has_session = match &listen.source {
            Source::Message(Address::New(_), _) => {
                // The state tells it apart by where the post goes now.
                let of_it = |id: SessionId| state.sent_to(here(id)).is_some();
                let mut made = world.chats.borrow().ids().into_iter();
                made.any(of_it) || state.sent_to(Address::New(context(PSYOPS))).is_none()
            }
            _ => true,
        };
        if !has_session {
            return match dice.roll(3) {
                0 => Heard::Refused(Trouble::NotSent(silence())),
                _ => Heard::Made(world.chats.borrow_mut().make()),
            };
        }
        let number = [0, 1, 2, 3, 4][dice.roll(5)];
        return match dice.roll(10) {
            0 => Heard::Refused(Trouble::Failed(silence())),
            1 => Heard::Queued(waits(70 + number, "walked")),
            2 => Heard::Lost,
            3 => ended(Ending::Done),
            4 => ended(Ending::Cut(None)),
            5 => Heard::Started,
            6 => took(70 + number, "walked"),
            7 => committed(),
            _ => text(None, "word "),
        };
    };
    let turn = |session| Happening::Turn {
        context: context(PSYOPS),
        session,
    };
    let put = |parent, how| Happening::ContextPut {
        context: context(TOUR),
        parent: Some(parent),
        how,
    };
    match dice.roll(9) {
        0 => damaged(),
        1 => Heard::Events(Told::Connected { missed: true }),
        // As a feed tells it: the break first, and the loss once that lasts.
        2 if state.live() == &Live::Connected => Heard::Events(Told::Reconnecting),
        2 => Heard::Events(Told::Lost(silence())),
        3 => happened(turn(quiet())),
        4 => happened(turn(waiting())),
        5 => happened(put(ROOT, Put::Renamed)),
        6 => happened(put(context(SHARE), Put::Moved)),
        7 => happened(Happening::Rules(ROOT)),
        _ => happened(Happening::ItemDeleted(item(1))),
    }
}

/// What a person sees that nothing heard may take from them.
fn in_hand(state: &State) -> impl PartialEq + use<> {
    let written = match state.dialog() {
        Some(Dialog::Rules { draft, .. }) => {
            Some((draft.tool().map(str::to_owned), draft.effect().cloned()))
        }
        _ => None,
    };
    // Of a delete it is what it says. That its names are read again takes nothing from anyone.
    let deletes = match state.dialog() {
        Some(Dialog::Delete(it)) => Some((
            (it.target(), it.name(), it.costs(), it.losers()),
            (it.unsent(), it.news().map(str::to_owned), it.action()),
        )),
        _ => None,
    };
    let dialog = state.dialog().cloned().map(|dialog| match dialog {
        // As one of the others that hold nothing.
        Dialog::Delete(_) => Dialog::Help,
        // Its lists and its tree are read again, and what is written in it stays.
        Dialog::Rules { context, .. } => Dialog::Rules {
            context,
            read: Load::Reading(None),
            news: Box::default(),
            draft: RuleDraft::new(),
        },
        // Its tree is read again too, and what was chosen there may be gone.
        Dialog::MoveContext { context, .. } => Dialog::MoveContext {
            context,
            to: Picker::new(),
        },
        Dialog::LookWithin { .. } => Dialog::LookWithin { to: Picker::new() },
        Dialog::Upload { .. } => Dialog::Upload {
            to: Picker::new(),
            adding: Adding::default(),
        },
        other => other,
    });
    let files = state.files_listed().cloned();
    let rows = state.rows_of_files().files.len();
    (
        (dialog, deletes, files, rows),
        written,
        state.shows_notices(),
        state.shows_contexts(),
        (state.query().to_owned(), state.chats_typed().to_owned()),
        state.chats_within().map(|it| it.id),
        (state.location().to_string(), state.view_place()),
        state.beside(),
    )
}

/// An item by a name of which a copy may be opened. Every other answer is as it was.
fn called_a_pdf(mut answer: Answer) -> Answer {
    if let Answer::Item(read) = &mut answer
        && let Ok(detail) = &mut **read
    {
        detail.item.name.push_str(".pdf");
    }
    answer
}

/// Each read that shows in the end was sent after everything that was heard before: the turn it was sent in,
/// by the state's own count, is checked through `sent`, which holds when each was first waited for.
fn first_waited(sent: &mut Vec<(Wait, usize)>, state: &State, now: usize) {
    for wait in state.waits_for() {
        if !sent.iter().any(|(known, _)| *known == wait) {
            sent.push((wait, now));
        }
    }
}

/// The work on uploads that is under way.
fn going(state: &State) -> Vec<Listen> {
    let listens = state.listens().into_iter();
    let is_upload = |it: &Listen| matches!(it.source, Source::Upload(..) | Source::Cancel(..));
    listens.filter(is_upload).collect()
}

/// Does to the disk what `request` asks.
fn write(disk: &mut Vec<(UploadId, Noted)>, kept: &mut Settings, request: &Request) {
    match request {
        Request::Note(id, noted) => {
            disk.retain(|(known, _)| known != id);
            disk.extend(noted.iter().map(|noted| (*id, (**noted).clone())));
        }
        Request::Settings(settings::Request::Write(choices)) => {
            *kept = choices
                .iter()
                .fold(kept.clone(), |all, choice| all.with(choice.clone()));
        }
        _ => {}
    }
}

/// The rules, after each step: (1) what is refused changes nothing, (2) what is late changes nothing, (3) nothing
/// is waited for or listened to twice, (4) what is heard never stops a read that is under way, (5) nor closes,
/// covers, or moves anything a person has in hand, (6) a post that ended is never listened to again, and (7) the
/// focus is on something that can be used. (9) An upload goes on until it ends or a person stops that one, and
/// (10) three are sent at the most, with nobody waiting while there is room. (11) What is written to the disk is
/// written one at a time. In the end, (8) what was read last was asked after the last event that could be about
/// it, and (12) the disk holds the uploads that aren't over, as they are, and the last choices.
#[test]
fn no_walk_of_commands_answers_and_events_in_any_order_ends_in_a_contradiction() {
    let mut heard_in_all = 0;
    let mut world = World::new();
    for seed in 1..=400 {
        let mut dice = Dice(seed * 0x9e37_79b9);
        world.fill();
        let mut state = State::new(Start::in_zone(Zone::UTC));
        let mut late: Vec<(Wait, Answer)> = Vec::new();
        let mut over: Vec<Listen> = Vec::new();
        let mut sent: Vec<(Wait, usize)> = Vec::new();
        let mut read: Vec<(Request, usize)> = Vec::new();
        let mut damaged_at = None;
        let mut disk: Vec<(UploadId, Noted)> = Vec::new();
        let mut kept = Settings::default();
        for step in 0..120 {
            let told = format!("seed {seed}, step {step}");
            let listened = state.listens();
            first_waited(&mut sent, &state, step);
            let going = going(&state);
            let mut stopped = None;
            match dice.roll(8) {
                0 | 1 => {
                    let offers = offers(&state);
                    let command = offers[dice.roll(offers.len())].clone();
                    stopped = match &command {
                        Command::Pause(id) | Command::Cancel(id) => Some(*id),
                        _ => None,
                    };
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
                            _ => called_a_pdf(world.answer(&wait.request).unwrap()),
                        };
                        late.push((wait.clone(), answer.clone()));
                        write(&mut disk, &mut kept, &wait.request);
                        state.answer(&wait, answer);
                        let at = sent.iter().find(|(known, _)| *known == wait).unwrap().1;
                        read.retain(|(request, _)| *request != wait.request);
                        read.push((wait.request, at));
                    }
                }
                3 => match [
                    None,
                    Some(Areas::Tabs),
                    Some(Areas::OneAtATime),
                    Some(Areas::Both),
                ][dice.roll(4)]
                {
                    None => state.set_wide(dice.roll(2) == 0),
                    Some(areas) => {
                        let at = [
                            Focus::Elsewhere,
                            Focus::View(InView::Message),
                            Focus::Chat(InView::Message),
                        ];
                        let focus = at[dice.roll(3)].clone();
                        assert_eq!(state.run(Command::SetAreas(areas, focus)), Ok(()));
                    }
                },
                4 => {
                    // The focus lands on a row, which becomes its tree's current one.
                    let rows = state
                        .controls()
                        .into_iter()
                        .filter_map(|focus| match focus {
                            Focus::Pane(InPane::Row(key)) => Some((TreeId::Side, key)),
                            Focus::Dialog(InDialog::Row(key)) => Some((TreeId::Target, key)),
                            _ => None,
                        });
                    let rows: Vec<_> = rows.collect();
                    if !rows.is_empty() {
                        let (tree, key) = rows[dice.roll(rows.len())];
                        let _ = state.send(Command::GoToRow(tree, key));
                    }
                }
                5 if !late.is_empty() => {
                    let (wait, answer) = late[dice.roll(late.len())].clone();
                    let before = state.clone();
                    let is_awaited = state.waits_for().contains(&wait);
                    state.answer(&wait, answer);
                    assert!(is_awaited || state == before, "{told}: {wait:?} was late");
                }
                _ => {
                    let listen = if over.is_empty() || dice.roll(4) > 0 {
                        let listens = state.listens();
                        if listens.is_empty() {
                            continue;
                        }
                        listens[dice.roll(listens.len())].clone()
                    } else {
                        over[dice.roll(over.len())].clone()
                    };
                    let heard = next_heard(&mut dice, &world, &state, &listen);
                    if !state.is_ready(&listen, &heard) {
                        continue;
                    }
                    stopped = match listen.source {
                        Source::Upload(id, _) | Source::Cancel(id, _) => Some(id),
                        _ => None,
                    };
                    let before = state.clone();
                    state.hear(&listen, heard.clone());
                    heard_in_all += 1;
                    if over.contains(&listen) {
                        assert_eq!(state, before, "{told}: {heard:?} after its end");
                    }
                    if heard == damaged() && state != before {
                        damaged_at = Some(step);
                    }
                    let opens = matches!(heard, Heard::Made(_));
                    assert!(
                        opens || in_hand(&state) == in_hand(&before),
                        "{told}: {heard:?}"
                    );
                    let chosen = state.marked(TreeId::Target);
                    assert!(
                        opens || chosen.is_none() || chosen == before.marked(TreeId::Target),
                        "{told}: {heard:?} chose another context"
                    );
                    if listen.source == Source::Events {
                        let after = state.waits_for();
                        for wait in before.waits_for() {
                            // A closed branch forgets what is below it when it changes.
                            let is_forgotten = match wait.request {
                                Request::Children(id, of, _) => {
                                    state.tree(id).unwrap().contents(of).is_none()
                                }
                                _ => false,
                            };
                            let goes_on = after.contains(&wait) || is_forgotten;
                            assert!(goes_on, "{told}: {wait:?} was stopped");
                        }
                    }
                }
            }
            let listens = state.listens();
            let ended = listened.iter().filter(|it| !listens.contains(it));
            let ended = ended.filter(|it| it.source != Source::Events);
            over.extend(ended.cloned());
            for (index, listen) in listens.iter().enumerate() {
                assert!(!over.contains(listen), "{told}: {listen:?} again");
                assert!(
                    !listens[..index].contains(listen),
                    "{told}: {listen:?} twice"
                );
            }
            let goes = self::going(&state);
            for listen in &going {
                let (Source::Upload(id, _) | Source::Cancel(id, _)) = listen.source else {
                    continue;
                };
                let goes_on = goes.contains(listen) || stopped == Some(id);
                assert!(goes_on, "{told}: {listen:?} was stopped");
            }
            let stages = || state.uploads().iter().map(|it| it.stage());
            let at_once = stages().filter(|it| **it == Stage::Going).count();
            let has_waiting = stages().any(|it| *it == Stage::Waiting);
            assert!(at_once <= 3 && (at_once == 3 || !has_waiting), "{told}");
            let waits = state.waits_for();
            let writes = |is_it: &dyn Fn(&Request) -> bool| {
                waits.iter().filter(|wait| is_it(&wait.request)).count()
            };
            assert!(
                writes(&|it| matches!(it, Request::Settings(_))) <= 1,
                "{told}"
            );
            assert!(writes(&|it| matches!(it, Request::Place(_))) <= 1, "{told}");
            for upload in state.uploads() {
                let is_of = |it: &Request| matches!(it, Request::Note(id, _) if *id == upload.id());
                assert!(writes(&is_of) <= 1, "{told}: two notes at once");
            }
            for (index, wait) in waits.iter().enumerate() {
                let mut others = waits[..index].iter();
                assert!(
                    !others.any(|other| other.request == wait.request),
                    "{told}: {wait:?} twice"
                );
            }
            let tree = state.tree(TreeId::Side).unwrap();
            let rows = tree.rows().map(|row| tree.index(row.key));
            assert!(
                rows.eq((0..tree.count()).map(Some)),
                "{told}: the layout is old"
            );
            let location = state.location();
            // One that turned out to be gone is asked for anew by the same address.
            let again = Location::read(&location.to_string());
            assert_eq!(again.to_string(), location.to_string(), "{told}");
            if state.beside().is_some() {
                let view = Area::of(&state.view_place());
                assert_ne!(view, Some(Area::Chats), "{told}: a chat twice");
            }
            let has_drawer = state.has_drawer() && state.shows_contexts();
            assert!(
                !(has_drawer && state.shows_notices()),
                "{told}: two are open"
            );
            let place = state.place(&Focus::Elsewhere);
            assert!(
                !state.has_modal() || place.leave.is_some(),
                "{told}: nothing leaves"
            );
        }
        while let Some(wait) = state.waits_for().first().cloned() {
            first_waited(&mut sent, &state, 120);
            write(&mut disk, &mut kept, &wait.request);
            world.give(&mut state, &wait);
            let at = sent.iter().find(|(known, _)| *known == wait).unwrap().1;
            read.retain(|(request, _)| *request != wait.request);
            read.push((wait.request, at));
        }
        assert_eq!(state.sending(), None);
        let open = state.uploads().iter().filter(|it| !it.is_over());
        let open: Vec<(UploadId, bool)> = open
            .map(|it| (it.id(), *it.stage() == Stage::Paused))
            .collect();
        disk.sort_by_key(|(id, _)| state.uploads().iter().position(|it| it.id() == *id));
        let noted: Vec<(UploadId, bool)> = disk
            .iter()
            .map(|(id, noted)| (*id, noted.is_paused))
            .collect();
        assert_eq!(noted, open, "seed {seed}: the notes are old");
        assert_eq!(*state.settings(), kept, "seed {seed}: a choice is lost");
        if let Some(damaged_at) = damaged_at {
            let path = Request::Path(state.selected());
            let found = read.iter().find(|(request, _)| *request == path);
            let is_new = found.is_some_and(|(_, at)| *at > damaged_at);
            let same = state.path().shown().is_none();
            assert!(is_new || same, "seed {seed}: {path:?} is old");
        }
    }
    assert!(heard_in_all > 5_000, "{heard_in_all}");
}
