//! A delete that a person is asked about: what goes, as they were shown it.
//!
//! The service takes a delete with one condition alone, how many contexts go with one. All else that a person was shown
//! can have changed since: another client renames the context, moves it, places the item elsewhere, or says something in the
//! chat. So a [`Removal`] keeps what was shown, and its delete carries that as what is expected, which is looked up right
//! before anything is sent. Where it is otherwise by then, nothing is sent, and the person is asked anew.
//!
//! A change of what is shown can come between a look and a press, so whoever changes a removal holds it
//! (`Removal::hold`) for the time in which a person can see that it did, and a press then does nothing.
//!
//! What isn't known of a delete whose answer was lost is kept apart (`crate::doubt::Doubts`), since it outlives the
//! dialog that asked.

use std::fmt;

use mikoshi_domain::chat::Session;
use mikoshi_domain::contexts::Context;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId, SessionId};
use mikoshi_domain::items::Item;
use mikoshi_domain::operation::Operation;
use mikoshi_domain::time::Timestamp;

use crate::command::{Change, Refusal};
use crate::dialog::Subject;
use crate::handed::shown;
use crate::request::{Expected, Names, Outcome, Request, Trouble, is_unanswered};

/// How many of the contexts that lose an item are named. An item can be in any number, and each name costs a read.
pub const NAMED: usize = 20;

/// What goes with a chat, and what doesn't.
const CHAT_COSTS: &str = "Everything said in it goes, and what its sub-agents did. The analyses that were saved from it stay.";

/// What is said where a call in it waits: whoever is to decide it learns of it here at the latest.
const WAITS: &str = " A call in it waits for a decision, and will never run.";

/// What a delete is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A context, and every one below it.
    Context(ContextId),
    /// An item, in every context it is in.
    Item(ItemId),
    /// A session of a context, with everything in it.
    Chat(ContextId, SessionId),
}

impl Target {
    /// What `change` deletes, if it is a delete.
    pub fn of(change: &Change) -> Option<Self> {
        match change {
            Change::DeleteContext { context, .. } => Some(Self::Context(*context)),
            Change::DeleteItem(item) => Some(Self::Item(*item)),
            Change::DeleteSession(context, session) => Some(Self::Chat(*context, *session)),
            _ => None,
        }
    }

    /// The operation that deletes it.
    fn operation(self) -> Operation {
        match self {
            Self::Context(_) => Operation::DeleteContext,
            Self::Item(_) => Operation::DeleteItem,
            Self::Chat(..) => Operation::DeleteSession,
        }
    }

    /// What deleting it does.
    pub(crate) fn outcome(self) -> Outcome {
        match self {
            Self::Context(_) => Outcome::Deleted,
            Self::Item(_) => Outcome::ItemDeleted,
            Self::Chat(..) => Outcome::SessionDeleted,
        }
    }
}

/// What a delete does to the messages that were written in a chat and not sent, the least of it first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unsent {
    /// None goes with it.
    #[default]
    Stays,
    /// There is one in the chat that goes, and it is kept.
    Kept,
    /// There is one in a context whose place isn't known here, as where its row in the tree was let go of.
    MayGo,
    /// One goes with it.
    Goes,
}

/// A delete that a person is asked about.
#[derive(Debug, Clone, PartialEq)]
pub struct Removal {
    what: What,
    unsent: Unsent,
    /// What has changed of it since it was asked, for who sees it.
    news: Option<String>,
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
        /// Whether they are read again, since one of them may be another now.
        is_old: bool,
    },
    Chat {
        context: ContextId,
        id: SessionId,
        /// What it is called, where anything named it yet.
        name: Option<String>,
        /// When something last happened in it: what came since, the person may not have seen.
        active: Timestamp,
        marks: ChatMarks,
    },
}

