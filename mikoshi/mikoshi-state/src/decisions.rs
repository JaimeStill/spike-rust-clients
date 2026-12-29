//! What a person chose on the calls a session waits with, until the service has taken it.
//!
//! An approval acts for the person, so a choice is on a call as it was shown, name, arguments and all: one that changed or
//! went takes its choice with it, and never hands it to another. Nothing is chosen by itself.
//!
//! The service keeps the calls waiting until the turn that the decisions start is kept. So choices that were sent stay
//! until an update of the answer that they started, or a read, says that they were taken. After a refusal, or an answer cut
//! off before that, they are the person's again as they were.
//!
//! The last choice sends them all, so all of them are chosen only while they are on their way. Where they don't go after all, or
//! what was still open went, the one that was made last is [asked again](Again): there is always a press left that sends them, and
//! until then the others can be changed.
//!
//! It owns the choices, and which of them may have arrived once. What waits is the session's thread to say, and that nobody
//! knows now whether they arrived is `Doubts`' alone: while that stands nothing can be chosen.

use std::fmt;

use mikoshi_domain::chat::thread::Asker;
use mikoshi_domain::chat::{Decided, Decision, Pending};

use crate::command::Choice;
use crate::rules::RuleWords;

/// Why a person is asked once more on a call that they had decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Again {
    /// What was still to be decided beside it went, and nobody had pressed for the rest to go.
    OtherWent,
    /// It was sent with the others, and didn't go or wasn't taken.
    NotSent,
    /// It was sent with the others, and nobody knows whether it arrived. It waits as before.
    NoAnswer,
    /// The person changed something before they went, this one's box or reason or another call.
    Changed,
    /// What approving it for always adds isn't what they were told.
    AlwaysOther,
}

impl Again {
    /// All of them, for the room that what is said of it takes.
    pub const ALL: [Self; 5] = [
        Self::OtherWent,
        Self::NotSent,
        Self::NoAnswer,
        Self::Changed,
        Self::AlwaysOther,
    ];
}

impl fmt::Display for Again {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OtherWent => "The other call went away, so please decide this one again.",
            Self::NotSent => "This wasn't sent, so please decide it again.",
            Self::NoAnswer => "No answer came to this, so please decide it again.",
            Self::Changed => "You changed your choices, so please decide this one again.",
            Self::AlwaysOther => {
                "What would always be allowed has changed, so please decide this again."
            }
        })
    }
}

/// What a person chose on a call so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    /// Whether it may run, once that is chosen.
    pub approves: Option<bool>,
    /// Whether an approval is for always. A denial takes that back.
    pub always: bool,
    /// What a denial tells the agent. It is kept while an approval is chosen.
    pub note: String,
    /// Whether the person asked to write that.
    pub has_note: bool,
    /// Why they are asked again, where they had decided it.
    pub again: Option<Again>,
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

/// What an approval for always adds, as a person is told it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Adds {
    /// Whose call it is.
    pub by: Asker,
    /// The rule.
    pub rule: RuleWords,
    /// What the context is called that it is added to.
    pub on: String,
}

/// What became of calls that a person had chosen on, and that don't wait any more as they were.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Went {
    /// They don't wait at all.
    Gone,
    /// One waits by the same id and is another call.
    Changed,
    /// They don't wait as they were, and what decided some of them may be what the person had sent.
    Unclear {
        /// Those.
        sent: Vec<Pending>,
        /// The rest, on which nothing was sent.
        unsent: Vec<Pending>,
    },
}

/// The choices on the calls of one session.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Choices {
    held: Vec<Held>,
    /// How many of them were made.
    made: u64,
    /// How often one was lost or asked again without the person's doing.
    turned: u64,
}

