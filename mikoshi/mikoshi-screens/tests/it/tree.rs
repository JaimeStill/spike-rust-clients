//! The tree of contexts as a person meets it, by WAI-ARIA's tree view: each row heard with its level, whether it is
//! open, and its place among its siblings, read as AccessKit's adapters read it; one Tab stop; and arrows that open,
//! close, go in, and go up, which a tool's Expand and Collapse and a click on a row's marker send as well.

use crate::support::reader::{Reading, read};
use crate::support::{self, Answers, Shown, focus_on, open, open_at, opening, press, rest, themes};
use mikoshi_domain::contexts::{Contents, Context, ContextParts, Name, Path};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{InHeader, InPane};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Request};
use mikoshi_state::state::Start;
use mikoshi_state::tree::{RowKey, TreeId};
use native_contract::Driver;
use native_core::page::{At, Page};
use native_frame::App;
use native_interface::aria::{Action, Role};
use native_interface::{Key, Modifiers, node_id};
use native_surface::{Point, Rect, Wheel};
use std::cell::Cell;
use std::time::{Duration, Instant};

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
pub fn answer(request: &Request) -> Option<Answer> {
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
fn on_psyops() -> Shown {
    on_psyops_at(1280.0)
}

fn on_psyops_at(width: f32) -> Shown {
    let start = Start {
        location: Location::Context(id(PSYOPS)),
        ..Start::in_zone(Zone::UTC)
    };
    open(start, answer, width)
}

fn row(number: u32) -> Id {
    Id::Pane(InPane::Row(RowKey::Context(id(number))))
}

/// What a tool hears of a row.
fn reading(window: &Shown, number: u32) -> Reading {
    let node = node_id(&row(number));
    let reading = window.told(|heard| read(heard, node));
    reading.unwrap_or_else(|| panic!("row {number} isn't in the tree a tool reads"))
}

/// What a tool hears of a row: its level, its place among its siblings and their count, and whether it is open.
fn standing(window: &Shown, number: u32) -> (usize, (usize, usize), Option<bool>) {
    let read = reading(window, number);
    assert_eq!(read.role, Role::TreeItem, "{read:?}");
    let level = read
        .level
        .unwrap_or_else(|| panic!("{read:?} has no level"));
    let place = read
        .place
        .unwrap_or_else(|| panic!("{read:?} has no place in a set"));
    (level, place, read.expanded)
}

/// AT-SPI hears a row's place and its set's size; its level and open state are in the tree for UIA and macOS, and
/// AccessKit's AT-SPI adapter doesn't map them yet (AccessKit#824; the milestones hold it for M5).
#[test]
fn each_row_is_heard_with_its_place_among_its_siblings_and_carries_its_level_and_open_state() {
    for width in [1280.0, 390.0] {
        let mut window = on_psyops_at(width);
        if width < 768.0 {
            // A narrow window keeps the tree in a drawer, which a tool opens as a person does.
            window.ask(Action::Click, node_id(&Id::Header(InHeader::Contexts)));
            rest(&mut window);
        }
        assert_eq!(
            standing(&window, 0),
            (1, (1, 1), Some(true)),
            "root at {width}"
        );
        assert_eq!(
            standing(&window, SHARE),
            (2, (1, 3), Some(true)),
            "share at {width}"
        );
        assert_eq!(
            standing(&window, PSYOPS),
            (3, (1, 1), Some(false)),
            "psyops at {width}"
        );
        assert_eq!(
            standing(&window, TOUR),
            (2, (2, 3), Some(false)),
            "tour at {width}"
        );
        assert_eq!(
            standing(&window, VIEWS),
            (2, (3, 3), Some(false)),
            "views at {width}"
        );
        let tapes = window.told(|heard| read(heard, node_id(&row(TAPES))));
        assert_eq!(
            tapes, None,
            "a closed branch's rows aren't there at {width}"
        );
    }
}

#[test]
fn the_current_context_is_the_one_selected_row() {
    let window = on_psyops();
    let selected = [0, SHARE, PSYOPS, TOUR, VIEWS].map(|it| reading(&window, it).selected);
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
    rest(&mut window);
    assert_eq!(standing(&window, PSYOPS), (3, (1, 1), Some(true)));
    assert_eq!(standing(&window, TAPES), (4, (1, 1), Some(false)));
    window.ask(Action::Collapse, node_id(&row(SHARE)));
    rest(&mut window);
    assert_eq!(standing(&window, SHARE), (2, (1, 3), Some(false)));
    assert_eq!(standing(&window, TOUR), (2, (2, 3), Some(false)));
    let gone = window.told(|heard| read(heard, psyops));
    assert_eq!(gone, None, "a closed branch's rows go");
}

#[test]
fn the_tree_is_one_tab_stop_on_the_current_row() {
    let mut window = on_psyops();
    let mut stops = Vec::new();
    for _ in 0..40 {
        window.tab(false);
        rest(&mut window);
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

#[test]
fn a_screen_reader_moving_the_focus_moves_the_toolkits_and_the_row_becomes_the_current_one() {
    let mut window = on_psyops();
    // The tool asks; the toolkit moves its own focus, and the state hears the row's command as it lands.
    focus_on(&mut window, &row(TOUR));
    let current = window
        .app()
        .app
        .state()
        .tree(TreeId::Side)
        .map(|tree| tree.current());
    assert_eq!(current, Some(RowKey::Context(id(TOUR))));
    let told = window.told(|heard| heard.focus);
    assert_eq!(
        told,
        Some(node_id(&row(TOUR))),
        "the tool is told where it went"
    );
    // Tab comes back to it as the tree's one stop.
    window.tab(false);
    window.frame();
    window.tab(true);
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&row(TOUR)));
}

#[test]
fn a_row_that_goes_gives_the_focus_to_the_trees_current_one() {
    let mut window = on_psyops();
    window.ask(Action::Expand, node_id(&row(PSYOPS)));
    rest(&mut window);
    focus_on(&mut window, &row(TAPES));
    // A tool closes a branch above it, which takes its row away.
    window.ask(Action::Collapse, node_id(&row(SHARE)));
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&row(SHARE)));
    let current = window
        .app()
        .app
        .state()
        .tree(TreeId::Side)
        .map(|tree| tree.current());
    assert_eq!(current, Some(RowKey::Context(id(SHARE))));
}

