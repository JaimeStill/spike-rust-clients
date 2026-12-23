//! A native client's requests and answers as plain data, with no transport.
//!
//! # Purpose
//!
//! What a client of an HTTP service says and hears, apart from how it is carried: the sans-I/O half of the
//! client, as `quinn-proto` is to `quinn` and the `http` crate to hyper. It sits in layer 1 (`docs/layers.md`):
//! no input or output, so it builds for WebAssembly, and a transport other than `native-http`'s can stand on it.
//!
//! - [`request`]: a whole [`request::Request`], made by one operation for each thing that is asked, a resumable
//!   upload's among them; where it goes, whether a client may send it, what makes a write safe to send again
//!   ([`request::Write`]: an `Idempotency-Key` and an `If-Match`), and what a success is read as.
//! - [`error`] and [`problem`]: everything that can go wrong, a service's RFC 9457 refusal among it.
//! - [`page`]: which page of a list to read, and the page that comes back.
//! - [`events`]: server-sent events parsed as their bytes arrive, and how a broken stream is taken up again.
//! - [`content`]: what something is shown as; [`escape`]: text in a URL.
//!
//! # Owns, derives, keeps
//!
//! Owns nothing between calls and keeps nothing: every value is the caller's. It derives a request's target from
//! a [`request::Base`] and its path, and an [`request::IdempotencyKey`] from a run's origin and a write's number.
//!
//! # Queries, commands, events, reactors
//!
//! Only queries: pure functions over plain data. It sends nothing, so it has no commands, events or reactors.
//!
//! # Lets through
//!
//! `serde`'s `Serialize` and `DeserializeOwned`: they are how a caller's types cross this interface, so replacing
//! them would change every type a caller reads or writes. `serde_json`'s values stay inside a [`problem::Problem`],
//! and the `http` crate's `Uri` stays inside [`request::Base::new`].
//!
//! # Limits
//!
//! It reads only what it is handed. An event stream's [`events::Parser`] holds at most its limit of one event, and
//! [`content`]'s formatting grows text to at most 32 MiB.

pub mod content;
pub mod error;
pub mod escape;
pub mod events;
pub mod page;
pub mod problem;
pub mod request;
