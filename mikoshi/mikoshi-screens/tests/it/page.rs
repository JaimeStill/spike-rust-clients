//! The page around the tree as a tool and a person meet it: the window named, the main region named by the view it
//! shows, and an open dialog modal by the idiom (WAI-ARIA's `aria-modal`, HTML's `inert` beneath it): the only thing a
//! tool reads, drawn over the dimmed page at every width, as the web client draws it.

use crate::support::reader::{Reading, read};
use crate::support::{Bare, open, silent};
use mikoshi_domain::time::Zone;
use mikoshi_screens::Screen;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::state::Start;
use native_headless::Window;
use native_toolkit::contract::Driver;
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{ROOT, node_id};

fn reading(window: &Window<Screen<Bare>>, id: &Id) -> Reading {
    let reading = window.told(|heard| read(heard, node_id(id)));
    reading.unwrap_or_else(|| panic!("{id:?} isn't in the tree a tool reads"))
}

fn press(window: &mut Window<Screen<Bare>>, key: Key) {
    window.press(key, Modifiers::NONE);
    window.frame();
    window.rest();
}

#[test]
fn the_window_is_named_and_the_main_region_by_the_view_it_shows() {
    let window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    let frame = window.told(|heard| read(heard, ROOT));
    let frame = frame.unwrap_or_else(|| panic!("no window"));
    assert_eq!((frame.role, frame.name.as_str()), (Role::Window, "Mikoshi"));
    let main = reading(&window, &Id::Region(Region::View));
    assert_eq!((main.role, main.name.as_str()), (Role::Main, "Context"));
}

#[test]
fn an_open_dialog_is_all_a_tool_reads_until_it_closes() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    press(&mut window, Key::Char('s'));
    let dialog = reading(&window, &Id::Region(Region::Dialog));
    assert!(dialog.is_shown && dialog.is_modal, "{dialog:?}");
    for beneath in [Region::Header, Region::Pane, Region::View] {
        let read = reading(&window, &Id::Region(beneath));
        assert!(!read.is_shown, "{beneath:?} is read beside the dialog");
    }
    press(&mut window, Key::Escape);
    for beneath in [Region::Header, Region::Pane, Region::View] {
        assert!(
            reading(&window, &Id::Region(beneath)).is_shown,
            "{beneath:?}"
        );
    }
}

/// As the web client draws it: the dialog over the dimmed page, which is still drawn, and still reached by neither a
/// tool nor a key.
#[test]
fn a_narrow_window_draws_an_open_dialog_over_the_page_which_nothing_reaches() {
    let start = Start {
        is_wide: false,
        ..Start::in_zone(Zone::UTC)
    };
    let mut window = open(start, silent, 390.0);
    let is_page = |id: &Id| matches!(id, Id::Header(_) | Id::View(_));
    press(&mut window, Key::Char('s'));
    let drawn: Vec<_> = window.app().places().map(|(id, ..)| id.clone()).collect();
    assert!(
        drawn.iter().any(|id| matches!(id, Id::Dialog(_))),
        "{drawn:?}"
    );
    assert!(
        drawn.iter().any(is_page),
        "the page isn't drawn under the dialog: {drawn:?}"
    );
    for beneath in [Region::Header, Region::View] {
        let read = reading(&window, &Id::Region(beneath));
        assert!(!read.is_shown, "{beneath:?} is read beside the dialog");
    }
    for _ in 0..30 {
        window.tab(false);
        window.frame();
        let focus = window.app().focus().cloned();
        assert!(
            matches!(focus, Some(Id::Dialog(_))),
            "Tab left the dialog for {focus:?}"
        );
    }
}