/// What a person tells a chat by beside its name, which is the beginning of what was first said in it, and may be that of
/// another too; and whether something in it waits for them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ChatMarks {
    /// What its context is called, by the way down to it, where that is known.
    pub(crate) place: Option<String>,
    /// When something last happened in it, in words.
    pub(crate) last: String,
    /// Whether a call in it waits for a decision, as far as is known.
    pub(crate) waits: bool,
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
            is_old: false,
        })
    }

    /// Of a session, with what tells it from the others.
    pub(crate) fn of_chat(session: &Session, marks: ChatMarks) -> Self {
        Self::of(What::Chat {
            context: session.context,
            id: session.id,
            name: session.name.clone(),
            active: session.active,
            marks,
        })
    }

    fn of(what: What) -> Self {
        Self {
            what,
            unsent: Unsent::Stays,
            news: None,
            held: None,
        }
    }
}

/// What a person is shown.
impl Removal {
    /// What goes.
    pub fn target(&self) -> Target {
        match &self.what {
            What::Context { subject, .. } => Target::Context(subject.id),
            What::Item { id, .. } => Target::Item(*id),
            What::Chat { context, id, .. } => Target::Chat(*context, *id),
        }
    }

    /// What goes, by name: a context by the way down to it. A chat that nothing named yet is just that.
    pub fn name(&self) -> String {
        self.own_name().unwrap_or_else(|| "the chat".to_owned())
    }

    /// The same, where it has a name.
    pub(crate) fn own_name(&self) -> Option<String> {
        match &self.what {
            What::Context { subject, .. } => Some(subject.to_string()),
            What::Item { name, .. } => Some(name.clone()),
            What::Chat { name, .. } => name.as_deref().map(shown),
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
            What::Item { .. } | What::Chat { .. } => None,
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
            What::Chat { marks, .. } => {
                let ChatMarks { place, last, waits } = marks;
                let of = match place {
                    Some(place) => {
                        format!("It is in {place}, and something last happened in it on {last}.")
                    }
                    None => format!("Something last happened in it on {last}."),
                };
                let waits = if *waits { WAITS } else { "" };
                Some(format!("{of}{waits} {CHAT_COSTS}"))
            }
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

    /// What becomes of a message that was written in a chat and not sent, where it goes too, or may.
    pub fn unsent(&self) -> Option<&'static str> {
        match self.unsent {
            Unsent::Stays => None,
            Unsent::Kept => Some("What you wrote in it and haven't sent is kept."),
            Unsent::MayGo => Some(
                "You wrote a message in another chat and haven't sent it. It goes too if that chat is in here.",
            ),
            Unsent::Goes => Some("A message you wrote in its chat and haven't sent goes with it."),
        }
    }

    /// What changed last of all this, until it is gone ahead with.
    pub fn news(&self) -> Option<&str> {
        self.news.as_deref()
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
        if let Some(unsent) = self.unsent() {
            write!(f, " {unsent}")?;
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
            What::Chat { context, id, .. } => Change::DeleteSession(*context, *id),
        }
    }

    /// The same, once all that a person is to be shown is there.
    pub(crate) fn ready(&self) -> Result<Change, Refusal> {
        match &self.what {
            What::Item { paths: None, .. } => Err(Refusal::Unfinished(
                "The contexts that lose it are still being read.".to_owned(),
            )),
            _ => Ok(self.change()),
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
            What::Item { places, paths, .. } => {
                let read = paths.iter().flat_map(|it| &it.contexts);
                let names =
                    read.map(|(id, path)| (*id, path.names().map(ToString::to_string).collect()));
                Some(Expected::Placed {
                    places: places.clone(),
                    names: names.collect(),
                })
            }
            What::Chat {
                name,
                active,
                marks,
                ..
            } => Some(Expected::Chat {
                name: name.clone(),
                active: *active,
                waits: marks.waits,
            }),
        }
    }

    /// The names it still has to read.
    pub(crate) fn waits_for(&self) -> Option<Request> {
        let What::Item {
            id,
            places,
            paths,
            is_old,
            ..
        } = &self.what
        else {
            return None;
        };
        if paths.is_some() && !is_old {
            return None;
        }
        let first = places.iter().copied().take(NAMED).collect();
        Some(Request::Names(*id, first, Vec::new()))
    }

    /// Has the names of the contexts that lose it read again, once they were read.
    pub(crate) fn read_names_again(&mut self) {
        if let What::Item { paths, is_old, .. } = &mut self.what {
            *is_old = paths.is_some();
        }
    }

    /// Whether what it is of is in the context `id` and goes with that.
    pub(crate) fn goes_with(&self, id: ContextId) -> bool {
        matches!(&self.what, What::Chat { context, .. } if *context == id)
    }

    /// Whether the context `id` is one that it names, or is above one.
    pub(crate) fn names(&self, id: ContextId) -> bool {
        let What::Item { places, paths, .. } = &self.what else {
            return false;
        };
        let paths = paths.iter().flat_map(|it| &it.contexts);
        let mut paths = paths.flat_map(|(_, path)| path.contexts());
        places.contains(&id) || paths.any(|it| it.id() == id)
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
            self.news = Some(format!("It was {subject} until just now."));
            (*subject, *parent) = (now.clone(), is_in);
        }
        is_news
    }

