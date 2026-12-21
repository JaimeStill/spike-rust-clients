//! The tree of contexts as a person meets it, by WAI-ARIA's tree view: each row heard with its level, whether it is
//! open, and its place among its siblings, read as AccessKit's adapters read it; one Tab stop; and arrows that open,
//! close, go in, and go up, which a tool's Expand and Collapse and a click on a row's marker send as well.

mod support;

use mikoshi_domain::contexts::{Contents, Context, ContextParts, Name, Path};
use mikoshi_domain::id::ContextId;
use mikoshi_screens::Screen;
use mikoshi_screens::screen::Id;
use mikoshi_state::focus::InPane;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Request};
use mikoshi_state::state::Start;
use mikoshi_state::tree::RowKey;
use native_own::Window;
use native_sdk::page::Page;
use native_toolkit::accesskit::{Action, Role};
use native_toolkit::contract::Driver;
use native_toolkit::node_id;
use native_toolkit::router::{Key, Modifiers};
use support::reader::{Reading, read};
use support::{Bare, open};

const SHARE: u32 = 1;
const PSYOPS: u32 = 2;
const TAPES: u32 = 3;
const TOUR: u32 = 4;
const VIEWS: u32 = 5;

fn id(number: u32) -> ContextId {
    if number == 0 {
        return ContextId::ROOT;
    }
    format!("00000000-0000-0000-0000-{number:012}")
        .parse()
        .unwrap_or_else(|it| panic!("{it:?}"))
}

/// The contexts there are, each with its parent:
///
/// ```text
/// root
///   share
///     psyops
///       tapes
///   tour
///   views
/// ```
const WORLD: [(u32, Option<u32>, &str); 6] = [
    (0, None, "root"),
    (SHARE, Some(0), "share"),
    (PSYOPS, Some(SHARE), "psyops"),
    (TAPES, Some(PSYOPS), "tapes"),
    (TOUR, Some(0), "tour"),
    (VIEWS, Some(0), "views"),
];

fn context(number: u32) -> Context {
    let (_, parent, name) = WORLD
        .into_iter()
        .find(|(own, ..)| *own == number)
        .unwrap_or_else(|| panic!("no context {number}"));
    Context::new(ContextParts {
        id: id(number),
        parent: parent.map(id),
        name: Name::new(name).unwrap_or_else(|it| panic!("{it:?}")),
        contents: Contents::Explicit,
        created: "2026-12-19T16:03:28Z"
            .parse()
            .unwrap_or_else(|it| panic!("{it:?}")),
    })
    .unwrap_or_else(|it| panic!("{it:?}"))
}

fn number(of: ContextId) -> u32 {
    let found = WORLD.into_iter().find(|(own, ..)| id(*own) == of);
    found.map_or(u32::MAX, |(own, ..)| own)
}

/// Answers the tree's reads at once, each branch on one page.
fn answer(request: &Request) -> Option<Answer> {
    match request {
        Request::Children(_, parent, _) => {
            let parent = number(*parent);
            let below = WORLD
                .into_iter()
                .filter(|(_, above, _)| *above == Some(parent));
            let items = below.map(|(own, ..)| Ok(context(own))).collect();
            Some(Answer::Children(Ok(Page {
                items,
                size: 20,
                more: false,
                next: None,
                page: None,
                total: None,
            })))
        }
        Request::Path(of) => {
            let mut way = vec![number(*of)];
            while let Some(Some(above)) = way
                .last()
                .and_then(|own| WORLD.into_iter().find(|(it, ..)| it == own))
                .map(|(_, above, _)| above)
            {
                way.push(above);
            }
            let contexts: Vec<Context> = way.into_iter().rev().map(context).collect();
            Some(Answer::Path(Ok(Path::try_from(contexts).ok()?)))
        }
        Request::Covered(..) => Some(Answer::Covered(Ok(Covered {
            page: Page {
                items: Vec::new(),
                size: 20,
                more: false,
                next: None,
                page: Some(1),
                total: Some(0),
            },
            below: Vec::new(),
        }))),
        _ => None,
    }
}

/// A wide window open on psyops, whose branch the tree opens down to.
fn on_psyops() -> Window<Screen<Bare>> {
    let start = Start {
        location: Location::Context(id(PSYOPS)),
        ..Start::default()
    };
    open(start, answer, 1280.0)
}

