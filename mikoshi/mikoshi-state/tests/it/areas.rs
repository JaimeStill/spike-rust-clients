//! The two areas, in a layout that has a way to each.

use crate::support::chat::{chat_path, quiet, run_all, waiting};
use crate::support::states::at;
use crate::support::{PSYOPS, SHARE, TOUR, World, context, gone};
use mikoshi_domain::id::SessionId;
use mikoshi_state::area::{Area, Areas};
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{Focus, InDialog, InHeader, InPane, InView, Part};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::Request;
use mikoshi_state::settings::Command::Set;
use mikoshi_state::settings::Setting;
use mikoshi_state::state::State;

/// The client in a layout with areas, at `path`.
fn placed(world: &World, path: &str) -> State {
    let mut state = world.open(path);
    world.run(
        &mut state,
        Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
    );
    state
}

fn chat(session: SessionId) -> Location {
    Location::read(&chat_path(session))
}

/// Does what a click on a control does.
fn click(world: &World, state: &mut State, at: Focus) {
    let control = state.place(&at);
    let offer = match &control.kind {
        Kind::Link(offer) => Some(offer),
        kind => kind.click(),
    };
    let offer = offer.unwrap_or_else(|| panic!("{at:?}: {control:?}"));
    let command = offer.clone();
    world.run(
        state,
        command.unwrap_or_else(|why| panic!("{at:?}: {why:?}")),
    );
}

fn reads_chats(state: &State) -> bool {
    let waits = state.waits_for();
    waits
        .iter()
        .any(|it| matches!(it.request, Request::Conversations(..)))
}

#[test]
fn the_way_to_an_area_leads_back_to_where_a_person_was_in_it_and_there_to_its_beginning() {
    let world = World::new();
    let mut state = placed(&world, &at(TOUR));
    let (files, chats) = (Focus::Area(Area::Files), Focus::Area(Area::Chats));
    let steps = [
        (chats.clone(), Location::Chats),
        (Focus::Pane(InPane::Chat(waiting())), chat(waiting())),
        (files.clone(), Location::Context(context(TOUR))),
        (chats.clone(), chat(waiting())),
        (chats.clone(), Location::Chats),
        (files.clone(), Location::Context(context(TOUR))),
        (chats, Location::Chats),
    ];
    for (index, (to, there)) in steps.into_iter().enumerate() {
        click(&world, &mut state, to);
        assert_eq!(state.location(), there, "{index}");
        assert_eq!(state.area(), Area::of(&there), "{index}");
    }
    // In the area itself its way leads to the context whose item or search shows.
    let search = Location::read(&format!("{}/search?q=a", at(SHARE)));
    world.run(&mut state, Command::Open(search));
    click(&world, &mut state, files);
    assert_eq!(state.location(), Location::Context(context(SHARE)));
}

#[test]
fn no_way_leads_to_a_chat_that_was_deleted() {
    let world = World::new();
    let mut state = placed(&world, &chat_path(quiet()));
    world.run(&mut state, Command::Open(Location::HOME));
    assert_eq!(state.way_to(Area::Chats), chat(quiet()));
    let begin = Task::DeleteChat(context(PSYOPS), quiet());
    world.run(&mut state, Command::Begin(begin));
    click(&world, &mut state, Focus::Dialog(InDialog::Confirm));
    assert_eq!(state.way_to(Area::Chats), Location::Chats);
}

/// The list beside a chat that was deleted elsewhere doesn't go on to offer it, whether or not that is read again.
#[test]
fn a_chat_that_reads_as_gone_is_no_longer_listed() {
    let world = World::new();
    let mut state = placed(&world, &chat_path(waiting()));
    let row = Focus::Pane(InPane::Chat(waiting()));
    assert!(state.order_in(Part::Pane).contains(&row));
    state.run(Command::Reload).unwrap();
    let waits = state.waits_for().into_iter();
    let mut own = waits.filter(|it| matches!(it.request, Request::Session(..)));
    let own = own.next().unwrap();
    state.answer(&own, own.request.failed(gone()));
    assert!(reads_chats(&state), "the list isn't read yet");
    assert!(!state.order_in(Part::Pane).contains(&row));
    assert_eq!(state.location(), chat(waiting()));
}

/// One list of the chats shows at a time: beside what shows, or in its place.
#[test]
fn the_chats_stand_in_the_side_pane_or_in_the_view_and_nowhere_twice() {
    let world = World::new();
    let one = |state: &State| {
        let pane = state.order_in(Part::Pane);
        let view = state.order_in(Part::View);
        (
            pane.contains(&Focus::Pane(InPane::Chat(waiting()))),
            view.contains(&Focus::View(InView::Session(waiting()))),
        )
    };
    let mut state = placed(&world, "/chats");
    assert_eq!(one(&state), (true, false));
    world.run(&mut state, Command::Settings(Set(Setting::Contexts(false))));
    assert_eq!(one(&state), (false, true), "the pane was put away");
    world.run(&mut state, Command::Settings(Set(Setting::Contexts(true))));
    world.run(&mut state, Command::SetWide(false));
    assert_eq!(one(&state), (false, true), "it is narrow");
    world.run(&mut state, Command::ToggleContexts);
    assert_eq!(one(&state), (false, true), "the contexts lie over it");
    run_all(
        &world,
        &mut state,
        [
            Command::SetWide(true),
            Command::SetAreas(Areas::Tabs, Focus::Elsewhere),
        ],
    );
    assert_eq!(
        one(&state),
        (false, true),
        "no layout but Places has it beside"
    );
}

