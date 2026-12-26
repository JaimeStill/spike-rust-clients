//! What may be opened, and what a desktop's portal is asked and answers: over a bus of the test's own, with a portal made
//! up here. Nothing reaches the desktop of whoever runs this.
#![cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

mod allowed;
mod answers;
mod desktop;
mod files;