fn row(number: u32) -> Id {
    Id::Pane(InPane::Row(RowKey::Context(id(number))))
}

/// What a tool hears of a row.
fn heard(window: &Window<Screen<Bare>>, number: u32) -> Reading {
    let node = node_id(&row(number));
    let reading = window.told(|heard| read(heard, node));
    reading.unwrap_or_else(|| panic!("row {number} isn't in the tree a tool reads"))
}

/// What a tool hears of a row: its level, its place among its siblings and their count, and whether it is open.
fn place(window: &Window<Screen<Bare>>, number: u32) -> (usize, (usize, usize), Option<bool>) {
    let read = heard(window, number);
    assert_eq!(read.role, Role::TreeItem, "{read:?}");
    let level = read
        .level
        .unwrap_or_else(|| panic!("{read:?} has no level"));
    let place = read
        .place
        .unwrap_or_else(|| panic!("{read:?} has no place in a set"));
    (level, place, read.expanded)
}

fn press(window: &mut Window<Screen<Bare>>, key: Key) {
    window.press(key, Modifiers::NONE);
    window.frame();
    window.rest();
}

#[test]
fn each_row_is_heard_with_its_level_its_place_among_its_siblings_and_whether_it_is_open() {
    let window = on_psyops();
    assert_eq!(place(&window, 0), (1, (1, 1), Some(true)), "root");
    assert_eq!(place(&window, SHARE), (2, (1, 3), Some(true)), "share");
    assert_eq!(place(&window, PSYOPS), (3, (1, 1), Some(false)), "psyops");
    assert_eq!(place(&window, TOUR), (2, (2, 3), Some(false)), "tour");
    assert_eq!(place(&window, VIEWS), (2, (3, 3), Some(false)), "views");
    let tapes = window.told(|heard| read(heard, node_id(&row(TAPES))));
    assert_eq!(tapes, None, "a closed branch's rows aren't there");
}

#[test]
fn the_current_context_is_the_one_selected_row() {
    let window = on_psyops();
    let selected = [0, SHARE, PSYOPS, TOUR, VIEWS].map(|it| heard(&window, it).selected);
    assert_eq!(
        selected,
        [
            Some(false),
            Some(false),
            Some(true),
            Some(false),
            Some(false)
        ]
    );
}

#[test]
fn a_branch_opened_is_heard_open_and_its_rows_in_a_set_of_their_own() {
    let mut window = on_psyops();
    let psyops = node_id(&row(PSYOPS));
    window.ask(Action::Expand, psyops);
    window.frame();
    window.rest();
    assert_eq!(place(&window, PSYOPS), (3, (1, 1), Some(true)));
    assert_eq!(place(&window, TAPES), (4, (1, 1), Some(false)));
    window.ask(Action::Collapse, node_id(&row(SHARE)));
    window.frame();
    window.rest();
    assert_eq!(place(&window, SHARE), (2, (1, 3), Some(false)));
    assert_eq!(place(&window, TOUR), (2, (2, 3), Some(false)));
    let gone = window.told(|heard| read(heard, psyops));
    assert_eq!(gone, None, "a closed branch's rows go");
}

#[test]
fn the_tree_is_one_tab_stop_on_the_current_row() {
    let mut window = on_psyops();
    let mut stops = Vec::new();
    for _ in 0..40 {
        window.tab(false);
        window.frame();
        window.rest();
        if let Some(focus) = window.app().focus().cloned() {
            stops.push(focus);
        }
    }
    let rows: Vec<&Id> = stops
        .iter()
        .filter(|it| matches!(it, Id::Pane(InPane::Row(_))))
        .collect();
    assert!(!rows.is_empty(), "Tab never reached the tree: {stops:?}");
    assert!(rows.iter().all(|it| **it == row(PSYOPS)), "{rows:?}");
}

/// Moves the focus to a row, as the program does.
fn focus_on(window: &mut Window<Screen<Bare>>, number: u32) {
    window.ask(Action::Focus, node_id(&row(number)));
    window.frame();
    window.rest();
    assert_eq!(window.app().focus(), Some(&row(number)));
}