    /// Takes the session as it is now, and whether a call in it `waits`, where anything says. What was read before that says
    /// nothing.
    pub(crate) fn see_chat(
        &mut self,
        now: &Session,
        mut seen: ChatMarks,
        waits: Option<bool>,
    ) -> bool {
        let What::Chat {
            id,
            name,
            active,
            marks,
            ..
        } = &mut self.what
        else {
            return false;
        };
        if now.id != *id || now.active < *active {
            return false;
        }
        let is_active = now.active != *active;
        // Where nothing says, it is as it was, unless something has happened: a call that waited is decided by then.
        seen.waits = waits.unwrap_or(marks.waits && !is_active);
        seen.place = seen.place.or_else(|| marks.place.clone());
        let news = match (&*name, &marks.place) {
            (before, _) if now.name != *before => match before {
                Some(before) => format!("It was called {} until just now.", shown(before)),
                None => "It has a name since just now.".to_owned(),
            },
            _ if seen.waits && !marks.waits => "A call in it has just begun to wait.".to_owned(),
            (_, Some(before)) if seen.place.as_ref() != Some(before) => {
                format!("It was in {before} until just now.")
            }
            _ if marks.waits && !seen.waits && !is_active => "No call in it waits now.".to_owned(),
            _ if is_active => "Something has just happened in it.".to_owned(),
            _ if seen != *marks => "More is known of it now.".to_owned(),
            _ => return false,
        };
        self.news = Some(news);
        (*name, *active, *marks) = (now.name.clone(), now.active, seen);
        true
    }

    /// Has it say what it does to a message that wasn't sent, as it is first asked.
    pub(crate) fn begin_unsent(&mut self, now: Unsent) {
        self.unsent = now;
    }

    /// Takes what it does to a message that wasn't sent. One that goes is still said to while its place is read again.
    pub(crate) fn see_unsent(&mut self, now: Unsent) -> bool {
        let is_news = now != self.unsent && (now, self.unsent) != (Unsent::MayGo, Unsent::Goes);
        if is_news {
            self.unsent = now;
            self.news = Some("What happens to a message you haven't sent has changed.".to_owned());
        }
        is_news
    }

    /// Takes the count that the service says a delete has to be confirmed with.
    pub(crate) fn see_count(&mut self, now: u64) {
        if let What::Context { descendants, .. } = &mut self.what {
            let before = std::mem::replace(descendants, now);
            // The first is asked for by trying, and is no change.
            self.news = (before > 0).then(|| format!("It had {} until just now.", counted(before)));
        }
    }

    /// Takes the contexts that the item is in now.
    pub(crate) fn see_places(&mut self, of: ItemId, now: &[ContextId]) -> bool {
        let What::Item {
            id,
            places,
            paths,
            is_old,
            ..
        } = &mut self.what
        else {
            return false;
        };
        let now = sorted(now);
        let is_news = *id == of && *places != now;
        if is_news {
            (*places, *paths, *is_old) = (now, None, false);
            self.news = Some("The contexts that it is in have changed.".to_owned());
        }
        is_news
    }

