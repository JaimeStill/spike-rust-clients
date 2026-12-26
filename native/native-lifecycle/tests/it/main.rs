//! The tests of native-lifecycle's public behavior, in one binary: each module is one concern.

#[cfg(unix)]
mod child;
mod handover;
mod instance;
mod lifecycle;
mod orders;
mod support;
mod worker;
