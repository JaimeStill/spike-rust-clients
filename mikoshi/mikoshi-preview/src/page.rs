//! The page the screen declares, over every state the made-up service has: each part of it once, in the state's order,
//! and nothing twice or left out. What is said in it is held by the tests of `mikoshi-screens`.

use crate::client::{Client, Id, Open, Options, Region, shipped};
use crate::contexts::{DEEP, Stock, name_of};
use crate::item::{Held, Shows};
use crate::search::{Texts, Went};
use crate::session::{self, Talk};
use crate::upload::Adding;
use mikoshi_screens::screen::InNotice;
use mikoshi_state::command::{Command as Asked, Task};
use mikoshi_state::focus::{Focus, InNotices, Part};
use mikoshi_state::location::Location;
use mikoshi_state::state::State;
use native_toolkit::App as _;
use std::collections::HashSet;

/// The region that a part of the page is.
fn region(part: Part) -> Region {
    match part {
        Part::Header => Region::Header,
        Part::Notices => Region::Notices,
        Part::Pane => Region::Pane,
        Part::View => Region::View,
        Part::Dialog => Region::Dialog,
    }
}

/// What the screen calls a control of the state's.
fn named(state: &State, at: &Focus) -> Option<Id> {
    let place = |key| state.notices().iter().position(|(it, _)| it == key);
    Some(match at {
        Focus::Elsewhere => return None,
        Focus::Header(at) => Id::Header(*at),
        Focus::Pane(at) => Id::Pane(*at),
        Focus::View(at) => Id::View(at.clone()),
        Focus::Dialog(at) => Id::Dialog(at.clone()),
        Focus::Notices(InNotices::Follow(key)) => Id::Notice(place(key)?, InNotice::Follow),
        Focus::Notices(InNotices::Dismiss(key)) => Id::Notice(place(key)?, InNotice::Dismiss),
    })
}

/// Holds the page to the state, and returns which parts it has.
fn hold(client: &Client, told: &str) -> Vec<Part> {
    let state = client.state();
    let ids = client.page().ids();
    let mut seen = HashSet::new();
    let twice: Vec<_> = ids.iter().filter(|(_, id)| !seen.insert(id)).collect();
    assert!(twice.is_empty(), "{told}: declared twice: {twice:?}");

    let is_there = |part: &Part| {
        let is_open = *part == Part::Notices && state.shows_notices();
        is_open || !state.order_in(*part).is_empty()
    };
    let parts: Vec<Part> = Part::ALL.into_iter().filter(is_there).collect();
    let is_part = |region: &Region| Part::ALL.iter().any(|part| self::region(*part) == *region);
    let declared = ids.iter().filter_map(|(deep, id)| match id {
        Id::Region(region) if is_part(region) => Some((*deep, *region)),
        _ => None,
    });
    let declared: Vec<_> = declared.collect();
    let wanted: Vec<_> = parts.iter().map(|part| (0, region(*part))).collect();
    assert_eq!(declared, wanted, "{told}: the parts");

    let order: Vec<Id> = state
        .order()
        .iter()
        .filter_map(|at| named(state, at))
        .collect();
    let wanted: HashSet<&Id> = order.iter().collect();
    let declared = ids
        .iter()
        .map(|(_, id)| id)
        .filter(|id| wanted.contains(id));
    let declared: Vec<&Id> = declared.collect();
    let order: Vec<&Id> = order.iter().collect();
    assert_eq!(declared, order, "{told}: the state's controls");
    parts
}

/// What opens over a state. The dialog of tool rules is the state's alone so far: nothing on the screen
/// opens it, and its rows are on no page.
fn overlays() -> Vec<Asked> {
    let tasks = [
        Task::CreateContext,
        Task::RenameContext,
        Task::MoveContext,
        Task::DeleteContext,
        Task::DeleteItem,
        Task::FilterSearch,
        Task::Upload,
        Task::Citations,
        Task::Answers,
        Task::SaveAnswer(1),
    ];
    let mut overlays = vec![
        Asked::ToggleNotices,
        Asked::ToggleContexts,
        Asked::ShowHelp,
        Asked::ShowSettings,
    ];
    overlays.extend(tasks.map(Asked::Begin));
    overlays
}

fn hold_all(options: &[Options]) {
    let mut found = Vec::new();
    for options in options {
        let mut client = Client::new(options.clone(), shipped(), "none");
        let told = format!("{options:?}");
        found.extend(hold(&client, &told));
        client.ask(Asked::Close);
        for overlay in overlays() {
            client.ask(overlay.clone());
            found.extend(hold(&client, &format!("{told}, then {overlay:?}")));
            // The contexts beside the view are no layer, and only the same again brings them back.
            client.ask(match overlay {
                Asked::ToggleContexts => overlay,
                _ => Asked::Close,
            });
        }
    }
    let missing = Part::ALL.iter().find(|part| !found.contains(part));
    assert_eq!(missing, None, "no state has it");
}

fn on_both_widths(options: Options) -> [Options; 2] {
    [true, false].map(|is_wide| Options {
        is_wide,
        ..options.clone()
    })
}

#[test]
fn whatever_is_open_the_page_has_each_part_and_each_control_once_in_the_states_order() {
    let long = [
        Shows::Beginning,
        Shows::Reading,
        Shows::Failed,
        Shows::TooLong,
    ];
    let held = [
        Held::Markdown,
        Held::Json,
        Held::Picture,
        Held::Unshown,
        Held::Unread,
    ];
    let went = [
        Went::Unasked,
        Went::Found(Texts::Dozen),
        Went::Nothing,
        Went::Refused,
        Went::Reading,
    ];
    let mut opens = vec![
        Open::Nothing,
        Open::Drawer,
        Open::Query,
        Open::Refused,
        Open::Move,
        Open::Delete,
        Open::CutOff,
        Open::Kept,
        Open::Upload(Adding::Listed),
        Open::Upload(Adding::Going),
    ];
    opens.extend(held.into_iter().chain(long.map(Held::Long)).map(Open::Item));
    opens.extend(went.map(Open::Search));
    opens.extend(went.map(Open::Filters));
    let options = opens.into_iter().map(|open| Options {
        open,
        ..Options::default()
    });
    hold_all(&options.flat_map(on_both_widths).collect::<Vec<_>>());
}

#[test]
fn wherever_it_is_and_however_the_service_answers_so_it_has() {
    let deep = name_of(DEEP).map_or(Location::HOME, Location::Context);
    let sessions = deep.context().map(Location::Sessions);
    let places = [
        Some(Location::HOME),
        Some(deep),
        sessions,
        session::location(),
        // The service never says what it is.
        Held::location(),
        Some(Location::Signals),
        Some(Location::read("/nowhere/at/all")),
    ];
    let services = [
        (Stock::Some, Talk::Some),
        (Stock::Deep, Talk::Working),
        (Stock::Some, Talk::Failing),
        (Stock::Empty, Talk::Empty),
        (Stock::Silent, Talk::Silent),
        (Stock::Broken, Talk::Broken),
    ];
    let options = places.into_iter().flatten().flat_map(|location| {
        services.map(|(stock, talk)| Options {
            stock,
            talk,
            location: location.clone(),
            ..Options::default()
        })
    });
    hold_all(&options.flat_map(on_both_widths).collect::<Vec<_>>());
}
