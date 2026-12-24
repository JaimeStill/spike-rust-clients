//! What a person chose on the calls a session waits with, until the service has taken it.
//!
//! An approval acts for the person, so a choice is on a call as it was shown, name, arguments and all: one that changed or
//! went takes its choice with it, and never hands it to another. Nothing is chosen by itself.
//!
//! The service keeps the calls waiting until the turn that the decisions start is kept. So choices that were sent stay
//! until an update of the answer that they started, or a read, says that they were taken. After a refusal, or an answer cut
//! off before that, they are the person's again as they were.
//!
//! It owns the choices, and which of them may have arrived once. What waits is the session's thread to say, and that nobody
//! knows now whether they arrived is [`Doubts`](crate::doubt::Doubts)' alone: while that stands nothing can be chosen.

use mikoshi_domain::chat::{Decided, Decision, Pending};

use crate::command::Choice;

/// What a person chose on a call so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    /// Whether it may run, once that is chosen.
    pub approves: Option<bool>,
    /// Whether an approval is for always. A denial takes that back.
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
    /// They don't wait as they were, and what decided them may be what the person had sent.
    Unclear,
}

/// The choices on the calls of one session.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Choices {
    held: Vec<Held>,
}

/// What was chosen on one call.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    /// The call as it was when it was chosen on.
    ask: Pending,
    chosen: Chosen,
    /// Whether a decision on it was sent once, and nobody ever said that it didn't arrive.
    may_have_arrived: bool,
}

impl Choices {
    /// What was chosen on this very call.
    pub(crate) fn of(&self, ask: &Pending) -> Chosen {
        let own = self.held.iter().find(|own| own.ask == *ask);
        own.map(|own| own.chosen.clone()).unwrap_or_default()
    }

    /// Whether nothing is chosen, or the service has it.
    pub(crate) fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub(crate) fn choose(&mut self, ask: &Pending, choice: Choice) {
        self.change(ask, |chosen| match choice {
            Choice::Approve => chosen.approves = Some(true),
            // An approval that follows is for one call again.
            Choice::Deny => {
                chosen.approves = Some(false);
                chosen.always = false;
            }
            Choice::Always(always) => chosen.always = always,
        });
    }

    pub(crate) fn note(&mut self, ask: &Pending, note: String) {
        self.change(ask, |chosen| chosen.note = note);
    }

    fn change(&mut self, ask: &Pending, change: impl FnOnce(&mut Chosen)) {
        if let Some(own) = self.held.iter_mut().find(|own| own.ask == *ask) {
            return change(&mut own.chosen);
        }
        let mut chosen = Chosen::default();
        change(&mut chosen);
        self.held.retain(|own| own.ask.id != ask.id);
        self.held.push(Held {
            ask: ask.clone(),
            chosen,
            may_have_arrived: false,
        });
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

    /// Notes that they were sent, and that nobody knows whether they arrived.
    pub(crate) fn may_have_arrived(&mut self) {
        for own in &mut self.held {
            own.may_have_arrived = true;
        }
    }

    /// Takes in that the service has them, so that they are the person's to change no more.
    pub(crate) fn taken(&mut self) {
        *self = Self::default();
    }

    /// Whether one of the calls they are on still waits.
    pub(crate) fn wait(&self, asks: &[&Pending]) -> bool {
        self.held.iter().any(|own| asks.contains(&&own.ask))
    }

    /// Forgets those on calls that don't wait as they were any more, and says what became of these where a person had
    /// approved or denied one.
    pub(crate) fn keep(&mut self, asks: &[&Pending]) -> Option<Went> {
        let lost = self.held.extract_if(.., |own| !asks.contains(&&own.ask));
        let lost: Vec<Held> = lost.filter(|own| own.chosen.approves.is_some()).collect();
        let has_changed = |own: &Held| asks.iter().any(|ask| ask.id == own.ask.id);
        if lost.is_empty() {
            None
        } else if lost.iter().any(|own| own.may_have_arrived) {
            Some(Went::Unclear)
        } else if lost.iter().any(has_changed) {
            Some(Went::Changed)
        } else {
            Some(Went::Gone)
        }
    }
}
