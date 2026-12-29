//! The side pane's tree: what it reads, what it shows, and how it follows the selection and each change.

use crate::support::Frame;
use crate::support::{
    PAGE, PSYOPS, ROOT, SHARE, TAPES, TOUR, VIEWS, World, ZULU, context, drawn, held, make, name,
    refusal,
};
use mikoshi_domain::contexts::Contents;
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::time::Zone;
use mikoshi_state::command::{Change, Command, Refusal};
use mikoshi_state::focus::{Focus, InPane};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::state::Start;
use mikoshi_state::state::State;
use mikoshi_state::tree::{REVEALED, RowKey, Shows, TreeId};
use native_core::page::{Page, PageRequest};

const SIDE: TreeId = TreeId::Side;

#[test]
fn it_opens_at_the_root_and_reads_a_page_at_a_time() {
    let world = World::new();
    let mut state = State::new(Start::in_zone(Zone::UTC));
    assert_eq!(drawn(&state), ["-root", "  reading"]);
    world.settle(&mut state);
    assert_eq!(drawn(&state), ["-root", "  +share", "  +tour", "  more"]);
    assert_eq!(state.run(Command::ReadMore(SIDE, ROOT)), Ok(()));
    assert_eq!(drawn(&state), ["-root", "  +share", "  +tour", "  reading"]);
    assert_eq!(
        state.run(Command::ReadMore(SIDE, ROOT)),
        Err(Refusal::NotThere)
    );
    world.settle(&mut state);
    assert_eq!(
        drawn(&state),
        ["-root", "  +share", "  +tour", "  views", "  +zulu"]
    );
    let rows: Vec<_> = state.tree(SIDE).unwrap().rows().collect();
    assert_eq!(
        (rows[3].level, rows[3].position, rows[3].siblings),
        (2, 3, 4)
    );
    assert!(matches!(
        rows[3].shows,
        Shows::Context {
            contents: Contents::Query(_),
            ..
        }
    ));
}

#[test]
fn a_branch_is_read_once_and_one_with_nothing_in_it_no_longer_opens() {
    let world = World::new();
    let mut state = world.open("/");
    let share = context(SHARE);
    world.run(&mut state, Command::Expand(SIDE, share));
    assert_eq!(drawn(&state)[1..3], ["  -share", "    +psyops"]);
    assert_eq!(state.run(Command::Collapse(SIDE, share)), Ok(()));
    assert_eq!(state.run(Command::Expand(SIDE, share)), Ok(()));
    assert_eq!(state.waits_for(), []);
    world.run(&mut state, Command::Expand(SIDE, context(TOUR)));
    assert_eq!(drawn(&state)[3], "  tour");
    let again = Command::Expand(SIDE, context(TOUR));
    assert_eq!(state.run(again), Err(Refusal::NotThere));
}

#[test]
fn it_opens_down_to_the_selected_context_reading_as_many_pages_as_it_takes() {
    let world = World::new();
    let deep = world.open(&format!("/contexts/{}", context(TAPES)));
    assert_eq!(
        drawn(&deep),
        [
            "-root",
            "  -share",
            "    -psyops",
            "      +tapes",
            "  +tour",
            "  more"
        ]
    );
    assert_eq!(deep.marked(SIDE), Some(context(TAPES)));
    let current = deep.tree(SIDE).unwrap().current();
    assert_eq!(current, RowKey::Context(context(TAPES)));
    let late = world.open(&format!("/contexts/{}", context(ZULU)));
    assert_eq!(drawn(&late).last().unwrap(), "  +zulu");
}

/// The root's children come two at a time, and the last of them is the one to open down to.
#[test]
fn the_way_down_reads_a_hundred_further_pages_at_most() {
    let child = |number: usize| context(1000 + u32::try_from(number).unwrap());
    for (count, is_found) in [(2 * (REVEALED + 1), true), (2 * (REVEALED + 1) + 1, false)] {
        let world = World::new();
        let all = (1..=count).map(|it| held(child(it), ROOT, &format!("c{it:04}")));
        world.store.contexts.fill(all);
        let state = world.open(&format!("/contexts/{}", child(count)));
        let tree = state.tree(SIDE).unwrap();
        let shows = tree.shows(RowKey::Context(child(count)));
        assert_eq!(shows, is_found, "the last of {count}");
        let read = 1 + 2 * (REVEALED + 1);
        assert_eq!(tree.count(), read + usize::from(!is_found), "of {count}");
        // It is selected all the same, and reading on comes to it.
        assert_eq!(state.marked(SIDE), Some(child(count)));
    }
}

