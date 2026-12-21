//! The settings as a person uses them: each group a radio group by the idiom (WAI-ARIA APG), with the focus on its
//! checked option, which a tool reads with the group's name; arrows that wrap; and Tab from group to group.

mod support;

use mikoshi_screens::Screen;
use mikoshi_screens::screen::Id;
use mikoshi_state::focus::InDialog;
use mikoshi_state::state::Start;
use native_own::Window;
use native_toolkit::accesskit::{Node, Role, Toggled};
use native_toolkit::contract::Driver;
use native_toolkit::router::{Key, Modifiers};
use support::{Bare, open, silent};

/// The node a tool is told has the focus, and the group it is in, by name.
fn heard_focus(window: &Window<Screen<Bare>>) -> (Node, Option<String>) {
    window.told(|heard| {
        let focus = heard.focus.unwrap_or_else(|| panic!("no focus told"));
        let node = heard.nodes.get(&focus).cloned();
        let node = node.unwrap_or_else(|| panic!("the focus is on a node not in the tree"));
        let mut groups = heard.nodes.values();
        let group = groups.find(|it| it.children().contains(&focus));
        let group = group.filter(|it| it.role() == Role::RadioGroup);
        (node, group.and_then(|it| it.label().map(str::to_owned)))
    })
}

/// The checked option a tool is told has the focus: its name, its group's, and its place in the group.
fn checked_focus(window: &Window<Screen<Bare>>) -> (String, String, usize, usize) {
    let (node, group) = heard_focus(window);
    assert_eq!(node.role(), Role::RadioButton, "{node:?}");
    assert_eq!(node.toggled(), Some(Toggled::True), "{node:?}");
    let place = (node.position_in_set(), node.size_of_set());
    let (Some(at), Some(of)) = place else {
        panic!("{node:?} doesn't say where it stands in its group");
    };
    (
        node.label().unwrap_or_default().to_owned(),
        group.unwrap_or_else(|| panic!("{node:?} is in no radio group")),
        at,
        of,
    )
}

fn press(window: &mut Window<Screen<Bare>>, key: Key) {
    window.press(key, Modifiers::NONE);
    window.frame();
    window.rest();
}

#[test]
fn a_group_is_heard_by_its_checked_option_and_its_arrows_wrap() {
    let mut window = open(Start::default(), silent, 1280.0);
    press(&mut window, Key::Char('s'));
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Palette)));
    let (name, group, at, of) = checked_focus(&window);
    assert_eq!(
        (name.as_str(), group.as_str(), at),
        ("zen (default)", "Palette", 1)
    );
    // Before the first comes the last, and after the last the first.
    press(&mut window, Key::Left);
    let (last, _, at, _) = checked_focus(&window);
    assert_eq!(at, of, "{last}");
    press(&mut window, Key::Right);
    assert_eq!(checked_focus(&window).0, "zen (default)");
    press(&mut window, Key::Up);
    assert_eq!(checked_focus(&window).0, last);
    press(&mut window, Key::Down);
    assert_eq!(checked_focus(&window).0, "zen (default)");
    // Tab goes on to the next group, heard by its checked option.
    window.tab(false);
    window.frame();
    window.rest();
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Scheme)));
    let (name, group, ..) = checked_focus(&window);
    assert_eq!((name.as_str(), group.as_str()), ("System", "Scheme"));
}

#[test]
fn zen_is_offered_once_as_the_default() {
    let mut window = open(Start::default(), silent, 1280.0);
    press(&mut window, Key::Char('s'));
    let options = window.told(|heard| {
        let mut nodes = heard.nodes.values();
        let palette =
            nodes.find(|it| it.role() == Role::RadioGroup && it.label() == Some("Palette"));
        let palette = palette.unwrap_or_else(|| panic!("no palette group"));
        let options = palette
            .children()
            .iter()
            .filter_map(|id| heard.nodes.get(id));
        let labels = options.filter_map(|it| it.label().map(str::to_owned));
        labels.collect::<Vec<_>>()
    });
    let zen: Vec<_> = options
        .iter()
        .filter(|it| it.to_lowercase().contains("zen") || it.starts_with("Default"))
        .collect();
    assert_eq!(zen, ["zen (default)"], "{options:?}");
}
