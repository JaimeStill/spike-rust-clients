//! The tests of native-sound's public behavior, in one binary: each module is one concern.

mod decoding;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod device;
mod envelope;
mod fitting;
mod hostile;
#[cfg(target_os = "linux")]
mod pipewire;
mod playing;
#[cfg(target_os = "linux")]
mod server;
mod support;
mod transport;