/// `C` is for the contexts wherever a person is.
#[test]
fn the_key_of_the_contexts_shows_them_in_the_place_of_the_chats() {
    let world = World::new();
    let mut state = placed(&world, &at(TOUR));
    let contexts = Focus::Header(InHeader::Contexts);
    let has_tree = |state: &State| {
        let pane = state.order_in(Part::Pane);
        pane.iter()
            .any(|it| matches!(it, Focus::Pane(InPane::Row(_))))
    };
    assert!(has_tree(&state));
    world.run(&mut state, Command::Open(chat(quiet())));
    assert!(!has_tree(&state));
    click(&world, &mut state, contexts.clone());
    assert!(has_tree(&state));
    assert_eq!(state.location(), Location::Context(context(TOUR)));
    // There it puts them away, and from the chats it shows them again.
    click(&world, &mut state, contexts.clone());
    assert!(!state.shows_contexts());
    world.run(&mut state, Command::Open(chat(quiet())));
    click(&world, &mut state, contexts);
    assert!(has_tree(&state));
    assert_eq!(state.location(), Location::Context(context(TOUR)));
}

#[test]
fn the_ways_between_the_areas_take_the_place_of_the_tabs() {
    let world = World::new();
    let tabs = |state: &State| {
        let view = state.order_in(Part::View);
        [InView::Context, InView::Chat].map(|it| view.contains(&Focus::View(it)))
    };
    let ways = Area::ALL.map(Focus::Area).to_vec();
    for path in [at(SHARE), format!("{}/chat", at(SHARE)), chat_path(quiet())] {
        let mut state = world.open(&path);
        assert_eq!(tabs(&state), [true, true], "{path}");
        assert_eq!(state.order_in(Part::Areas), [], "{path}");
        world.run(
            &mut state,
            Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
        );
        assert_eq!(tabs(&state), [false, false], "{path}");
        assert_eq!(state.order_in(Part::Areas), ways, "{path}");
    }
}

/// Where no way to the chats always stands, one stands over those of a context. The key leads there from anywhere, in either
/// layout.
#[test]
fn the_chats_of_every_context_are_reached_in_every_layout() {
    let world = World::new();
    let all = Focus::View(InView::Chats);
    let mut state = world.open(&format!("{}/chat", at(SHARE)));
    let mut in_areas = state.clone();
    world.run(
        &mut in_areas,
        Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
    );
    assert!(!in_areas.order_in(Part::View).contains(&all));
    click(&world, &mut state, all);
    assert_eq!(state.location(), Location::Chats);
    let key = |state: &State| {
        let mut keys = state.shortcuts().into_iter();
        let own = keys.find(|it| it.character == 't').unwrap();
        own.command.unwrap()
    };
    for areas in [Areas::Tabs, Areas::OneAtATime] {
        let mut state = world.open(&at(TOUR));
        world.run(&mut state, Command::SetAreas(areas, Focus::Elsewhere));
        world.run(&mut state, Command::Open(chat(quiet())));
        world.run(&mut state, Command::Open(Location::HOME));
        let leads = key(&state);
        // With areas it does what the way there does, which leads back.
        let to = if areas == Areas::OneAtATime {
            state.way_to(Area::Chats)
        } else {
            Location::Chats
        };
        assert_eq!(leads, Command::Open(to), "{areas:?}");
    }
}

/// Nobody asks the service for the chats of every context where they don't show.
#[test]
fn the_chats_are_read_while_they_show_and_only_then() {
    let world = World::new();
    let mut state = placed(&world, &at(SHARE));
    assert_eq!(state.conversations(), None);
    state.run(Command::Open(chat(quiet()))).unwrap();
    assert!(reads_chats(&state), "they stand beside it");
    state.run(Command::Open(Location::HOME)).unwrap();
    assert!(!reads_chats(&state));
    state
        .run(Command::SetAreas(Areas::Tabs, Focus::Elsewhere))
        .unwrap();
    state.run(Command::Open(chat(quiet()))).unwrap();
    assert!(!reads_chats(&state));
    state.run(Command::Open(Location::Chats)).unwrap();
    assert!(reads_chats(&state));
    world.settle(&mut state);
    // To go there again is to ask again.
    assert!(!reads_chats(&state));
    state.run(Command::Open(Location::Chats)).unwrap();
    assert!(reads_chats(&state));
}

#[test]
fn a_new_chat_is_in_the_context_that_was_chosen_last() {
    let world = World::new();
    let mut state = placed(&world, &at(TOUR));
    world.run(&mut state, Command::Open(Location::Chats));
    let new = state.place(&Focus::Pane(InPane::NewChat));
    let to = Location::Sessions(context(TOUR));
    assert!(matches!(new.kind, Kind::Link(Ok(Command::Open(it))) if it == to));
    world.run(&mut state, Command::Open(to));
    let view = state.order_in(Part::View);
    assert!(view.contains(&Focus::View(InView::Message)));
    let sessions = view
        .iter()
        .filter(|it| matches!(it, Focus::View(InView::Session(_))));
    assert_eq!(sessions.count(), 0, "they are listed beside it");
}
