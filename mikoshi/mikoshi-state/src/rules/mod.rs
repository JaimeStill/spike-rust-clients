//! Tool rules as their dialog shows them: those that hold in a context, what became of them since it opened, and one while
//! a person writes it.
//!
//! What a rule is about and what it does is one [`RuleBody`], of a rule there is as of one to add. Whether two are the same,
//! [how one is said](RuleWords), and [which decides](decide) all go by that. A change of the rules whose answer was lost
//! is [`Doubts`](crate::doubt::Doubts)' alone.

mod body;
mod decide;
mod draft;
mod news;
mod ruled;
mod words;

pub use body::RuleBody;
pub use decide::{Call, Standing, decide};
pub(crate) use draft::Missing;
pub use draft::RuleDraft;
pub use news::{RuleNews, RuleRow};
pub use ruled::{Outdone, RuleGroup, Ruled};
pub use words::{RuleWords, by_default, in_full};