#[test]
fn arrows_go_as_the_tree_view_idiom_says_and_so_do_the_letters() {
    let letters = ['h', 'j', 'k', 'l'].map(Key::Char);
    for [left, down, up, right] in [[Key::Left, Key::Down, Key::Up, Key::Right], letters] {
        let mut window = on_psyops();
        focus_on(&mut window, &row(PSYOPS));
        // Right on a closed row opens it, and again goes into it.
        press(&mut window, right);
        assert_eq!(reading(&window, PSYOPS).expanded, Some(true));
        assert_eq!(window.app().focus(), Some(&row(PSYOPS)));
        press(&mut window, right);
        assert_eq!(window.app().focus(), Some(&row(TAPES)));
        // Left on a closed row goes up, and on an open one closes it.
        press(&mut window, left);
        assert_eq!(window.app().focus(), Some(&row(PSYOPS)));
        press(&mut window, left);
        assert_eq!(reading(&window, PSYOPS).expanded, Some(false));
        assert_eq!(window.app().focus(), Some(&row(PSYOPS)));
        press(&mut window, Key::Home);
        assert_eq!(window.app().focus(), Some(&row(0)));
        press(&mut window, Key::End);
        assert_eq!(window.app().focus(), Some(&row(VIEWS)));
        press(&mut window, up);
        assert_eq!(window.app().focus(), Some(&row(TOUR)));
        press(&mut window, down);
        assert_eq!(window.app().focus(), Some(&row(VIEWS)));
    }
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
    rest(&mut window);
    assert_eq!(reading(&window, PSYOPS).expanded, Some(true));
    assert_eq!(standing(&window, TAPES), (4, (1, 1), Some(false)));
}

#[test]
fn choosing_a_context_moves_no_row_of_the_tree() {
    let mut window = on_psyops();
    let rows = [0, SHARE, PSYOPS, TOUR, VIEWS];
    let before = rows.map(|it| support::whole(&window, &row(it)));
    // From psyops to the root, whose actions are fewer, and back.
    focus_on(&mut window, &row(0));
    press(&mut window, Key::Enter);
    let after = rows.map(|it| support::whole(&window, &row(it)));
    assert_eq!(before, after);
}

