//! Framework-neutral client services for native apps over an HTTP service.
//!
//! The crate knows no UI framework and no particular service. A [`client::Client`] sends requests to
//! one base URL, and [`page`] and [`events`] read what comes back in parts. [`gather`] runs several
//! requests at once, up to a limit. Everything that can go wrong is one [`error::Error`], a service's own refusal among them as a [`problem::Problem`].
//! [`escape`] writes text into a URL as the client does.
//!
//! The futures here run on a [`runtime::Runtime`], which the composition root makes and owns.
//! Dropping a future, a stream, or a [`runtime::Task`] cancels its request and closes its connection.
//!
//! The async runtime and the HTTP library are private to `runtime` and `transport`, and no type of
//! theirs is public. `serde`'s traits are: they are how a caller's types cross this interface, so
//! replacing them would change every type a caller reads or writes.

pub mod client;
pub mod error;
pub mod escape;
pub mod events;
pub mod gather;
pub mod page;
pub mod problem;
pub mod runtime;
mod transport;
