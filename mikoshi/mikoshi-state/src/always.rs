//! What approving a call for always would add: which rule, on which context, and whether it would decide there.
//!
//! The service makes the rule as the decision comes in, from the tool's key and the call's value for it
//! ([`Pending::always`]), and puts it on the context that the agent works over. A person is to know it before they press,
//! so the rules and the tools of each such context are read while a call of it shows, and what the contexts are called.
//!
//! It holds what was read for that, and what each sub-agent's context is called, which the choice of agent says too, by
//! `State::called`. Which contexts these are is `State::follow_always`' to say, by `follow`. That names of
//! contexts are held here for others is to end (issue 172).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mikoshi_domain::chat::{NoRule, Pending};
use mikoshi_domain::contexts::Path;
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::Tool;

use crate::focus::path_label;
use crate::handed::shown;
use crate::kit::load::Load;
use crate::rules::{Outdone, RuleBody, RuleWords, Ruled};

/// What there is to say of approving a call for always.
#[derive(Debug, Clone, PartialEq)]
pub enum Allows {
    /// It is still being read.
    Reading,
    /// It couldn't be read.
    Unread(Error),
    /// The service lists no tool by the call's name.
    NoTool(String),
    /// The call lacks the argument that a rule on its tool goes by, so the service refuses it.
    NoValue(String),
    /// This key stands twice in the call, so the service reads no value of it and refuses it.
    Twice(String),
    /// It would go on the context that the agent works over whose call it is, and which one that is isn't known.
    NoPlace,
    /// It adds this.
    Rule {
        /// The rule.
        rule: RuleWords,
        /// What the context is called that it is added to.
        on: String,
        /// The rule that decides all the same, where one does.
        outdone: Option<Outdone>,
    },
}

impl fmt::Display for Allows {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reading => f.write_str("Reading which rule that adds\u{2026}"),
            Self::Unread(error) => write!(f, "Which rule that adds can't be read. {error}"),
            Self::NoTool(tool) => write!(
                f,
                "The service lists no tool called {tool}, so what a rule would allow isn't known."
            ),
            Self::NoValue(key) => write!(f, "The call has no {key}, which a rule on it goes by."),
            Self::Twice(key) => write!(
                f,
                "\u{201c}{key}\u{201d} stands twice in the call, so the service adds no rule for it."
            ),
            Self::NoPlace => f.write_str(
                "It can't be told which agent asks, so where a rule would go isn't known.",
            ),
            // The box to tick says which rule, in its name.
            Self::Rule { rule, on, outdone } => {
                write!(f, "Adds a rule to {on} and everything below it.")?;
                match outdone {
                    Some(Outdone { rule: other, .. }) if other == rule => {
                        f.write_str(" The same rule is there already.")
                    }
                    Some(Outdone { rule, on: None }) => write!(
                        f,
                        " It changes nothing while \u{201c}{rule}\u{201d} is there."
                    ),
                    Some(Outdone { rule, on: Some(on) }) => write!(
                        f,
                        " It changes nothing while \u{201c}{rule}\u{201d} is on {on}."
                    ),
                    None => Ok(()),
                }
            }
        }
    }
}

/// What a context is called, that a call or a sub-agent names by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Called {
    /// Its path, with a mark for each character that hides or turns others.
    Path(String),
    /// It is still being read.
    Reading,
    /// It is gone, or its path can't be read.
    Unread,
    /// Nothing asks what it is called: in a session that may change nothing, where no call can be approved.
    Unasked,
}

impl fmt::Display for Called {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Path(path) => path,
            Self::Reading => "a context whose name is being read",
            Self::Unasked => "a context whose name isn't known",
            Self::Unread => "a context that is gone, or whose name can't be read",
        })
    }
}

/// Where the context lies that a call names as its target, seen from the context of the session it waits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// It is that context, or beneath it.
    Within(Called),
    /// It is neither, so what is approved works where the session doesn't.
    Outside {
        /// What the target is called.
        target: Called,
        /// What the session's context is called.
        session: Called,
    },
    /// Which of the two isn't known.
    Unknown {
        /// What the target is called, or `None` where what the call names is no context's id.
        target: Option<Called>,
        /// What the session's context is called.
        session: Called,
    },
}

/// The rules that were read to say it, for as long as a call shows that it is said of, and what the contexts are called that
/// the session which shows names.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Always {
    rules: BTreeMap<ContextId, Load<Ruled, Error>>,
    ways: BTreeMap<ContextId, Load<Path, Error>>,
    /// The tools that the service listed last, whichever context's rules they were read with. They stay while no call shows,
    /// so that who comes back to one finds at once whether its tool is among them, and nothing comes above its buttons later.
    tools: Option<Vec<Entry<Tool, String>>>,
}

/// Keeps what is wanted still, and starts on what is new.
fn keep<T>(held: &mut BTreeMap<ContextId, Load<T, Error>>, wanted: &BTreeSet<ContextId>) {
    held.retain(|id, _| wanted.contains(id));
    for id in wanted {
        held.entry(*id).or_insert(Load::Reading(None));
    }
}

fn reads<T>(held: &BTreeMap<ContextId, Load<T, Error>>) -> impl Iterator<Item = ContextId> {
    let reading = held.iter().filter(|(_, it)| it.is_reading());
    reading.map(|(id, _)| *id)
}

impl Always {
    /// Reads the rules `on` these contexts, and what these are `called`, and lets go of the rest.
    pub(crate) fn follow(&mut self, on: &BTreeSet<ContextId>, called: &BTreeSet<ContextId>) {
        keep(&mut self.rules, on);
        keep(&mut self.ways, called);
    }