/// What was chosen on one call.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    /// The call as it was when it was chosen on.
    ask: Pending,
    chosen: Chosen,
    /// What the person was told as they ticked always, while that is ticked.
    adds: Option<Adds>,
    /// Which of the choices was made on it last, in their order.
    made: u64,
    /// Whether the press on it was the one that sent them all.
    sent_all: bool,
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

    /// Whether the press on this one sent them all.
    pub(crate) fn sent_all(&self, ask: &Pending) -> bool {
        self.held.iter().any(|own| own.sent_all && own.ask == *ask)
    }

    /// Whether a decision on this one may have arrived, though it waits as before.
    pub(crate) fn may_be_decided(&self, ask: &Pending) -> bool {
        let own = self.held.iter().find(|own| own.ask == *ask);
        own.is_some_and(|own| own.may_have_arrived)
    }

    /// How often one was lost or asked again without the person's doing.
    pub(crate) fn turned(&self) -> u64 {
        self.turned
    }

    /// Takes in a choice. `adds` is what always adds now, without which that can't be chosen.
    pub(crate) fn choose(&mut self, ask: &Pending, choice: Choice, adds: Option<Adds>) {
        self.made += 1;
        let made = self.made;
        self.change(ask, |own| {
            if matches!(choice, Choice::Approve | Choice::Deny) {
                own.made = made;
                own.chosen.again = None;
            }
            match choice {
                Choice::Approve => own.chosen.approves = Some(true),
                // An approval that follows is for one call again.
                Choice::Deny => {
                    own.chosen.approves = Some(false);
                    own.adds = None;
                }
                Choice::Always(always) => own.adds = adds.filter(|_| always),
            }
            own.chosen.always = own.adds.is_some();
        });
    }

    /// Notes that the choice on this one sends them all.
    pub(crate) fn sends(&mut self, ask: &Pending) {
        for own in &mut self.held {
            own.sent_all = own.ask == *ask;
        }
    }

    /// Has the person decide the one again that sent them all, or else the one that they chose on last, of those that still `wait`: a
    /// choice is kept for a while on one that doesn't. Its box and its note stay.
    /// `why` is said beside it, or else that it wasn't sent, that no answer came, or that the other went.
    pub(crate) fn ask_again(&mut self, why: Option<Again>, waits: impl Fn(&Pending) -> bool) {
        if why != Some(Again::Changed) {
            self.turned += 1;
        }
        let chosen = self
            .held
            .iter_mut()
            .filter(|own| own.chosen.approves.is_some() && waits(&own.ask));
        if let Some(own) = chosen.max_by_key(|own| (own.sent_all, own.made)) {
            let known = match (own.sent_all, own.may_have_arrived) {
                (false, _) => Again::OtherWent,
                (true, false) => Again::NotSent,
                (true, true) => Again::NoAnswer,
            };
            own.ask_again(why.unwrap_or(known));
        }
    }

    /// Takes always back on these calls, which would add something else than was said. One that was approved so is asked again, and
    /// so is one that was being asked again for another reason: its box is empty now, and this says why.
    pub(crate) fn take_always_back(&mut self, asks: &[Pending]) {
        self.turned += 1;
        for own in self.held.iter_mut().filter(|own| asks.contains(&own.ask)) {
            own.adds = None;
            own.chosen.always = false;
            if own.chosen.approves == Some(true) || own.chosen.again.is_some() {
                own.ask_again(Again::AlwaysOther);
            }
        }
    }

    /// The calls that always is ticked on, each with what the person was told that it adds.
    pub(crate) fn ticked(&self) -> impl Iterator<Item = (&Pending, &Adds)> {
        let held = self.held.iter();
        held.filter_map(|own| Some((&own.ask, own.adds.as_ref()?)))
    }

    pub(crate) fn note(&mut self, ask: &Pending, note: String) {
        self.change(ask, |own| own.chosen.note = note);
    }

    /// Has the note to the agent ready to be written.
    pub(crate) fn open_note(&mut self, ask: &Pending) {
        self.change(ask, |own| own.chosen.has_note = true);
    }

    fn change(&mut self, ask: &Pending, change: impl FnOnce(&mut Held)) {
        if let Some(own) = self.held.iter_mut().find(|own| own.ask == *ask) {
            return change(own);
        }
        let mut own = Held {
            ask: ask.clone(),
            chosen: Chosen::default(),
            adds: None,
            made: 0,
            sent_all: false,
            may_have_arrived: false,
        };
        change(&mut own);
        // One on another call that waited by the same id stays, until `keep` tells what became of it.
        self.held.push(own);
    }

    /// The decision on each of these calls that was chosen on, in their order, as they are once the person has chosen this
    /// `too`: whether one of them may run.
    pub(crate) fn decided<'a>(
        &self,
        asks: impl Iterator<Item = &'a Pending>,
        too: Option<(&Pending, bool)>,
    ) -> Vec<Decided> {
        let decided = asks.filter_map(|ask| {
            let mut chosen = self.of(ask);
            if let Some((_, approves)) = too.filter(|it| it.0 == ask) {
                chosen.approves = Some(approves);
            }
            Some(Decided {
                ask: ask.id,
                call: ask.call.id.clone(),
                decision: chosen.decision()?,
            })
        });
        decided.collect()
    }

    /// Notes that they were sent, and that nobody knows whether they arrived.
    pub(crate) fn may_have_arrived(&mut self) {
        for own in self
            .held
            .iter_mut()
            .filter(|own| own.chosen.approves.is_some())
        {
            own.may_have_arrived = true;
        }
    }

    /// Takes in that the service has them, so that they are the person's to change no more.
    pub(crate) fn taken(&mut self) {
        self.held.clear();
    }

    /// The calls they are on.
    pub(crate) fn asks(&self) -> impl Iterator<Item = &Pending> {
        self.held.iter().map(|own| &own.ask)
    }

    /// Whether one of the calls they are on still waits.
    pub(crate) fn wait(&self, asks: &[&Pending]) -> bool {
        self.held.iter().any(|own| asks.contains(&&own.ask))
    }

    /// Forgets those on calls that don't wait as they were any more, and says what became of these where a person had
    /// approved or denied one, or their decision on it may have arrived.
    pub(crate) fn keep(&mut self, asks: &[&Pending]) -> Option<Went> {
        let lost = self.held.extract_if(.., |own| !asks.contains(&&own.ask));
        // One that is asked again may still have been what decided it.
        let was_decided = |own: &Held| own.chosen.approves.is_some() || own.may_have_arrived;
        let lost: Vec<Held> = lost.filter(was_decided).collect();
        let has_changed = |own: &Held| asks.iter().any(|ask| ask.id == own.ask.id);
        if lost.is_empty() {
            return None;
        }
        self.turned += 1;
        if lost.iter().any(|own| own.may_have_arrived) {
            let (sent, unsent): (Vec<_>, Vec<_>) =
                lost.into_iter().partition(|own| own.may_have_arrived);
            let asks = |held: Vec<Held>| held.into_iter().map(|own| own.ask).collect();
            Some(Went::Unclear {
                sent: asks(sent),
                unsent: asks(unsent),
            })
        } else if lost.iter().any(has_changed) {
            Some(Went::Changed)
        } else {
            Some(Went::Gone)
        }
    }
}

impl Held {
    fn ask_again(&mut self, why: Again) {
        self.chosen.approves = None;
        self.chosen.again = Some(why);
        self.sent_all = false;
    }
}
