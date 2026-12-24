//! The controls of a long list, each asked for only when it's needed.

use crate::Control;

/// Many controls in a list, each asked for only when it's needed.
pub trait Many<I, C> {
    /// How many there are.
    fn count(&self) -> usize;
    /// The name of one, by its place.
    fn id(&self, index: usize) -> I;
    /// Its place, if it's one of them.
    fn index(&self, id: &I) -> Option<usize>;
    /// What it is.
    fn control(&self, index: usize) -> Control<C>;
    /// Changes whenever one of them may have.
    fn version(&self) -> u64;
    /// The only one where Tab stops, or `None` where it stops at each.
    fn stop(&self) -> Option<usize>;
    /// Whether one is there to be read and not used, such as a line of text between buttons: Tab passes it by, and the
    /// focus can't go there. Only a list where Tab stops at each has such.
    fn is_passed(&self, _: usize) -> bool {
        false
    }
    /// Whether they are the rows of a tree, in order, each with its [`Branch`](crate::Branch): a tool is then told each row's
    /// children in a group inside it, as WAI-ARIA's tree view has them, so that it reads a row's set from there.
    fn nests(&self) -> bool {
        false
    }
}

/// The places of those in a list that Tab stops at, where it stops at more than one.
pub(crate) fn stops_of<I, C>(many: &dyn Many<I, C>) -> impl DoubleEndedIterator<Item = usize> {
    (0..many.count()).filter(|index| !many.is_passed(*index))
}
