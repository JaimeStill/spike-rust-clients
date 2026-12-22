//! A row of a tree, as an accessibility tool is told of it.

use native_toolkit::controls::aria::{Action, Role};
use native_toolkit::{Branch, Control};

fn row(is_open: Option<bool>) -> Control<()> {
    let mut row = Control::<()>::inert("second", Role::TreeItem);
    row.branch = Some(Branch {
        level: 2,
        position: 2,
        siblings: 3,
        is_open,
        is_chosen: true,
    });
    row
}

#[test]
fn a_row_s_level_place_and_set_are_its_aria_level_posinset_and_setsize_counted_from_1() {
    let node = row(None).node();
    assert_eq!(node.role, Role::TreeItem);
    assert_eq!(node.level, Some(2));
    assert_eq!(node.position, Some(2));
    assert_eq!(node.size, Some(3));
    assert_eq!(node.selected, Some(true));
    // A row with nothing to open says nothing of being open.
    assert_eq!(node.expanded, None);
    assert!(!node.actions.contains(&Action::Expand));
}

#[test]
fn a_row_that_opens_says_whether_it_is_open_and_offers_the_other() {
    let closed = row(Some(false)).node();
    assert_eq!(closed.expanded, Some(false));
    assert!(closed.actions.contains(&Action::Expand));
    assert!(!closed.actions.contains(&Action::Collapse));
    let open = row(Some(true)).node();
    assert_eq!(open.expanded, Some(true));
    assert!(open.actions.contains(&Action::Collapse));
    assert!(!open.actions.contains(&Action::Expand));
}