#[test]
fn a_page_that_fails_costs_its_row_and_can_be_tried_again() {
    let world = World::new();
    let mut state = State::new(Start::in_zone(Zone::UTC));
    state.settle_with(|request| match request {
        Request::Children(..) => Some(request.failed(refusal(503, "busy"))),
        _ => world.answer(request),
    });
    assert_eq!(drawn(&state), ["-root", "  failed"]);
    world.run(&mut state, Command::ReadMore(SIDE, ROOT));
    assert_eq!(drawn(&state), ["-root", "  +share", "  +tour", "  more"]);
}

#[test]
fn a_child_that_cannot_be_read_or_that_would_close_a_circle_costs_its_own_row() {
    let world = World::new();
    let mut state = World::new().open(&format!("/contexts/{}", context(PSYOPS)));
    assert_eq!(state.run(Command::Expand(SIDE, context(PSYOPS))), Ok(()));
    let contents = Contents::Explicit;
    let circle = make(
        context(SHARE),
        Some(context(PSYOPS)),
        "share",
        contents.clone(),
    );
    let elsewhere = make(context(TOUR), Some(ROOT), "tour", contents.clone());
    let fine = make(context(TAPES), Some(context(PSYOPS)), "tapes", contents);
    let unreadable = Unreadable {
        id: None,
        reason: "broken".to_owned(),
    };
    let read = Page {
        items: vec![Ok(circle), Ok(elsewhere), Err(unreadable), Ok(fine)],
        size: 4,
        more: false,
        next: None,
        page: None,
        total: None,
    };
    let page = PageRequest::default();
    let asked = Request::Children(SIDE, context(PSYOPS), page);
    let mut waits = state.waits_for().into_iter();
    let wait = waits.find(|wait| wait.request == asked);
    state.answer(&wait.unwrap(), Answer::Children(Ok(read)));
    world.settle(&mut state);
    assert_eq!(
        drawn(&state)[2..7],
        [
            "    -psyops",
            "      unreadable",
            "      unreadable",
            "      unreadable",
            "      +tapes"
        ]
    );
}

#[test]
fn a_change_moves_its_context_in_place_and_keeps_what_is_open_below_it() {
    let world = World::new();
    let mut state = world.open(&format!("/contexts/{}", context(PSYOPS)));
    world.run(&mut state, Command::ReadMore(SIDE, ROOT));
    world.run(&mut state, Command::Expand(SIDE, context(PSYOPS)));
    let rename = Change::RenameContext(context(SHARE), name("ums"));
    world.run(&mut state, Command::Change(rename));
    assert_eq!(state.told(), ["Renamed share to ums."]);
    assert_eq!(
        drawn(&state),
        [
            "-root",
            "  +tour",
            "  -ums",
            "    -psyops",
            "      +tapes",
            "  views",
            "  +zulu"
        ]
    );
    assert_eq!(state.search_prompt(), "Search ums/psyops");
    let delete = Change::DeleteContext {
        context: context(SHARE),
        descendants: 2,
    };
    world.run(&mut state, Command::Change(delete));
    assert_eq!(drawn(&state), ["-root", "  +tour", "  views", "  +zulu"]);
}

#[test]
fn what_sorts_past_what_was_read_waits_for_its_page() {
    let world = World::new();
    let mut state = world.open("/");
    let rename = Change::RenameContext(context(SHARE), name("yankee"));
    world.run(&mut state, Command::Change(rename));
    assert_eq!(drawn(&state), ["-root", "  +tour", "  more"]);
    world.run(&mut state, Command::ReadMore(SIDE, ROOT));
    let more = ["-root", "  +tour", "  views", "  +yankee", "  more"];
    assert_eq!(drawn(&state), more);
    world.run(&mut state, Command::ReadMore(SIDE, ROOT));
    assert_eq!(drawn(&state)[4..], ["  +zulu"]);
}

