//! The focus as a person meets it, with the toolkit its one owner, as the DOM is on the web: Tab goes through the
//! page in its order and comes round, and a dialog opens on its first control and gives the focus back to what had it
//! as it closes, as HTML's modal dialog does.

use crate::support;
use crate::support::{Shown, open, press, rest, silent, tab_to};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::Command;
use mikoshi_state::focus::{Focus, InDialog, InHeader, InView};
use mikoshi_state::location::Location;
use mikoshi_state::state::Start;
use native_contract::Driver;
use native_frame::App as _;
use native_interface::Key;

fn tab(window: &mut Shown, back: bool) {
    window.tab(back);
    rest(window);
}

/// The screen's name of one of the state's controls, for those that aren't notices.
fn named(focus: Focus) -> Option<Id> {
    Some(match focus {
        Focus::Header(control) => Id::Header(control),
        Focus::Area(area) => Id::Area(area),
        Focus::Pane(control) => Id::Pane(control),
        Focus::View(control) => Id::View(control),
        Focus::Details(control) => Id::Details(control),
        Focus::Dialog(control) => Id::Dialog(control),
        Focus::Chat(_) | Focus::Notices(_) | Focus::Elsewhere => return None,
    })
}

#[test]
fn tab_goes_through_the_page_in_the_states_order_and_comes_round() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let stops: Vec<Id> = window
            .app()
            .app
            .state()
            .stops()
            .into_iter()
            .filter_map(named)
            .collect();
        // Those that there is no room for are in a menu, which stands where they would.
        let (shown, _) = support::actions(&window);
        let is_hidden = |id: &Id| matches!(id, Id::View(InView::Begin(_))) && !shown.contains(id);
        let at = stops.iter().position(is_hidden);
        let mut stops = stops;
        stops.retain(|id| !is_hidden(id));
        // The header has a menu of its own, at its end, and the search may be a button there.
        let page = window.app().page();
        let ends = stops.iter().rposition(|id| matches!(id, Id::Header(_)));
        let ends = ends.unwrap_or_else(|| panic!("no header")) + 1;
        let menu = page.find(&Id::HeaderMenu).map(|_| Id::HeaderMenu);
        let at = at.map(|at| at + menu.iter().len());
        stops.splice(ends..ends, menu);
        for id in &mut stops {
            if *id == Id::Header(InHeader::Search) && page.find(id).is_none() {
                *id = Id::ShowSearch;
            }
        }
        let is_folded = |id: &Id| matches!(id, Id::Header(_)) && page.find(id).is_none();
        let folded = stops.iter().filter(|id| is_folded(id)).count();
        let at = at.map(|at| at - folded);
        stops.retain(|id| !is_folded(id));
        drop(page);
        if let Some(at) = at {
            stops.insert(at, Id::More);
        }
        assert!(stops.len() > 3, "at {width}: {stops:?}");
        // The first Tab comes to the first of them, where the focus is as the window opens.
        tab(&mut window, false);
        assert_eq!(window.app().focus(), Some(&stops[0]), "at {width}");
        let mut seen = vec![stops[0].clone()];
        for _ in 1..stops.len() {
            tab(&mut window, false);
            seen.push(
                window
                    .app()
                    .focus()
                    .cloned()
                    .unwrap_or_else(|| panic!("nowhere")),
            );
        }
        assert_eq!(seen, stops, "at {width}");
        tab(&mut window, false);
        assert_eq!(
            window.app().focus(),
            Some(&stops[0]),
            "at {width}: it comes round"
        );
        tab(&mut window, true);
        assert_eq!(window.app().focus(), stops.last(), "at {width}: and back");
    }
}

#[test]
fn a_dialog_opens_on_its_first_control_and_gives_the_focus_back_to_what_had_it() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    let settings = Id::Header(InHeader::Settings);
    let palette = Id::Dialog(InDialog::Palette);
    // From its button.
    tab_to(&mut window, &settings);
    press(&mut window, Key::Enter);
    assert_eq!(
        window.app().focus(),
        Some(&palette),
        "it opens on its first choice"
    );
    press(&mut window, Key::Escape);
    assert!(window.app().app.state().dialog().is_none());
    assert_eq!(window.app().focus(), Some(&settings), "back to its button");
    // From its key, elsewhere: back to where the focus was, as the web's dialog gives it.
    let help = Id::Header(InHeader::Help);
    tab_to(&mut window, &help);
    press(&mut window, Key::Char('s'));
    assert_eq!(window.app().focus(), Some(&palette));
    press(&mut window, Key::Escape);
    assert_eq!(window.app().focus(), Some(&help), "back to where it was");
    // A dialog with nothing to choose yet opens on its heading, which shows that to who opened it by a key, not by a pointer.
    let heading = Id::Dialog(InDialog::Top);
    window.click(support::whole(&window, &help).center());
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&heading));
    assert!(!support::has_ring(&window, &heading), "by a pointer");
    press(&mut window, Key::Escape);
    assert_eq!(window.app().focus(), Some(&help));
    press(&mut window, Key::Char('?'));
    assert_eq!(window.app().focus(), Some(&heading));
    assert!(support::has_ring(&window, &heading), "by a key");
    // What it covers can't have the focus, whoever asks: a tool, here.
    let search = native_interface::node_id(&Id::Header(InHeader::Search));
    window.ask(native_interface::aria::Action::Focus, search);
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Top)));
    press(&mut window, Key::Escape);
    assert_eq!(window.app().focus(), Some(&help));
}

/// The pane is closed with the focus in it, on a row or on another control: it goes to the button that closed it, as on
/// the web.
#[test]
fn the_pane_that_closes_gives_its_focus_to_the_button_that_closed_it() {
    let contexts = Id::Header(InHeader::Contexts);
    let in_pane = |id: &Id| matches!(id, Id::Pane(_) | Id::Region(Region::Contexts));
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    tab_to(&mut window, &contexts);
    let mut seen = 0;
    for ahead in 1..40 {
        tab_to(&mut window, &contexts);
        for _ in 0..ahead {
            tab(&mut window, false);
        }
        let Some(from) = window.app().focus().cloned() else {
            continue;
        };
        if !in_pane(&from) {
            if seen > 0 {
                // Past the pane.
                break;
            }
            continue;
        }
        press(&mut window, Key::Char('c'));
        assert_eq!(window.app().focus(), Some(&contexts), "from {from:?}");
        press(&mut window, Key::Char('c'));
        seen += 1;
    }
    assert_eq!(seen, 1, "the tree is its one stop");
}

#[test]
fn a_new_view_has_new_controls_and_the_focus_in_the_old_one_goes_to_its_heading() {
    let start = Start {
        location: Location::Sessions(ContextId::ROOT),
        ..Start::in_zone(Zone::UTC)
    };
    let mut window = open(start, silent, 1280.0);
    let composer = Id::View(InView::Message);
    window.ask(
        native_interface::aria::Action::Focus,
        native_interface::node_id(&composer),
    );
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&composer));
    // Opened anew, the view mounts anew, as the web's outlet does: its composer is another one, though it has the same
    // name, as when the first message of a new chat opens its session (proposal 27 in docs/interface.md).
    window
        .app_mut()
        .app
        .ask(Command::Open(Location::Sessions(ContextId::ROOT)));
    rest(&mut window);
    assert!(
        window
            .app()
            .app
            .state()
            .order()
            .contains(&Focus::View(InView::Message))
    );
    assert_eq!(window.app().focus(), Some(&Id::View(InView::Top)));
}
