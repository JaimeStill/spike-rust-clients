//! The tests of the helper as `native-video` starts it, with this system's own GStreamer and real files. Where that is
//! missing they fail, and don't skip.
#![cfg(target_os = "linux")]

mod confined;
mod files;
mod playing;
#[path = "../../../native-video/tests/it/support.rs"]
mod support;