#[test]
fn the_views_controls_scroll_into_view_at_390_at_the_largest_text() {
    use mikoshi_state::settings::{Setting, Settings, TextSize};
    let mut start = Start {
        location: Location::Context(id(PSYOPS)),
        is_wide: false,
        ..Start::in_zone(Zone::UTC)
    };
    let largest = TextSize::ALL.last().copied();
    let largest = largest.unwrap_or_else(|| panic!("no text sizes"));
    start.left.settings = Settings::default().with(Setting::TextSize(largest));
    let mut window = open(start, answer, 390.0);
    let height = 450.0;
    window.resize((390.0, height));
    rest(&mut window);
    let mut seen = Vec::new();
    for _ in 0..30 {
        window.tab(false);
        rest(&mut window);
        let Some(focus) = window.app().focus().cloned() else {
            continue;
        };
        if matches!(focus, Id::View(_)) {
            support::whole(&window, &focus);
            seen.push(focus);
        }
    }
    assert!(
        seen.len() > 1,
        "Tab reached too little of the view: {seen:?}"
    );
}

fn many_context(number: u32) -> Context {
    Context::new(ContextParts {
        id: id(number),
        parent: (number != 0).then(|| id(0)),
        name: Name::new(format!("c{number}")).unwrap_or_else(|it| panic!("{it:?}")),
        contents: Contents::Explicit,
        created: "2026-12-19T16:03:28Z"
            .parse()
            .unwrap_or_else(|it| panic!("{it:?}")),
    })
    .unwrap_or_else(|it| panic!("{it:?}"))
}

/// The root with `N` children, on one page.
fn answer_many<const N: u32>(request: &Request) -> Option<Answer> {
    match request {
        Request::Children(_, parent, _) => {
            let items = if *parent == ContextId::ROOT {
                (1..=N).map(|own| Ok(many_context(own))).collect()
            } else {
                Vec::new()
            };
            Some(Answer::Children(Ok(Page {
                items,
                size: 20,
                more: false,
                next: None,
                page: None,
                total: None,
            })))
        }
        Request::Path(_) => Some(Answer::Path(
            Ok(Path::try_from(vec![many_context(0)]).ok()?),
        )),
        other => answer(other),
    }
}

/// Frames until nothing is left to do, and the slowest of them.
fn frames_to_rest(window: &mut Shown) -> (usize, Duration) {
    let (mut frames, mut worst) = (0, Duration::ZERO);
    while window
        .wakes()
        .is_some_and(|time| time < Duration::from_secs(1))
        && frames < 20_000
    {
        let at = Instant::now();
        window.frame();
        worst = worst.max(at.elapsed());
        frames += 1;
    }
    (frames, worst)
}

/// How long each of `count` frames takes as the wheel scrolls the tree, sorted.
fn scroll(window: &mut Shown, count: usize) -> Vec<Duration> {
    window.point(Point::new(100.0, 400.0));
    window.frame();
    let mut frames: Vec<_> = (0..count)
        .map(|_| {
            window.wheel(Wheel {
                lines: 0.0,
                points: -7.0,
            });
            let at = Instant::now();
            window.frame();
            at.elapsed()
        })
        .collect();
    frames.sort();
    frames
}

#[test]
fn scrolling_a_tree_at_rest_tells_a_tool_where_its_rows_are_and_nothing_else() {
    let mut window = open(Start::in_zone(Zone::UTC), answer_many::<200>, 1280.0);
    rest(&mut window);
    let sent = |window: &Shown| window.told(|heard| heard.sent);
    let (nodes, before) = (window.told(|heard| heard.nodes.clone()), sent(&window));
    let frames = scroll(&mut window, 20).len();
    rest(&mut window);
    let (after, told) = (
        window.told(|heard| heard.nodes.clone()),
        sent(&window) - before,
    );
    let changed: Vec<_> = nodes
        .iter()
        .filter(|(id, node)| after.get(id).is_some_and(|now| now != *node))
        .map(|(_, node)| node.role)
        .collect();
    // Only the node that holds the rows, told where it now stands.
    assert_eq!(changed, [Role::Generic]);
    // That node and the few around it each frame, with the two fields that this backend tells of in each, and not the
    // tree's 200 rows again.
    assert!(
        told <= 5 * (frames + 1),
        "{told} nodes told in {frames} frames of scrolling"
    );
}

