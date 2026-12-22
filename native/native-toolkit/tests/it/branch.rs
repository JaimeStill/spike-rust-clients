//! A row of a tree, as an accessibility tool is told of it.

use native_toolkit::accesskit::Role as Access;
use native_toolkit::{Branch, Control};

#[test]
fn a_row_s_place_among_its_siblings_is_told_from_0_as_accesskit_counts_it() {
    let mut row = Control::<()>::inert("second", Access::TreeItem);
    row.branch = Some(Branch {
        level: 2,
        position: 2,
        siblings: 3,
        is_open: None,
        is_chosen: false,
    });
    // Its adapters add the 1 that ARIA's aria-posinset counts from.
    assert_eq!(row.node().position_in_set(), Some(1));
}
