//! What any native client's state needs, and nothing of Mikoshi's.
//!
//! No module here names a type from outside it but `native-core`'s, `native-http`'s and the standard library's,
//! which the test `the_kit_names_nothing_of_mikoshis` checks. It stays in this crate until a second client needs it.

pub mod bell;
pub mod history;
pub mod jobs;
pub mod known;
pub mod list;
pub mod load;
pub mod notices;
pub mod resend;
pub mod streams;
pub mod turns;

pub use native_interface as controls;
