//! What the state hands on each frame, its outbox: what a person is told, and where it asks the focus to go.

use super::names::name;
use super::{Id, Screen};
use crate::Feed;
use mikoshi_state::state::Event as Happened;
use native_toolkit::Effect;

/// The last of something told, and how many were told before it: each is another node, since a tool tells a
/// live node when it comes or its name changes, and the same told again would change nothing.
#[derive(Default)]
pub(super) struct Told {
    pub(super) last: Option<(u64, String)>,
    /// Whether a frame's tree has held the last: a frame begins once the one before was told. Until then, more is
    /// joined onto it, so that two told within one frame are both heard.
    is_told: bool,
}

impl Told {
    /// Tells `text` anew.
    pub(super) fn tell(&mut self, text: String) {
        let count = self.last.as_ref().map_or(0, |(count, _)| count + 1);
        self.last = Some((count, text));
        self.is_told = false;
    }

    /// Tells `text` with what no frame's tree has held yet.
    pub(super) fn add(&mut self, text: &str) {
        match &mut self.last {
            Some((_, last)) if !self.is_told => {
                last.push(' ');
                last.push_str(text);
            }
            _ => self.tell(text.to_owned()),
        }
    }

    /// Ends telling: nothing is said now.
    pub(super) fn clear(&mut self) {
        self.last = None;
    }

    /// Notes that the frame before was told what is told now, as the next begins.
    pub(super) fn was_told(&mut self) {
        self.is_told = true;
    }

    /// What is told now, by its id.
    pub(super) fn paged(&self) -> Option<(u64, &str)> {
        self.last
            .as_ref()
            .map(|(count, text)| (*count, text.as_str()))
    }
}

impl<F: Feed> Screen<F> {
    /// Takes the state's outbox: what a person is told is told, and where the state asks the focus to go is the
    /// toolkit's, which owns it, as is giving a place that has come back its focus.
    pub(super) fn take_events(&mut self) -> Vec<Effect<Id>> {
        let mut told = Vec::new();
        let mut asked = Vec::new();
        for event in self.feed.events() {
            match event {
                Happened::FocusRequested(at) => {
                    asked.extend(name(self.feed.state(), &at).map(Effect::Focus));
                }
                Happened::FocusReturned { from, to } => {
                    let state = self.feed.state();
                    let ends = name(state, &from).zip(name(state, &to));
                    asked.extend(ends.map(|(from, to)| Effect::Return { from, to }));
                }
                Happened::Reported(_) | Happened::Told(_) => told.extend(event.told()),
                // Not yet wired: the screen asks no system dialog for files yet.
                Happened::PickWanted(_) => {}
            }
        }
        if !told.is_empty() {
            self.said.add(&told.join(" "));
        }
        asked.extend(self.returned.take().map(Effect::Restore));
        asked
    }

    /// What happened last that a person is to hear of, for tests.
    #[cfg(feature = "testing")]
    pub fn said(&self) -> Option<&str> {
        self.said.last.as_ref().map(|(_, said)| said.as_str())
    }
}