    /// Takes the names of the contexts that lose the item. One that can't be read now keeps the name it had.
    pub(crate) fn see_names(&mut self, now: &Names) -> bool {
        let was = self.losers();
        let What::Item { paths, is_old, .. } = &mut self.what else {
            return false;
        };
        *is_old = false;
        let old = paths.take().unwrap_or_default().contexts;
        let mut contexts = now.contexts.clone();
        let is_missing = |(id, _): &(ContextId, _)| !now.contexts.iter().any(|(own, _)| own == id);
        contexts.extend(old.into_iter().filter(is_missing));
        *paths = Some(Names {
            contexts,
            ..Names::default()
        });
        let is_news = was.is_some_and(|was| Some(was) != self.losers());
        if is_news {
            self.news = Some("A context that loses it has another name now.".to_owned());
        }
        is_news
    }

    /// Notes that it is gone ahead with, or that what changed is said otherwise.
    pub(crate) fn drop_news(&mut self) {
        self.news = None;
    }
}

/// Reads what became of a delete. Something that is gone wasn't deleted by this one; after one whose answer was lost
/// ([`Operation::was_done`]) it was deleted all the same, and any failure that doesn't say how things are leaves open whether
/// the first was done.
///
/// [`Operation::was_done`]: mikoshi_domain::operation::Operation::was_done
///
/// Where `is_gone`, the news that it is gone came before this answer. Then no answer means that it was done, for it was
/// asked for, and a refusal that somebody else did it.
pub(crate) fn became_of(
    target: Target,
    (follows_doubt, is_gone): (bool, bool),
    result: Result<Outcome, Trouble>,
) -> Result<Outcome, Trouble> {
    match result {
        Err(trouble) if is_gone => {
            if follows_doubt || trouble.may_be_done() {
                Ok(target.outcome())
            } else {
                Err(Trouble::Gone)
            }
        }
        Err(Trouble::Failed(error) | Trouble::NotSent(error))
            if target.operation().was_done(&error) =>
        {
            if follows_doubt {
                Ok(target.outcome())
            } else {
                Err(Trouble::Gone)
            }
        }
        Err(Trouble::Failed(error)) if follows_doubt && leaves_open(&error) => {
            Err(Trouble::Unsure(error))
        }
        Err(Trouble::NotSent(error)) if follows_doubt => Err(Trouble::Unsure(error)),
        result => result,
    }
}

/// Whether a refusal of a delete sent again leaves open whether the first was done. One that says how things are now
/// doesn't, as a conflict does, which only something that is there can be in.
pub(crate) fn leaves_open(error: &Error) -> bool {
    !is_unanswered(error) && !matches!(error, Error::Unconfirmed { .. }) && !error.is_conflict()
}

/// Whether a session is called as it was shown, and nothing has happened in it since, nor `waits` a call that wasn't told of.
pub(crate) fn is_untouched(
    session: &Session,
    is_waiting: bool,
    (name, active, waits): (Option<&str>, Timestamp, bool),
) -> bool {
    session.name.as_deref() == name && session.active == active && (waits || !is_waiting)
}

/// Whether a context is where and as it was shown.
pub(crate) fn is_as_shown(context: &Context, parent: ContextId, name: &str) -> bool {
    context.parent() == Some(parent) && context.name().as_str() == name
}

/// Whether each context whose names were shown has them still, as far as `now` has it.
pub(crate) fn are_named_the_same(shown: &[(ContextId, Vec<String>)], now: &Names) -> bool {
    shown.iter().all(|(id, names)| {
        let path = now.contexts.iter().find(|(own, _)| own == id);
        path.is_none_or(|(_, path)| {
            path.names()
                .map(ToString::to_string)
                .eq(names.iter().cloned())
        })
    })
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
        Target::Chat(..) => "the chat",
    };
    let name = name.unwrap_or(unnamed);
    match descendants {
        0 => format!("Deleted {name}."),
        count => format!("Deleted {name} and its {}.", counted(count)),
    }
}

/// What a person is told where `what` was gone before their change came. What isn't named here is a context.
pub(crate) fn was_gone(what: Option<Target>, name: Option<&str>) -> String {
    let unnamed = match what {
        Some(Target::Item(_)) => "The item",
        Some(Target::Chat(..)) => "The chat",
        _ => "The context",
    };
    format!("{} was gone already.", name.unwrap_or(unnamed))
}