#[test]
fn arrows_go_as_the_tree_view_idiom_says() {
    let mut window = on_psyops();
    focus_on(&mut window, PSYOPS);
    // Right on a closed row opens it, and again goes into it.
    press(&mut window, Key::Right);
    assert_eq!(heard(&window, PSYOPS).expanded, Some(true));
    assert_eq!(window.app().focus(), Some(&row(PSYOPS)));
    press(&mut window, Key::Right);
    assert_eq!(window.app().focus(), Some(&row(TAPES)));
    // Left on a closed row goes up, and on an open one closes it.
    press(&mut window, Key::Left);
    assert_eq!(window.app().focus(), Some(&row(PSYOPS)));
    press(&mut window, Key::Left);
    assert_eq!(heard(&window, PSYOPS).expanded, Some(false));
    assert_eq!(window.app().focus(), Some(&row(PSYOPS)));
    press(&mut window, Key::Home);
    assert_eq!(window.app().focus(), Some(&row(0)));
    press(&mut window, Key::End);
    assert_eq!(window.app().focus(), Some(&row(VIEWS)));
    press(&mut window, Key::Up);
    assert_eq!(window.app().focus(), Some(&row(TOUR)));
    press(&mut window, Key::Down);
    assert_eq!(window.app().focus(), Some(&row(VIEWS)));
}

#[test]
fn a_click_on_a_rows_marker_sends_what_its_arrow_does() {
    let mut window = on_psyops();
    let marker = window.app().places().find_map(|(id, rect, key)| {
        (*id == row(PSYOPS) && key == Some(Key::Right)).then_some(rect)
    });
    let marker = marker.unwrap_or_else(|| panic!("psyops' marker isn't placed"));
    let at = marker.center();
    window.button(at, false, true);
    window.button(at, false, false);
    window.frame();
    window.rest();
    assert_eq!(heard(&window, PSYOPS).expanded, Some(true));
    assert_eq!(place(&window, TAPES), (4, (1, 1), Some(false)));
}

/// Where each control is placed now.
fn placed(window: &Window<Screen<Bare>>, id: &Id) -> Option<native_toolkit::Rect> {
    let places = window.app().places();
    places
        .filter(|(own, ..)| *own == id)
        .map(|(_, rect, _)| rect)
        .next()
}

#[test]
fn choosing_a_context_moves_no_row_of_the_tree() {
    let mut window = on_psyops();
    let before: Vec<_> = [0, SHARE, PSYOPS, TOUR, VIEWS]
        .map(|it| placed(&window, &row(it)))
        .into();
    assert!(before.iter().all(Option::is_some), "{before:?}");
    // From psyops to the root, whose actions are fewer, and back.
    focus_on(&mut window, 0);
    press(&mut window, Key::Enter);
    let after: Vec<_> = [0, SHARE, PSYOPS, TOUR, VIEWS]
        .map(|it| placed(&window, &row(it)))
        .into();
    assert_eq!(before, after);
}

#[test]
fn the_views_controls_scroll_into_view_at_390_at_the_largest_text() {
    use mikoshi_state::settings::{Setting, Settings, TextSize};
    let mut start = Start {
        location: Location::Context(id(PSYOPS)),
        is_wide: false,
        ..Start::default()
    };
    let largest = TextSize::ALL.last().copied();
    let largest = largest.unwrap_or_else(|| panic!("no text sizes"));
    start.left.settings = Settings::default().with(Setting::TextSize(largest));
    let mut window = open(start, answer, 390.0);
    let height = 450.0;
    window.resize((390.0, height));
    window.frame();
    window.rest();
    let mut seen = Vec::new();
    for _ in 0..30 {
        window.tab(false);
        window.frame();
        window.rest();
        let Some(focus) = window.app().focus().cloned() else {
            continue;
        };
        if matches!(focus, Id::View(_)) {
            let at = placed(&window, &focus);
            let at = at.unwrap_or_else(|| panic!("{focus:?} has the focus and isn't placed"));
            // A place is clipped to what shows, so one out of view is a line or less.
            assert!(
                at.top >= 0.0 && at.bottom <= height && at.bottom - at.top >= 24.0,
                "{focus:?} has the focus out of view, at {at:?}"
            );
            seen.push(focus);
        }
    }
    assert!(
        seen.len() > 1,
        "Tab reached too little of the view: {seen:?}"
    );
}