/// A measure of scale: a stress test (STANDARDS C10).
mod stress {
    use super::*;

    /// 0002's limit, on the path that ships: 5,000 rows open with a tool listening, no frame's work on the drawing thread over
    /// 16.7 ms. The work is the same each time and whatever else the machine does only adds to it, so its cost is the
    /// least of five openings. A measure, so it runs alone and in release:
    /// `mise run stress`.
    /// On 2026-12-22, on the development laptop: at rest after 155 frames in 104 ms, worst frame 7.8 ms, a first opening
    /// no slower than the next; scrolling median 0.15 ms, worst 0.20 ms. Before the tree was told only as it moves: 1.05 s, worst 11.2 ms; scrolling median 5.5 ms.
    #[test]
    #[ignore = "a measure, in release"]
    fn five_thousand_rows_open_with_a_tool_listening_within_a_frame() {
        let open = || {
            let began = Instant::now();
            let mut window = opening(
                Start::in_zone(Zone::UTC),
                answer_many::<5_000>,
                1280.0,
                themes(),
            );
            let (frames, worst) = frames_to_rest(&mut window);
            let opened = began.elapsed();
            let rows = window.told(|heard| heard.nodes.len());
            let moving = scroll(&mut window, 40);
            eprintln!(
                "5,000 rows: at rest after {frames} frames in {opened:?}, worst frame {worst:?}, {rows} nodes told; \
                 scrolling: median {:?}, worst {:?}",
                moving[20], moving[39]
            );
            (worst, moving[39])
        };
        let five: Vec<_> = (0..5).map(|_| open()).collect();
        let worst = five.iter().map(|it| it.0).min().unwrap();
        let moving = five.iter().map(|it| it.1).min().unwrap();
        let limit = native_contract::time_limit(Duration::from_micros(16_700));
        assert!(
            worst <= limit && moving <= limit,
            "{worst:?} opening, {moving:?} scrolling"
        );
    }
}

/// The chosen row is marked on the accent's tint, which is the palette's cyan, as the web client's app layer sets
/// over web-foundation's magenta; its box runs from its group's inset to the pane's edge, square, as the web's `.row`.
#[test]
fn the_chosen_row_is_on_the_palettes_cyan_from_the_panes_edge_to_the_other() {
    use native_components::tokens::{Choice, DEFAULT, Hue, Scheme, Step};
    use native_contract::Ink;
    use native_surface::Color;
    let window = on_psyops();
    let theme = window.app().app.theme().clone();
    let scheme = if theme.dark {
        Scheme::Dark
    } else {
        Scheme::Light
    };
    let choice = Choice {
        palette: DEFAULT,
        ..Choice::default()
    };
    let palette = themes().catalog().resolve(&choice, scheme).palette;
    let [r, g, b] = palette.hue(Hue::Cyan, Step::Tint).channels();
    assert_eq!(
        theme.accent.tint,
        Color::new(r, g, b),
        "the accent isn't cyan"
    );
    let at = support::whole(&window, &row(PSYOPS));
    let tinted: Vec<_> = window
        .screen()
        .into_iter()
        .filter_map(|out| match out.what {
            Ink::Fill(rect, color) if color == theme.accent.tint => Some(rect),
            _ => None,
        })
        .collect();
    // Psyops is at the third level, which its name alone is set in for. The pane's edge is its line's other side.
    let pane = support::whole(&window, &Id::Region(Region::Pane));
    let edge = pane.right - theme.width.thin;
    assert_eq!((at.left, at.right), (pane.left, edge));
    assert_eq!(
        tinted
            .iter()
            .map(|rect| (
                rect.left - at.left,
                rect.right - at.right,
                rect.top,
                rect.bottom
            ))
            .collect::<Vec<_>>(),
        [(0.0, 0.0, at.top, at.bottom)],
        "the tinted boxes against the row at {at:?}"
    );
}

thread_local! {
    /// Whether the second page of the root's children is held back.
    static HELD: Cell<bool> = const { Cell::new(false) };
}

