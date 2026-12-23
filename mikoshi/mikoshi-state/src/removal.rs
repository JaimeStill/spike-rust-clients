//! A delete that a person is asked about: what goes, as they were shown it.
//!
//! The service takes a delete with one condition alone, how many contexts go with one. All else that a person was shown
//! can have changed since: another client renames the context, moves it, or places the item elsewhere. So a
//! [`Removal`] keeps what was shown, and its delete carries that as what is [expected](Removal::expected), which is
//! looked up right before anything is sent. Where it is otherwise by then, nothing is sent, and the person is asked anew.
//!
//! A change of what is shown can come between a look and a press, so whoever changes a removal holds it
//! ([`Removal::hold`]) for the time in which a person can see that it did, and a press then does nothing.
//!
//! A delete whose answer was lost is in [doubt](Removal::doubt). It isn't sent again unless the person does. That it is
//! done shows when what was to go is gone.

use std::fmt;

use mikoshi_domain::contexts::Context;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::Item;

use crate::command::{Change, Refusal};
use crate::dialog::Subject;
use crate::request::{Expected, Names, Outcome, Request, Trouble, is_unanswered};

/// How many of the contexts that lose an item are named. An item can be in any number, and each name costs a read.
pub const NAMED: usize = 20;

/// What a delete is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A context, and every one below it.
    Context(ContextId),
    /// An item, in every context it is in.
    Item(ItemId),
}

impl Target {
    /// What `change` deletes, if it is a delete of either.
    pub fn of(change: &Change) -> Option<Self> {
        match change {
            Change::DeleteContext { context, .. } => Some(Self::Context(*context)),
            Change::DeleteItem(item) => Some(Self::Item(*item)),
            _ => None,
        }
    }

    /// What deleting it does.
    pub(crate) fn outcome(self) -> Outcome {
        match self {
            Self::Context(_) => Outcome::Deleted,
            Self::Item(_) => Outcome::ItemDeleted,
        }
    }
}

/// A delete that a person is asked about.
#[derive(Debug, Clone, PartialEq)]
pub struct Removal {
    what: What,
    doubt: Option<Trouble>,
    /// The turn of the wait for the time in which a person can see what has just changed here.
    held: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Context {
        subject: Subject,
        parent: ContextId,
        /// How many contexts below it go with it, as the service last said. It is 0 until it was asked.
        descendants: u64,
    },
    Item {
        id: ItemId,
        name: String,
        /// The contexts that lose it.
        places: Vec<ContextId>,
        /// The way down to each of the first [`NAMED`], once it was read.
        paths: Option<Names>,
    },
}

impl Removal {
    /// Of a context, by the names down to it and the context it is in.
    pub fn of_context(subject: Subject, parent: ContextId, descendants: u64) -> Self {
        Self::of(What::Context {
            subject,
            parent,
            descendants,
        })
    }

    /// Of an item.
    pub fn of_item(item: &Item) -> Self {
        let (id, name) = (item.id, item.name.clone());
        Self::of(What::Item {
            id,
            name,
            places: sorted(&item.placements),
            paths: None,
        })
    }

    fn of(what: What) -> Self {
        let (doubt, held) = (None, None);
        Self { what, doubt, held }
    }
}

/// What a person is shown.
impl Removal {
    /// What goes.
    pub fn target(&self) -> Target {
        match &self.what {
            What::Context { subject, .. } => Target::Context(subject.id),
            What::Item { id, .. } => Target::Item(*id),
        }
    }

    /// What goes, by name: a context by the way down to it.
    pub fn name(&self) -> String {
        match &self.what {
            What::Context { subject, .. } => subject.to_string(),
            What::Item { name, .. } => name.clone(),
        }
    }

    /// Whether it is of an item, which the contexts it is in lose.
    pub fn is_of_item(&self) -> bool {
        matches!(self.what, What::Item { .. })
    }

    /// The context that goes, if it is one.
    pub(crate) fn subject(&self) -> Option<&Subject> {
        match &self.what {
            What::Context { subject, .. } => Some(subject),
            What::Item { .. } => None,
        }
    }

