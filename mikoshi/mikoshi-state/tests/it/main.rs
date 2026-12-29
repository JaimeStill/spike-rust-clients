//! The tests of mikoshi-state's public behavior, in one binary: each module is one concern.

mod agents;
mod answers;
mod app;
mod areas;
mod beside;
mod chat;
mod content;
#[cfg(test)]
mod conversations;
mod copying;
#[cfg(test)]
mod deciding;
mod decisions;
#[cfg(test)]
mod deleting_chats;
mod failing;
mod filter;
mod finding;
mod focus;
mod fresh;
#[cfg(test)]
mod kept;
mod kit;
mod listing;
mod live;
mod live_agents;
mod live_ask;
mod live_chat;
mod location;
mod messages;
mod orders;
mod places;
#[cfg(test)]
mod removing;
mod rules;
mod saved;
mod searching;
mod service;
mod settings;
#[cfg(test)]
mod signals;
mod sound;
mod state;
#[cfg(test)]
mod support;
mod telling;
mod tree;
mod unfinished;
mod uploads;
