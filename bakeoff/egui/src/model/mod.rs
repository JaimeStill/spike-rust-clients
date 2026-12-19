//! State and fixture data, free of any UI framework.

pub mod contexts;
pub mod documents;
pub mod markdown;
pub mod screen;
pub mod stats;
pub mod stream;

/// What every region says on the `error` screen.
pub const REFUSAL: &str = "You can't read this context. Ask its owner for access.";

/// The answer every screen shows.
pub const ANSWER: &str = include_str!("../../../fixture/answer.md");
