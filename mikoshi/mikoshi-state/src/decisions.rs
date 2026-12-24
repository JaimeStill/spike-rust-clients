//! What a person chose on the calls a session waits with, until the service has taken it.
//!
//! An approval acts for the person, so a choice is on a call as it was shown, name, arguments and all: one that changed or
//! went takes its choice with it, and never hands it to another. Nothing is chosen by itself.
//!
//! The service keeps the calls waiting until the turn that the decisions start is kept. So choices that were sent stay
//! until an update of the answer or a read says that they were taken, and a refusal, or an answer cut off before that,
//! gives them back as they were.
//!
//! It owns the choices, and whether they were sent and not heard of since. What waits is the session's thread to say, and
//! that nobody knows whether they arrived is [`Doubts`](crate::doubt::Doubts)' alone.

use mikoshi_domain::chat::{Decided, Decision, Pending};
use mikoshi_domain::id::InteractionId;

use crate::command::Choice;

/// What a person chose on a call so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    /// Whether it may run, once that is chosen.
    pub approves: Option<bool>,
    /// Whether an approval is for always. It is kept while a denial is chosen.
    pub always: bool,
    /// What a denial tells the agent. It is kept while an approval is chosen.
    pub note: String,
}

impl Chosen {
    fn decision(&self) -> Option<Decision> {
        self.approves.map(|approves| match approves {
            true => Decision::Approve {
                always: self.always,
            },
            false => Decision::Deny {
                note: self.note.clone(),
            },
        })
    }
}

/// What became of calls that a person had chosen on, and that don't wait any more as they were.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Went {
    /// They don't wait at all.
    Gone,
    /// One waits by the same id and is another call.
    Changed,
}

/// The choices on the calls of one session.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Choices {
    /// Each with the call as it was when it was chosen on.
    held: Vec<(Pending, Chosen)>,
    /// Whether they were sent, and nothing has said since what became of that.
    is_sent: bool,
}

impl Choices {
    /// What was chosen on this very call.
    pub(crate) fn of(&self, ask: &Pending) -> Chosen {
        let mut held = self.held.iter();
        let found = held.find(|(own, _)| own == ask);
        found.map(|(_, chosen)| chosen.clone()).unwrap_or_default()
    }

    pub(crate) fn choose(&mut self, ask: &Pending, choice: Choice) {
        self.change(ask, |chosen| match choice {
            Choice::Approve => chosen.approves = Some(true),
            Choice::Deny => chosen.approves = Some(false),
            Choice::Always(always) => chosen.always = always,
        });
    }

    pub(crate) fn note(&mut self, ask: &Pending, note: String) {
        self.change(ask, |chosen| chosen.note = note);
    }

    fn change(&mut self, ask: &Pending, change: impl FnOnce(&mut Chosen)) {
        let mut chosen = self.of(ask);
        change(&mut chosen);
        self.held.retain(|(own, _)| own.id != ask.id);
        self.held.push((ask.clone(), chosen));
    }

    /// The decision on each of these calls that was chosen on, in their order.
    pub(crate) fn decided<'a>(&self, asks: impl Iterator<Item = &'a Pending>) -> Vec<Decided> {
        let decided = asks.filter_map(|ask| {
            Some(Decided {
                ask: ask.id,
                call: ask.call.id.clone(),
                decision: self.of(ask).decision()?,
            })
        });
        decided.collect()
    }

    /// Notes that they are sent.
    pub(crate) fn send(&mut self) {
        self.is_sent = true;
    }

    /// Whether they were sent, and nobody has heard since what became of that.
    pub(crate) fn is_sent(&self) -> bool {
        self.is_sent
    }

    /// Takes in that the service has them, so that they are the person's to change no more.
    pub(crate) fn taken(&mut self) {
        *self = Self::default();
    }

    /// Gives them back: they weren't taken, or nobody will say.
    pub(crate) fn give_back(&mut self) {
        self.is_sent = false;
    }

    /// Whether one of the calls they are on still waits.
    pub(crate) fn wait(&self, asks: &[&Pending]) -> bool {
        self.held.iter().any(|(own, _)| asks.contains(&own))
    }

    /// Forgets those on calls that don't wait as they were any more, and says what became of these where a person had
    /// approved or denied one.
    pub(crate) fn keep(&mut self, asks: &[&Pending]) -> Option<Went> {
        let lost = self.held.extract_if(.., |(own, _)| !asks.contains(&&*own));
        let lost: Vec<InteractionId> = lost
            .filter(|(_, chosen)| chosen.approves.is_some())
            .map(|(own, _)| own.id)
            .collect();
        let has_changed = lost.iter().any(|id| asks.iter().any(|ask| ask.id == *id));
        (!lost.is_empty()).then_some(if has_changed {
            Went::Changed
        } else {
            Went::Gone
        })
    }
}
