//! The tests of native-http's public behavior, in one binary: each module is one concern.

mod bench;
mod cache;
mod client;
mod copies;
mod events;
mod files;
mod gather;
mod leftovers;
mod pages;
mod presence;
mod read_only;
mod records;
mod settings;
#[cfg(test)]
mod support;
#[cfg(test)]
mod tls;
mod upload;
mod writes;