    /// The contexts whose rules are being read.
    pub(crate) fn rule_reads(&self) -> impl Iterator<Item = ContextId> {
        reads(&self.rules)
    }

    /// The contexts whose names are being read.
    pub(crate) fn way_reads(&self) -> impl Iterator<Item = ContextId> {
        reads(&self.ways)
    }

    /// The contexts whose rules it has or reads.
    pub(crate) fn contexts(&self) -> impl Iterator<Item = ContextId> {
        self.rules.keys().copied()
    }

    /// Those of them whose rules say what `context` is called.
    pub(crate) fn mentioning(&self, context: ContextId) -> impl Iterator<Item = ContextId> {
        let read = self
            .rules
            .iter()
            .filter_map(|(id, it)| Some((id, it.shown()?)));
        let own = read.filter(move |(_, ruled)| ruled.mentions(context));
        own.map(|(id, _)| *id)
    }

    pub(crate) fn read_rules_again(&mut self, context: ContextId) {
        if let Some(ruled) = self.rules.get_mut(&context) {
            ruled.again();
        }
    }

    pub(crate) fn take_rules(&mut self, context: ContextId, ruled: &Result<Ruled, Error>) {
        if let Ok(ruled) = ruled {
            self.tools = Some(ruled.tools.clone());
        }
        if let Some(own) = self.rules.get_mut(&context) {
            own.settle(ruled.clone());
        }
    }

    pub(crate) fn take_way(&mut self, context: ContextId, way: &Result<Path, Error>) {
        if let Some(own) = self.ways.get_mut(&context) {
            own.settle(way.clone());
        }
    }

    /// The contexts whose names `changed` is part of, or all of them where that isn't known.
    pub(crate) fn ways_on(&self, changed: Option<ContextId>) -> impl Iterator<Item = ContextId> {
        let on = self.ways.iter();
        let on = on.filter(move |(_, way)| match (way.shown(), changed) {
            (Some(way), Some(changed)) => way.passes(changed),
            _ => true,
        });
        on.map(|(id, _)| *id)
    }

    pub(crate) fn read_way_again(&mut self, context: ContextId) {
        if let Some(way) = self.ways.get_mut(&context) {
            way.again();
        }
    }

    /// What a context is called, as far as that is known.
    pub(crate) fn named(&self, context: ContextId) -> Called {
        let way = self.ways.get(&context);
        match way.map(|way| (way.shown(), way.error())) {
            Some((Some(way), _)) => Called::Path(shown(&path_label(way))),
            Some((None, Some(_))) => Called::Unread,
            Some((None, None)) => Called::Reading,
            None => Called::Unasked,
        }
    }

    /// Where a target lies, seen from the context `session`. Only its way from the root says that, read as it is now: names
    /// can begin alike, and one that is being read again, or couldn't be, may have moved. While nobody tells what others
    /// change (`is_heard`), it may have moved unheard, so only the context itself is said to be within. That it is outside is
    /// said all the same, since that is what warns.
    pub(crate) fn reach(
        &self,
        target: Option<ContextId>,
        session: ContextId,
        is_heard: bool,
    ) -> Reach {
        let way = target.and_then(|it| self.ways.get(&it));
        let way = way.filter(|it| !it.is_reading()).and_then(Load::current);
        let is_within = match (target, way) {
            (Some(target), _) if target == session => Some(true),
            (_, way) => {
                let is_within = way.map(|way| way.passes(session));
                is_within.filter(|is_within| is_heard || !is_within)
            }
        };
        let target = target.map(|it| self.named(it));
        match (is_within, target) {
            (Some(true), Some(target)) => Reach::Within(target),
            (Some(false), Some(target)) => Reach::Outside {
                target,
                session: self.named(session),
            },
            (_, target) => Reach::Unknown {
                target,
                session: self.named(session),
            },
        }
    }

    /// The same in the middle of a sentence, by its id where its path can't be read. `None` while it is read.
    fn called(&self, context: ContextId) -> Option<String> {
        match self.named(context) {
            Called::Path(path) => Some(path),
            Called::Unread => Some(format!("{context} (gone, or can't be read)")),
            Called::Reading | Called::Unasked => None,
        }
    }

    /// Whether the service listed the call's tool when that was read last. `None` where it never was.
    pub(crate) fn lists(&self, ask: &Pending) -> Option<bool> {
        let mut listed = self.tools.as_ref()?.iter().flatten();
        Some(listed.any(|tool| tool.name == ask.call.name))
    }

    /// What approving `ask` for always does, whose agent works `on` this context.
    pub(crate) fn of(&self, ask: &Pending, on: ContextId) -> Allows {
        let Some(read) = self.rules.get(&on) else {
            return Allows::Reading;
        };
        if let Some(error) = read.error() {
            return Allows::Unread(error.clone());
        }
        let Some(ruled) = read.shown() else {
            return Allows::Reading;
        };
        let Some(tool) = ruled.tool(&ask.call.name) else {
            return Allows::NoTool(marked_strictly(&ask.call.name));
        };
        let rule = match ask.always(tool) {
            Ok(rule) => rule,
            Err(NoRule::NoValue(key)) => return Allows::NoValue(marked_strictly(&key)),
            Err(NoRule::Twice(key)) => return Allows::Twice(marked_strictly(&key)),
        };
        let targets = ask.target().filter(|_| rule.only.is_some());
        let is_named = targets.is_none_or(|it| self.called(it).is_some());
        let Some(called) = self.called(on).filter(|_| is_named) else {
            return Allows::Reading;
        };
        Allows::Rule {
            rule: RuleWords::of(RuleBody::from(&rule), |id| {
                self.ways.get(&id)?.shown().map(path_label)
            }),
            on: called,
            outdone: ruled.outdone(&rule),
        }
    }
}