/// Answers as [`answer`] does, but the root's children come a page at a time, the second only when it isn't
/// [held](HELD), and the list goes on after it, so that another "more" row follows it.
fn answer_in_pages(request: &Request) -> Option<Answer> {
    let Request::Children(_, parent, page) = request else {
        return answer(request);
    };
    if *parent != ContextId::ROOT {
        return answer(request);
    }
    let is_first = page.at == At::First;
    if !is_first && HELD.get() {
        return None;
    }
    let numbers: &[u32] = if is_first { &[SHARE, TOUR] } else { &[VIEWS] };
    Some(Answer::Children(Ok(Page {
        items: numbers.iter().map(|own| Ok(context(*own))).collect(),
        size: 2,
        more: true,
        next: Some(if is_first { "second" } else { "third" }.to_owned()),
        page: None,
        total: None,
    })))
}

/// A wide window on the root, whose children's second page is read from the "more" row and held back, with the focus
/// on that row; then `meanwhile`, and the page comes.
fn read_more_held(meanwhile: impl FnOnce(&mut Shown)) -> Shown {
    let start = Start {
        location: Location::Context(ContextId::ROOT),
        ..Start::in_zone(Zone::UTC)
    };
    let mut window = open(start, answer_in_pages, 1280.0);
    let more = Id::Pane(InPane::Row(RowKey::More(ContextId::ROOT, 2)));
    window.ask(Action::Focus, node_id(&more));
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&more));
    HELD.set(true);
    press(&mut window, Key::Enter);
    assert_eq!(window.app().focus(), Some(&more), "the page is read yet");
    meanwhile(&mut window);
    HELD.set(false);
    rest(&mut window);
    // The second page has come.
    support::whole(&window, &row(VIEWS));
    window
}

#[test]
fn a_page_of_rows_that_comes_late_leaves_the_focus_where_the_person_has_taken_it() {
    let search = Id::Header(InHeader::Search);
    let window = read_more_held(|window| {
        window.ask(Action::Focus, node_id(&search));
        rest(window);
        assert_eq!(window.app().focus(), Some(&search));
    });
    assert_eq!(window.app().focus(), Some(&search));
}

#[test]
fn a_page_of_rows_that_comes_on_the_more_row_takes_the_focus_to_its_first_row() {
    let window = read_more_held(|_| {});
    assert_eq!(window.app().focus(), Some(&row(VIEWS)));
    let current = window
        .app()
        .app
        .state()
        .tree(TreeId::Side)
        .map(|tree| tree.current());
    assert_eq!(current, Some(RowKey::Context(id(VIEWS))));
}

#[test]
fn the_pane_s_head_has_the_selected_path_over_one_row_of_what_can_be_done() {
    for (at, path, count) in [(PSYOPS, "share/psyops", 5), (0, "root", 2)] {
        let start = Start {
            location: Location::Context(id(at)),
            ..Start::in_zone(Zone::UTC)
        };
        let window = open(start, answer, 1280.0);
        let path_said = Id::Region(Region::Selected);
        let told = window.app().page().find(&path_said).map(|it| it.name);
        assert_eq!(told, Some(format!("Selected: {path}").into()));
        let head = support::whole(&window, &path_said);
        let actions = window.app().places();
        let actions: Vec<Rect> = actions
            .filter(|(id, ..)| matches!(id, Id::Pane(InPane::Begin(_))))
            .map(|(_, rect, _)| rect)
            .collect();
        assert_eq!(actions.len(), count, "at {path}");
        let tree = support::whole(&window, &row(0));
        for own in &actions {
            assert!((own.top - actions[0].top).abs() < 0.1, "{actions:?}");
            assert!(own.top >= head.bottom && own.bottom <= tree.top);
        }
    }
}

#[test]
fn the_tree_scrolls_to_the_context_that_a_location_opens_and_not_after_one_chosen_in_it() {
    let start = Start {
        location: Location::Context(id(VIEWS)),
        ..Start::in_zone(Zone::UTC)
    };
    let window = open(start, answer, 1280.0);
    let whole = support::whole(&window, &row(VIEWS));
    // Room for about two rows, from the first frame on.
    let low = whole.top - 60.0;
    let start = Start {
        location: Location::Context(id(VIEWS)),
        ..Start::in_zone(Zone::UTC)
    };
    let mut window = open_low(start, low);
    let own = support::whole(&window, &row(VIEWS));
    assert!(
        own.bottom <= low && (own.height() - whole.height()).abs() < 0.5,
        "{own:?}"
    );
    assert!(support::is_away(&window, &row(0)), "root is still in view");
    // What a person then does in the tree moves nothing.
    let tour = support::extent(&window, &row(TOUR));
    window.click(support::shows(&window, &row(TOUR)).center());
    rest(&mut window);
    assert_eq!(window.app().app.state().selected(), id(TOUR));
    assert_eq!(support::extent(&window, &row(TOUR)), tour);
}

