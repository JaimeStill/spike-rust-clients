//! The tests of native-video's public behavior, in one binary: each module is one concern. What the real helper does with
//! real files is in `native-video-helper`'s own.

#[cfg(not(target_os = "linux"))]
mod elsewhere;
mod facts;
#[cfg(target_os = "linux")]
mod fake;
mod kinds;
#[cfg(target_os = "linux")]
mod playing;
#[cfg(target_os = "linux")]
mod support;
#[cfg(target_os = "linux")]
mod wrong;