    /// What goes with it, or loses it, in a sentence, where there is anything.
    pub fn costs(&self) -> Option<String> {
        match &self.what {
            What::Context { descendants: 0, .. } => None,
            What::Context { descendants, .. } => Some(format!(
                "It has {}, which the delete removes too.",
                counted(*descendants)
            )),
            What::Item { places, .. } => match places.len() {
                0 => None,
                1 => Some("It is placed in 1 context, which loses it:".to_owned()),
                count => Some(format!("It is placed in {count} contexts, which lose it:")),
            },
        }
    }

    /// The contexts that lose the item, each by the way down to it, or by its id where that couldn't be read: the first
    /// [`NAMED`], and how many more there are. Nothing before they were read.
    pub fn losers(&self) -> Option<(Vec<String>, usize)> {
        let What::Item { places, paths, .. } = &self.what else {
            return None;
        };
        let paths = &paths.as_ref()?.contexts;
        let shown = |id: &ContextId| {
            let path = paths.iter().find(|(known, _)| known == id);
            let names = path.map(|(_, path)| path.names().map(ToString::to_string).collect());
            let names = names.unwrap_or_default();
            Subject { id: *id, names }.to_string()
        };
        let named = places.iter().take(NAMED).map(shown).collect();
        Some((named, places.len().saturating_sub(NAMED)))
    }

    /// What the button that goes ahead says.
    pub fn action(&self) -> String {
        match &self.what {
            What::Context { descendants, .. } if *descendants > 0 => {
                format!("Delete it and its {}", counted(*descendants))
            }
            _ => "Delete".to_owned(),
        }
    }

    /// Why the last delete isn't known to have been done, or not.
    pub fn doubt(&self) -> Option<&Trouble> {
        self.doubt.as_ref()
    }
}

/// What it says to a person who doesn't see it.
impl fmt::Display for Removal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Delete {}?", self.name())?;
        if let Some(costs) = self.costs() {
            write!(f, " {costs}")?;
        }
        if let Some((named, more)) = self.losers() {
            write!(f, " {}", named.join(", "))?;
            if more > 0 {
                write!(f, ", and {more} more")?;
            }
            f.write_str(".")?;
        }
        Ok(())
    }
}

/// Going ahead with it.
impl Removal {
    /// The change that does it.
    pub(crate) fn change(&self) -> Change {
        match &self.what {
            What::Context {
                subject,
                descendants,
                ..
            } => Change::DeleteContext {
                context: subject.id,
                descendants: *descendants,
            },
            What::Item { id, .. } => Change::DeleteItem(*id),
        }
    }

    /// The same, once all that a person is to be shown is there.
    pub(crate) fn ready(&self) -> Result<Change, Refusal> {
        match self.waits_for() {
            None => Ok(self.change()),
            Some(_) => Err(Refusal::Unfinished(
                "The contexts that lose it are still being read.".to_owned(),
            )),
        }
    }

    /// How what goes has to be for it, which is how the person was shown it.
    pub(crate) fn expected(&self) -> Option<Expected> {
        match &self.what {
            What::Context {
                subject, parent, ..
            } => {
                let name = subject.names.last()?.clone();
                let parent = *parent;
                Some(Expected::Shown { parent, name })
            }
            What::Item { places, .. } => Some(Expected::Placed(places.clone())),
        }
    }

    /// The names it still has to read.
    pub(crate) fn waits_for(&self) -> Option<Request> {
        let What::Item {
            id,
            places,
            paths: None,
            ..
        } = &self.what
        else {
            return None;
        };
        let first = places.iter().copied().take(NAMED).collect();
        Some(Request::Names(*id, first, Vec::new()))
    }

    /// Takes the names it waits for.
    pub(crate) fn take_names(&mut self, names: Names) {
        if let What::Item { paths, .. } = &mut self.what {
            *paths = Some(names);
        }
    }

    /// Why a press does nothing now: what it would delete has only just changed.
    pub(crate) fn check_seen(&self) -> Result<(), Refusal> {
        self.held.map_or(Ok(()), |_| Err(Refusal::JustChanged))
    }