/// Another context is chosen from outside of the tree in the very frame in which the focus goes to one of its rows, by a key
/// or by a tool, from another row or from outside. Both don't fit, and the one with the keyboard shows. It stays so.
#[test]
fn a_row_that_the_focus_goes_to_shows_though_another_context_is_chosen_in_that_frame() {
    type Go = fn(&mut Shown);
    let to_views: Go = |window| window.key(Key::End, Modifiers::NONE, true);
    let by_tool: Go = |window| window.ask(Action::Focus, node_id(&row(VIEWS)));
    let cases = [
        ("a key", true, to_views),
        ("a tool, from outside", false, by_tool),
    ];
    let start = |number| Start {
        location: Location::Context(id(number)),
        ..Start::in_zone(Zone::UTC)
    };
    let window = open(start(VIEWS), answer, 1280.0);
    let low = support::whole(&window, &row(VIEWS)).top - 60.0;
    for (what, is_inside, go) in cases {
        let mut window = open_low(start(TOUR), low);
        if is_inside {
            focus_on(&mut window, &row(TOUR));
        }
        let is_there = matches!(window.app().focus(), Some(Id::Pane(InPane::Row(_))));
        assert_eq!(is_there, is_inside, "{what}");
        let to = Location::Context(id(0));
        window.app_mut().app.ask(Command::Open(to));
        go(&mut window);
        window.frame();
        for _ in 0..3 {
            assert_eq!(window.app().app.state().selected(), id(0), "{what}");
            assert_eq!(window.app().focus(), Some(&row(VIEWS)), "{what}");
            assert!(window.app().whole(&row(VIEWS)).is_some(), "{what}");
            assert!(support::is_away(&window, &row(0)), "{what}: both fit");
            window.frame();
        }
        // Without it the one that is chosen comes into view.
        window
            .app_mut()
            .app
            .ask(Command::Open(Location::Context(id(SHARE))));
        rest(&mut window);
        support::whole(&window, &row(SHARE));
    }
}

/// A window this high from its first frame on.
fn open_low(start: Start, height: f32) -> Shown {
    open_at(start, answer as Answers, (1280.0, height))
}

/// [`answer`], with each context made anew by this.
fn answer_as(request: &Request, make: impl Fn(ContextParts) -> ContextParts) -> Option<Answer> {
    let make = |it: Context| {
        let parts = ContextParts {
            id: it.id(),
            parent: it.parent(),
            name: it.name().clone(),
            contents: it.contents().clone(),
            created: it.created(),
        };
        Context::new(make(parts)).unwrap_or_else(|it| panic!("{it:?}"))
    };
    match answer(request)? {
        Answer::Children(Ok(mut page)) => {
            page.items = page.items.into_iter().map(|it| it.map(&make)).collect();
            Some(Answer::Children(Ok(page)))
        }
        Answer::Path(Ok(path)) => {
            let own: Vec<Context> = path.contexts().iter().cloned().map(make).collect();
            Some(Answer::Path(Ok(Path::try_from(own).ok()?)))
        }
        other => Some(other),
    }
}

/// [`answer`], where tour is a query's.
fn answer_with_a_query(request: &Request) -> Option<Answer> {
    answer_as(request, |mut it| {
        if it.id == id(TOUR) {
            it.contents = Contents::Query(None);
        }
        it
    })
}

const HARBOR: &str = "The harbor and the border";
const SCANS: &str = "Scans";

