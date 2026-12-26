//! What stays of a thing that couldn't be read again: the one place that says so for whatever a view shows.

use mikoshi_domain::error::Error;

use crate::kit::load::Load;

impl<T> Load<T, Error> {
    /// Takes the answer to a read of what may show already. What was read before shows on, as old, where
    /// [another try may succeed](Error::is_transient): the service is away, and nothing is known against it. Where it refuses or
    /// has it no more, the person may not see it, and it is let go of with all that can be done with it.
    ///
    /// What is offered as a fact isn't kept so, such as [what an approval for always adds](crate::always): nothing beside it
    /// would say that it is old. Nor is the answer to another question than the one that is asked now.
    pub(crate) fn settle_again(&mut self, answer: Result<T, Error>) {
        self.settle_or_keep(answer, Error::is_transient);
    }
}
