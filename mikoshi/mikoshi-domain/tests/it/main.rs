//! The tests of mikoshi-domain's public behavior, in one binary: each module is one concern.

mod chat;
mod content;
mod contexts;
mod copy;
mod error;
mod events;
mod filter;
mod items;
mod json;
mod kept;
mod kind;
mod legible;
mod live;
mod operation;
mod phrase;
mod recording;
mod rules;
mod search;
#[cfg(test)]
mod signals;
mod stages;
#[cfg(test)]
mod support;
mod thread;
mod time;
#[cfg(test)]
mod trust;
mod uploads;