/// The same, where paths are longer than the pane is wide: by many names, whose last is short; and by one long name.
fn answer_with_long_paths(request: &Request) -> Option<Answer> {
    answer_as(request, |mut it| {
        let name = match number(it.id) {
            SHARE => "Agreements with carriers",
            PSYOPS => HARBOR,
            TAPES => SCANS,
            VIEWS => "Lagervereinbarungen-und-Zusatzvereinbarungen-f\u{fc}r-Gefahrgut-im-Nordhafen",
            TOUR => {
                it.contents = Contents::Query(None);
                return it;
            }
            _ => return it,
        };
        it.name = Name::new(name).unwrap_or_else(|it| panic!("{it:?}"));
        it
    })
}

/// Each click in the tree is for the row that a person sees there (N15), so what the head over it says of the chosen
/// context takes no other height, as with a path of many names, one long name, a query's context, or the root, which has
/// fewer actions. Nor does its row, whose name is wider then.
#[test]
fn whatever_is_chosen_the_rows_of_the_tree_keep_their_places() {
    use mikoshi_state::settings::TextSize;
    let all = [0, SHARE, PSYOPS, TAPES, TOUR, VIEWS];
    let deep = Location::Context(id(TAPES));
    // So high that no row is ever scrolled away.
    for (size, text) in [
        ((1280.0, 2400.0), TextSize::default()),
        ((900.0, 2400.0), TextSize::Largest),
        ((390.0, 2400.0), TextSize::default()),
        ((390.0, 2400.0), TextSize::Largest),
        // As a window of 1280 zoomed to 400 %.
        ((320.0, 2400.0), TextSize::Largest),
        ((200.0, 2400.0), TextSize::Largest),
    ] {
        let start = support::start(deep.clone(), text);
        let mut window = open_at(start, answer_with_long_paths as Answers, size);
        // A narrow window has the tree in a drawer, which closes as a context is chosen.
        let show = |window: &mut Shown| {
            let contexts = Id::Header(InHeader::Contexts);
            if window.app().extent(&row(0)).is_none() {
                window.ask(Action::Click, node_id(&contexts));
                rest(window);
            }
        };
        show(&mut window);
        let places = |window: &Shown| all.map(|it| support::extent(window, &row(it)));
        let before = places(&window);
        for number in all {
            let case = format!("{number} at {size:?}, {text:?}");
            // At its end: in the narrowest one its marker, which opens it, is under its middle.
            let own = support::shows(&window, &row(number));
            let at = Point::new(own.right - 8.0, own.center().y);
            window.point(at);
            for is_down in [true, false] {
                window.button(at, false, is_down);
                window.frame();
                // In the click's own frames, too, where the drawer hasn't closed by it.
                if window.app().extent(&row(0)).is_some() {
                    assert_eq!(places(&window), before, "{case}, as it is pressed");
                }
            }
            rest(&mut window);
            assert_eq!(window.app().app.state().selected(), id(number), "{case}");
            show(&mut window);
            assert_eq!(places(&window), before, "{case}");
        }
    }
}

/// The path over the tree gives up its beginning: its end is what is chosen. A tool is told all of it, and a person by
/// resting on it.
#[test]
fn a_path_too_long_for_the_pane_keeps_the_chosen_context_s_own_name() {
    let told = format!("Selected: Agreements with carriers/{HARBOR}/{SCANS}");
    let at = |number| Start {
        location: Location::Context(id(number)),
        ..Start::in_zone(Zone::UTC)
    };
    let mut window = open(at(TAPES), answer_with_long_paths, 1280.0);
    let head = Id::Region(Region::Selected);
    let place = support::whole(&window, &head);
    let shown = |window: &Shown| {
        let mut texts = support::texts(window);
        let text = texts.find(|it| it.rect.top == place.top && it.rect.left == place.left);
        text.unwrap_or_else(|| panic!("no path")).text.clone()
    };
    assert_eq!(shown(&window), format!("\u{2026}/{HARBOR}/{SCANS}"));
    let name = window.app().page().find(&head).map(|it| it.name);
    assert_eq!(name, Some(told.as_str().into()));
    window.point(place.center());
    rest(&mut window);
    assert!(support::says(&window, &told), "its hint has all of it");
    // One name that is longer still gives up its end, and its row has all of it.
    let window = open(at(VIEWS), answer_with_long_paths, 1280.0);
    let shown = shown(&window);
    assert!(
        shown.starts_with("Lagervereinbarungen-und") && shown.ends_with('\u{2026}'),
        "{shown}"
    );
}

