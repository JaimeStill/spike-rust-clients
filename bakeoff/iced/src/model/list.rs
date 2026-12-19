//! Moving a selection through rows by key.

/// A key that moves a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// One row up.
    Up,
    /// One row down.
    Down,
    /// The first row.
    Home,
    /// The last row.
    End,
    /// A view's height up.
    PageUp,
    /// A view's height down.
    PageDown,
}

/// The row a key leads to, stopping at both ends.
pub fn moved(selected: Option<usize>, key: Move, count: usize, page: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let Some(at) = selected else {
        return Some(if key == Move::End { last } else { 0 });
    };
    Some(match key {
        Move::Up => at.saturating_sub(1),
        Move::Down => (at + 1).min(last),
        Move::Home => 0,
        Move::End => last,
        Move::PageUp => at.saturating_sub(page),
        Move::PageDown => (at + page).min(last),
    })
}