    /// Holds it until the wait of `turn` is over.
    pub(crate) fn hold(&mut self, turn: u64) {
        self.held = Some(turn);
    }

    pub(crate) fn held(&self) -> Option<u64> {
        self.held
    }

    pub(crate) fn let_go(&mut self, turn: u64) {
        self.held.take_if(|own| *own == turn);
    }
}

/// What it learns. Each says whether what is shown changed.
impl Removal {
    /// Takes the context by its names and the one it is in, as they are now.
    pub(crate) fn see_context(&mut self, now: &Subject, is_in: ContextId) -> bool {
        let What::Context {
            subject, parent, ..
        } = &mut self.what
        else {
            return false;
        };
        let is_news = now.id == subject.id && (now != subject || is_in != *parent);
        if is_news {
            (*subject, *parent) = (now.clone(), is_in);
        }
        is_news
    }

    /// Takes the count that the service says a delete has to be confirmed with.
    pub(crate) fn see_count(&mut self, now: u64) {
        if let What::Context { descendants, .. } = &mut self.what {
            *descendants = now;
        }
    }

    /// Takes the contexts that the item is in now.
    pub(crate) fn see_places(&mut self, of: ItemId, now: &[ContextId]) -> bool {
        let What::Item {
            id, places, paths, ..
        } = &mut self.what
        else {
            return false;
        };
        let now = sorted(now);
        let is_news = *id == of && *places != now;
        if is_news {
            (*places, *paths) = (now, None);
        }
        is_news
    }

    /// Takes what became of its delete, which is in doubt where nobody knows.
    pub(crate) fn see_result(&mut self, result: &Result<Outcome, Trouble>) {
        let trouble = result.as_ref().err();
        self.doubt = trouble.filter(|trouble| trouble.may_be_done()).cloned();
    }
}

/// Reads what became of a delete that a person sent after one whose answer was lost: what is gone was deleted by either,
/// and any failure that doesn't say how things are leaves open whether the first was done.
pub(crate) fn after_a_doubt(
    target: Target,
    result: Result<Outcome, Trouble>,
) -> Result<Outcome, Trouble> {
    match result {
        Err(Trouble::Failed(error) | Trouble::NotSent(error)) if error.is_gone() => {
            Ok(target.outcome())
        }
        Err(Trouble::Failed(error)) if leaves_open(&error) => Err(Trouble::Unsure(error)),
        Err(Trouble::NotSent(error)) => Err(Trouble::Unsure(error)),
        result => result,
    }
}

/// Whether a refusal of a delete sent again leaves open whether the first was done. One that says how things are now
/// doesn't.
fn leaves_open(error: &Error) -> bool {
    !is_unanswered(error) && !matches!(error, Error::Unconfirmed { .. })
}

/// Whether a context is where and as it was shown.
pub(crate) fn is_as_shown(context: &Context, parent: ContextId, name: &str) -> bool {
    context.parent() == Some(parent) && context.name().as_str() == name
}

/// Whether an item is in the contexts it was shown to be in.
pub(crate) fn is_in_the_same(item: &Item, places: &[ContextId]) -> bool {
    sorted(&item.placements) == places
}

fn sorted(places: &[ContextId]) -> Vec<ContextId> {
    let mut places = places.to_vec();
    places.sort_unstable();
    places.dedup();
    places
}

fn counted(descendants: u64) -> String {
    let word = if descendants == 1 {
        "descendant"
    } else {
        "descendants"
    };
    format!("{descendants} {word}")
}

/// What a person is told once `what` is deleted, by its name where that is known.
pub(crate) fn deleted(what: Target, name: Option<&str>, descendants: u64) -> String {
    let unnamed = match what {
        Target::Context(_) => "the context",
        Target::Item(_) => "the item",
    };
    let name = name.unwrap_or(unnamed);
    match descendants {
        0 => format!("Deleted {name}."),
        count => format!("Deleted {name} and its {}.", counted(count)),
    }
}