#[test]
fn a_query_context_says_so_doesn_t_open_and_offers_no_context_under_it() {
    let start = Start {
        location: Location::Context(id(TOUR)),
        ..Start::in_zone(Zone::UTC)
    };
    let mut window = open(start, answer_with_a_query, 1280.0);
    assert_eq!(standing(&window, TOUR), (2, (2, 3), None));
    let create = Id::Pane(InPane::Begin(Task::CreateContext));
    let why = window.app().page().find(&create).and_then(|it| it.refused);
    let why = why.unwrap_or_else(|| panic!("New context is offered"));
    assert_eq!(why, "A query context holds no other contexts.");
    assert!(support::says(&window, "Query"), "its kind doesn't show");
    // Every row is a context, so none has an icon, and this one has no arrow either.
    let row = Id::Pane(InPane::Row(RowKey::Context(id(TOUR))));
    assert_eq!(support::icons_in(&window, &row), 0);
    // Its hint says why, as that of anything else that can't be used now.
    let place = support::whole(&window, &create);
    window.point(place.center());
    rest(&mut window);
    assert!(support::says(&window, &why), "the pane doesn't say {why:?}");
    window.point(Point::new(1.0, 1.0));
    rest(&mut window);
    assert!(!support::says(&window, &why));
    // The keyboard goes there too, though it can't be used, and is told why.
    support::tab_to(&mut window, &create);
    assert!(support::says(&window, &why), "the keyboard isn't told");
}

/// What a pointer pressed is where the person looks. So a row that the tree's frame cuts, or that has little room to its edge,
/// stays under the pointer as it is chosen: a second click there is for the same row, and one beside it for its neighbor.
/// The keyboard brings the same row into view.
#[test]
fn a_click_on_a_row_that_the_frame_cuts_scrolls_nothing() {
    let start = || Start {
        location: Location::Context(id(PSYOPS)),
        ..Start::in_zone(Zone::UTC)
    };
    let all = [0, SHARE, PSYOPS, TOUR, VIEWS];
    let window = open(start(), answer, 1280.0);
    let first = support::whole(&window, &row(0));
    let high = first.height();
    // How much of the row at the frame's edge shows: all of it, with less room to the edge than the keyboard keeps, down to a
    // few pixels.
    for shows in [high + 10.0, high, high - 1.0, high / 2.0, 6.0] {
        for number in [SHARE, TOUR] {
            let is_last = number == TOUR;
            let case = format!("{shows} pixels of {number}");
            // The frame ends where it is to cut tour, or a row lower than it begins to cut share, which the wheel goes to.
            let own = support::whole(&window, &row(number));
            let height = if is_last {
                own.top + shows
            } else {
                first.top + 3.0 * high
            };
            let mut window = open_low(start(), height);
            window.point(first.center());
            window.frame();
            let turn = |window: &mut Shown, by: f32| {
                window.wheel(Wheel {
                    points: by,
                    ..Wheel::default()
                });
                rest(window);
            };
            turn(&mut window, 10_000.0);
            if !is_last {
                turn(&mut window, shows - 2.0 * high);
            }
            let place = |window: &Shown| all.map(|it| window.app().extent(&row(it)));
            let shown = support::shows(&window, &row(number));
            assert!(
                (shown.height() - shows.min(high)).abs() < 1.0,
                "{case}: {shown:?}"
            );
            let before = place(&window);
            window.point(shown.center());
            for _ in 0..2 {
                for is_down in [true, false] {
                    window.button(shown.center(), false, is_down);
                    window.frame();
                    assert_eq!(place(&window), before, "{case}, as it is pressed");
                }
                rest(&mut window);
                assert_eq!(window.app().app.state().selected(), id(number), "{case}");
                assert_eq!(place(&window), before, "{case}");
            }
            // An arrow away and back brings it into view, with room around it.
            let (away, back) = if is_last {
                (Key::Up, Key::Down)
            } else {
                (Key::Down, Key::Up)
            };
            press(&mut window, away);
            press(&mut window, back);
            assert_eq!(window.app().focus(), Some(&row(number)), "{case}");
            support::whole(&window, &row(number));
            assert_ne!(place(&window), before, "{case}: the keyboard moves it");
        }
    }
}