#[test]
fn reading_everything_again_takes_in_what_others_changed() {
    let world = World::new();
    let mut state = world.open(&format!("/contexts/{}", context(PSYOPS)));
    world.store.contexts.remove(&context(TOUR).to_string());
    let new = held(context(9), context(SHARE), "alpha");
    world.store.contexts.put(new);
    world.run(&mut state, Command::Reload);
    assert_eq!(
        drawn(&state),
        [
            "-root",
            "  -share",
            "    +alpha",
            "    +psyops",
            "  views",
            "  more"
        ]
    );
}

#[test]
fn the_current_row_goes_from_the_more_row_to_the_first_it_read_and_never_stays_on_what_is_gone() {
    // The UI takes the focus from a row that is gone to the tree's current one, as the page declares; so the current
    // row is where the focus goes.
    let world = World::new();
    let mut state = world.open("/");
    let more = RowKey::More(ROOT, PAGE.get());
    assert_eq!(state.run(Command::GoToRow(SIDE, more)), Ok(()));
    world.run(&mut state, Command::ReadMore(SIDE, ROOT));
    let views = Focus::Pane(InPane::Row(RowKey::Context(context(VIEWS))));
    let current = state.tree(SIDE).unwrap().current();
    assert_eq!(Focus::row(SIDE, current), views);
    assert_eq!(state.run(Command::Collapse(SIDE, ROOT)), Ok(()));
    let root = Focus::Pane(InPane::Row(RowKey::Context(ROOT)));
    let current = state.tree(SIDE).unwrap().current();
    assert_eq!(Focus::row(SIDE, current), root);
    assert_eq!(state.run(Command::Expand(SIDE, ROOT)), Ok(()));
    let current = state.tree(SIDE).unwrap().current();
    assert_eq!(Focus::row(SIDE, current), views);
}

#[test]
fn choosing_a_row_opens_the_context() {
    let world = World::new();
    let mut state = world.open("/");
    let row = Focus::row(SIDE, RowKey::Context(context(TOUR)));
    let chosen = state.place(&row).kind.click().cloned().unwrap().unwrap();
    assert_eq!(chosen, Command::Open(Location::Context(context(TOUR))));
    world.run(&mut state, chosen);
    assert_eq!(state.selected(), context(TOUR));
}

#[test]
fn a_deleted_context_leaves_the_tree_at_once() {
    let world = World::new();
    let mut state = world.open("/");
    let delete = Change::DeleteContext {
        context: context(TOUR),
        descendants: 0,
    };
    assert_eq!(state.run(Command::Change(delete)), Ok(()));
    let change = state.waits_for().remove(0);
    world.give(&mut state, &change);
    let tree = state.tree(SIDE).unwrap();
    assert_eq!(tree.index(RowKey::Context(context(TOUR))), None);
    assert_eq!((tree.count(), tree.rows().count()), (3, 3));
}

/// The branches are read in one order, whenever the client runs: who takes the reads in turn, as a test does that goes through many
/// orders of events, gets the same ones again.
#[test]
fn the_branches_are_read_in_the_same_order_each_time() {
    let world = World::new();
    let reads = || {
        let mut state = world.open(&format!("/contexts/{}", context(PSYOPS)));
        for id in [SHARE, TOUR, PSYOPS] {
            let _ = state.run(Command::Expand(TreeId::Side, context(id)));
        }
        world.settle(&mut state);
        assert_eq!(state.run(Command::Reload), Ok(()));
        let waits = state.waits_for().into_iter().map(|it| it.request);
        let reads = waits.filter(|it| matches!(it, Request::Children(..)));
        reads.collect::<Vec<_>>()
    };
    let first = reads();
    assert!(first.len() > 1, "{first:?}");
    for _ in 0..50 {
        assert_eq!(reads(), first);
    }
}
