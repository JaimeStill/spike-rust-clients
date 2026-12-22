//! The tests of native-sdk's public behavior, in one binary: each module is one concern.

mod cache;
mod client;
mod content;
mod escape;
mod events;
mod files;
mod gather;
mod leftovers;
mod pages;
mod problem;
mod read_only;
mod records;
mod settings;
#[cfg(test)]
mod support;
mod tls;
mod upload;
