//! What a state waits for, and what comes back.

use std::fmt;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::time::Duration;

use mikoshi_domain::chat::answer::Update;
use mikoshi_domain::chat::{
    Conversation, Decided, Lasts, NewMessage, Queued, Session, Sought, SubagentTranscript,
    Transcript,
};
use mikoshi_domain::content::copy::{Handed, Step};
use mikoshi_domain::content::pdf::{Came, Page as Sheet};
use mikoshi_domain::content::recording::{Ear, Event};
use mikoshi_domain::content::{Asked, Preview};
use mikoshi_domain::contexts::{Context, Name, Path};
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::events;
use mikoshi_domain::id::{ContextId, ItemId, SessionId, SubagentId};
use mikoshi_domain::items::{IngestState, Item, ItemDetail};
use mikoshi_domain::rules::Rule;
use mikoshi_domain::search::{Matches, Query, Search, Semantic};
use mikoshi_domain::signals::Signal;
use mikoshi_domain::stages::Progress;
use mikoshi_domain::time::Timestamp;
use mikoshi_domain::uploads::{Cancelled, Now, Order, Sent};
use native_core::error::Error as ServiceError;
use native_core::page::{Page, PageRequest};
use native_core::problem::Problem;

use crate::command::{Address, Change, Refusal};
use crate::disk::Noted;
use crate::location::Location;
use crate::removal::{Target, deleted, was_gone};
use crate::rules::Ruled;
use crate::settings::Settings;
use crate::tree::TreeId;
use crate::uploads::UploadId;

/// A request that a state waits on, with the turn it was asked in. Each change that ends and each reload begins
/// another turn for every read, so one sent before it, whose answer may be older, can't answer what is asked
/// after it. An event from the service does that for the reads it makes old, one by one, so that those it
/// doesn't concern go on.
#[derive(Debug, Clone, PartialEq)]
pub struct Wait<R = Request> {
    /// The turn.
    pub turn: u64,
    /// The request.
    pub request: R,
    /// How soon it is sent.
    pub pace: Pace,
}

impl<R> Wait<R> {
    /// The same wait, for a module's request as the state's.
    pub fn map<S>(self, request: impl FnOnce(R) -> S) -> Wait<S> {
        Wait {
            turn: self.turn,
            request: request(self.request),
            pace: self.pace,
        }
    }
}

/// How soon a request is sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Pace {
    /// At once, since a person waits for it.
    #[default]
    Now,
    /// After a short rest, since an event asks for it and more may follow.
    Calm,
}

/// Something a state listens to, which gives many answers. Two with the same source are told apart by their
/// turn.
#[derive(Debug, Clone, PartialEq)]
pub struct Listen {
    /// The turn it was asked for in.
    pub turn: u64,
    /// What it listens to.
    pub source: Source,
}

/// What there is to listen to.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// What happens in the service.
    Events,
    /// The answer to a message. The session is made first for a [new](Address::New) one.
    Message(Address, NewMessage),
    /// The answer that goes on after a person's decisions.
    Decisions(ContextId, SessionId, Vec<Decided>),
    /// An upload, from this far on. Where there is a disk to keep notes on, it sends nothing of the file before a
    /// [`Request::Note`] was answered that holds the ticket it told of.
    Upload(UploadId, Order),
    /// Giving up an upload that came this far.
    Cancel(UploadId, Order),
    /// An item's content, to show, and who asked for it.
    Content(Box<Item>, Asked),
    /// An item's content, into this file.
    Save(Box<Item>, PathBuf),
    /// A copy of an item's content, for the person's system to open.
    Copy(Box<Item>),
    /// The page of a PDF that is drawn next, with nothing asked of the service.
    Page(Sheet),
    /// What a recording that is open tells next.
    Recording(Ear),
    /// How an item's ingest goes.
    Stages(ItemId),
    /// Every event of the relay's from now on.
    Signals,
}

impl Source {
    /// Whether it goes on for as long as someone listens, so that its end is nothing to wait for.
    pub fn is_endless(&self) -> bool {
        matches!(
            self,
            Self::Events | Self::Stages(_) | Self::Signals | Self::Recording(_)
        )
    }
}

/// What a [`Source`] gives, one piece at a time.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// From [`Source::Events`].
    Events(events::Heard),
    /// The session for a message was made. What becomes of the message follows.
    Made(Session),
    /// The message has to wait, and that is all.
    Queued(Queued),
    /// The answer has started, and its updates follow.
    Started,
    /// The next update. [`Update::Ended`] is the last.
    Update(Update),
    /// The message or the decisions weren't sent, or may not have been.
    Refused(Trouble),
    /// The work on an upload began, at this moment. How it stands follows.
    Began(Timestamp),
    /// How an upload stands. The next takes the place of one that wasn't heard yet.
    Upload(Now),
    /// All of the upload is with the service, and in its context where that is there still, and that is all.
    Sent(Sent),
    /// The upload was given up, and that is all.
    Cancelled(Cancelled),
    /// How many bytes of the content have come. The next takes the place of one that wasn't heard yet.
    Read(u64),
    /// The content, and that is all.
    Preview(Preview),
    /// What came of drawing a page, and that is all.
    Page(Came),
    /// What the recording told, and that is all.
    Recording(Event),
    /// The content is on the disk, and that is all.
    Saved(PathBuf),
    /// How far opening a copy is. The next takes the place of one that wasn't heard yet.
    Copy(Step),
    /// What came of opening a copy, and that is all.
    Handed(Handed),
    /// From [`Source::Stages`].
    Stage(events::Heard<Progress>),
    /// From [`Source::Signals`], and when it arrived.
    Signal(events::Heard<Signal>, Timestamp),
    /// An upload, the content, a save, or a copy went wrong, and that is all.
    Failed(Error),
    /// The work for it ended early, so anything may have followed.
    Lost,
}

/// Something to ask the service for, or the clock, as plain data.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// The way down to the selected context.
    Path(ContextId),
    /// A page of a context's children, for a tree.
    Children(TreeId, ContextId, PageRequest),
    /// A page of the items a context covers.
    Covered(ContextId, PageRequest),
    /// One item.
    Item(ItemId),
    /// The names of the contexts and items an item's origin links to.
    Names(ItemId, Vec<ContextId>, Vec<ItemId>),
    /// The names of the items that a session cites.
    Cited(Vec<ItemId>),
    /// What the first item over a content is called.
    ContentName(Sha256),
    /// A search.
    Search(Search),
    /// A page of a context's chat sessions.
    Sessions(ContextId, PageRequest),
    /// A page of every context's chats, or of those that are looked for.
    Conversations(Sought, PageRequest),
    /// A chat session with everything in it.
    Session(ContextId, SessionId),
    /// What a sub-agent of a session did.
    Subagent(ContextId, SessionId, SubagentId),
    /// The analyses that the answer of one turn of a session was saved as.
    SavedAs(ContextId, SessionId, u32),
    /// The tool rules that hold in a context.
    Rules(ContextId),
    /// Note on this machine how far an upload is, or, with nothing to note, drop what is noted.
    Note(UploadId, Option<Box<Noted>>),
    /// Keep on this machine that the client is here, for the next time this service is used.
    Place(Location),
    /// Keep these choices on this machine.
    Settings(crate::settings::Request),
    /// Only that this much time goes by. A state has no clock of its own, so it waits for time as for anything else.
    Pause(Duration),
    /// A change, with how what it is about has to be for it, where that was said.
    Change(Change, Option<Expected>),
}

/// How what a change is about has to be right before it is sent. Where it is otherwise, nothing is.
#[derive(Debug, Clone, PartialEq)]
pub enum Expected {
    /// The context as the change that an undo takes back left it. When it is otherwise now, someone else has changed it
    /// since, and taking ours back would undo theirs.
    Left(Context),
    /// The context to delete as the person was shown it.
    Shown {
        /// The context it is in.
        parent: ContextId,
        /// Its name.
        name: String,
    },
    /// The contexts that lose the item to delete, as the person was shown them.
    Placed {
        /// All of them, in order.
        places: Vec<ContextId>,
        /// The names down to each that was shown by them.
        names: Vec<(ContextId, Vec<String>)>,
    },
    /// The session to delete as the person was shown it.
    Chat {
        /// What it was called, if anything.
        name: Option<String>,
        /// When something had last happened in it.
        active: Timestamp,
        /// Whether they were told that a call in it waits for a decision.
        waits: bool,
    },
}

/// What became of the [`Request`] of the same name.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// For [`Request::Path`].
    Path(Result<Path, Error>),
    /// For [`Request::Children`].
    Children(Result<Page<Entry<Context, ContextId>>, Error>),
    /// For [`Request::Covered`].
    Covered(Result<Covered, Error>),
    /// For [`Request::Item`].
    Item(Box<Result<ItemDetail, Error>>),
    /// For [`Request::Names`] and [`Request::Cited`]. A name that can't be read is left out, and what is
    /// [gone](Names::gone) is said to be.
    Names(Names),
    /// For [`Request::ContentName`]: `None` where no item is over it.
    ContentName(Result<Option<String>, Error>),
    /// For [`Request::Search`].
    Search(Result<Found, Error>),
    /// For [`Request::Sessions`].
    Sessions(Result<Page<Entry<Session, SessionId>>, Error>),
    /// For [`Request::Conversations`].
    Conversations(Result<Page<Entry<Conversation, SessionId>>, Error>),
    /// For [`Request::Session`].
    Session(Box<Result<Transcript, Error>>),
    /// For [`Request::Subagent`].
    Subagent(Box<Result<SubagentTranscript, Error>>),
    /// For [`Request::SavedAs`], each with its name, the newest first.
    SavedAs(Result<Vec<(ItemId, String)>, Error>),
    /// For [`Request::Rules`].
    Rules(Box<Result<Ruled, Error>>),
    /// For [`Request::Note`].
    Note(Result<(), Error>),
    /// For [`Request::Place`].
    Place(Result<(), Error>),
    /// For [`Request::Settings`]: all there is by now, or `None` when nothing is kept.
    Settings(Result<Option<Settings>, Error>),
    /// For [`Request::Pause`]: the time is over.
    Paused,
    /// For [`Request::Change`].
    Change(Result<Outcome, Trouble>),
}

impl Request {
    /// The answer that says it failed.
    pub fn failed(&self, error: Error) -> Answer {
        match self {
            Self::Path(_) => Answer::Path(Err(error)),
            Self::Children(..) => Answer::Children(Err(error)),
            Self::Covered(..) => Answer::Covered(Err(error)),
            Self::Item(_) => Answer::Item(Box::new(Err(error))),
            Self::Names(..) | Self::Cited(_) => Answer::Names(Names::default()),
            Self::ContentName(_) => Answer::ContentName(Err(error)),
            Self::Search(_) => Answer::Search(Err(error)),
            Self::Sessions(..) => Answer::Sessions(Err(error)),
            Self::Conversations(..) => Answer::Conversations(Err(error)),
            Self::Session(..) => Answer::Session(Box::new(Err(error))),
            Self::Subagent(..) => Answer::Subagent(Box::new(Err(error))),
            Self::SavedAs(..) => Answer::SavedAs(Err(error)),
            Self::Rules(_) => Answer::Rules(Box::new(Err(error))),
            Self::Note(..) => Answer::Note(Err(error)),
            Self::Place(_) => Answer::Place(Err(error)),
            Self::Settings(_) => Answer::Settings(Err(error)),
            // Nobody can wait for it any longer.
            Self::Pause(_) => Answer::Paused,
            Self::Change(..) => Answer::Change(Err(Trouble::Failed(error))),
        }
    }

    /// The answer when the work for it ended without one. A change may have been done by then.
    pub fn died(&self) -> Answer {
        match self {
            Self::Change(..) => Answer::Change(Err(Trouble::Died)),
            _ => self.failed(Error::Service(ServiceError::Ended)),
        }
    }
}

/// A page of the items a context covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Covered {
    /// The items, in order, with one that can't be read in its place.
    pub page: Page<Entry<Item, ItemId>>,
    /// Where each is placed, beside it: the names from below the root down to a context below the one that
    /// shows, or `None` when the item is in that one itself, or only a filter selects it.
    pub below: Vec<Option<Vec<Name>>>,
}

impl Covered {
    /// The page's number, counted from 1.
    pub fn number(&self) -> NonZeroU64 {
        self.page
            .page
            .and_then(NonZeroU64::new)
            .unwrap_or(NonZeroU64::MIN)
    }

    /// Which page it is, among those there are.
    pub fn paging(&self) -> Paging {
        Paging {
            number: self.number(),
            size: self.page.size,
            total: self.page.total,
            has_more: self.page.more,
        }
    }

    /// The last page there is, where this one is beyond it and so has nothing.
    pub(crate) fn last_instead(&self) -> Option<NonZeroU64> {
        let last = self.paging().pages()?;
        (self.page.items.is_empty() && self.number() > last).then_some(last)
    }

    /// The first and the last of the items that show, counted from 1 among all there are, and how many those are. `None`
    /// where none show, or the service doesn't say how many there are.
    pub fn range(&self) -> Option<(u64, u64, u64)> {
        let total = self.page.total.filter(|_| !self.page.items.is_empty())?;
        let (number, size) = (self.number().get(), self.page.size.try_into().ok()?);
        let first = (number - 1).saturating_mul(size).saturating_add(1);
        let last = number.saturating_mul(size).min(total);
        (size > 0).then_some((first.min(total), last, total))
    }
}

/// Which page of the items is asked for or shows, among those there are, as the foot of their list says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paging {
    /// Its number, counted from 1.
    pub number: NonZeroU64,
    /// How many items a page has at the most.
    pub size: usize,
    /// How many items there are, where the service says so.
    pub total: Option<u64>,
    /// Whether another page follows.
    pub has_more: bool,
}

impl Paging {
    /// How many pages there are, one at the least, where the service says how many items.
    pub fn pages(&self) -> Option<NonZeroU64> {
        let size = NonZeroU64::new(self.size.try_into().ok()?)?;
        NonZeroU64::new(self.total?.div_ceil(size.get()).max(1))
    }

    /// The page that Previous goes to: the one before, or the last there is where this one is beyond the end.
    pub fn previous(&self) -> Option<NonZeroU64> {
        let before = NonZeroU64::new(self.number.get() - 1)?;
        Some(self.pages().map_or(before, |last| before.min(last)))
    }
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What was asked, which isn't always what is being asked now: what a view shows stays until the next answer is there.
    pub query: Query,
    /// The matches.
    pub matches: Matches,
    /// Whether they were also ranked by meaning.
    pub semantic: Semantic,
}

/// Names by id, to label links with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    /// The way down to each context.
    pub contexts: Vec<(ContextId, Path)>,
    /// Each item's name.
    pub items: Vec<(ItemId, String)>,
    /// What the service doesn't have any more.
    pub gone: Gone,
}

/// What was asked for by its id and is gone, which is known of it, unlike of what couldn't be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gone {
    /// The contexts.
    pub contexts: Vec<ContextId>,
    /// The items.
    pub items: Vec<ItemId>,
}

/// What a change did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// It made this context.
    Created(Context),
    /// It renamed or moved a context.
    Altered {
        /// The context as it was, read just before.
        before: Context,
        /// The context as it is.
        after: Context,
    },
    /// It deleted the context, and those below it.
    Deleted,
    /// It deleted the item.
    ItemDeleted,
    /// It started the ingest again, which is now in this state.
    Retried(IngestState),
    /// It marked the session as saved, or took the mark away.
    SessionSaved(bool),
    /// It deleted the session.
    SessionDeleted,
    /// It saved the answer as this item.
    AnswerSaved(Box<Item>),
    /// It added this rule.
    RuleAdded(Box<Rule>),
    /// It removed the rule.
    RuleRemoved,
}

/// What became of a change, to announce it or to print it.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The change.
    pub change: Change,
    /// What it did, or why it did nothing.
    pub result: Result<Outcome, Trouble>,
    /// What it is about, by name, where that is known.
    pub name: Option<String>,
    /// What there is to say of it, where that is more than its own words: what the line says that offered to take a change back,
    /// where this did so and the line shows still, or how long the service keeps a session that is no longer saved.
    pub said: Option<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(said) = &self.said {
            return f.write_str(said);
        }
        match &self.result {
            Ok(Outcome::Created(context)) => write!(f, "Created {}.", context.name()),
            Ok(Outcome::Altered { before, after }) if before.name() != after.name() => {
                write!(f, "Renamed {} to {}.", before.name(), after.name())
            }
            Ok(Outcome::Altered { before, after }) if before.parent() != after.parent() => {
                write!(f, "Moved {}.", after.name())
            }
            // As after a change whose answer was lost, and that a person sends again.
            Ok(Outcome::Altered { after, .. }) => match &self.change {
                Change::RenameContext(..) => write!(f, "It is called {} already.", after.name()),
                _ => write!(f, "{} is there already.", after.name()),
            },
            Ok(Outcome::Deleted | Outcome::ItemDeleted | Outcome::SessionDeleted) => {
                let descendants = match &self.change {
                    Change::DeleteContext { descendants, .. } => *descendants,
                    _ => 0,
                };
                let name = self.name.as_deref();
                let told = Target::of(&self.change).map(|it| deleted(it, name, descendants));
                f.write_str(&told.unwrap_or_default())
            }
            Ok(Outcome::Retried(state)) => {
                let of = self.name.iter().map(|name| format!(" of {name}"));
                let of: String = of.collect();
                write!(f, "The ingest{of} is {}.", state.as_str())
            }
            Ok(Outcome::SessionSaved(is_saved)) => {
                f.write_str(&session_saved(*is_saved, Lasts::UntilDeleted))
            }
            Ok(Outcome::AnswerSaved(item)) => match &self.change {
                Change::SaveAnswer { seq, .. } => f.write_str(&answer_saved(*seq, &item.name)),
                _ => write!(f, "Saved {}.", item.name),
            },
            Ok(Outcome::RuleAdded(rule)) => match &self.name {
                Some(name) => write!(f, "Added the rule {name}."),
                None => write!(f, "Added a rule for {}.", rule.tool),
            },
            Ok(Outcome::RuleRemoved) => match &self.name {
                Some(name) => write!(f, "Removed the rule {name}."),
                None => f.write_str("Removed the rule."),
            },
            Err(Trouble::Gone) => {
                let what = Target::of(&self.change);
                f.write_str(&was_gone(what, self.name.as_deref()))
            }
            // Which one, since a dialog has them all.
            Err(trouble) => match &self.change {
                Change::SaveAnswer { seq, .. } => f.write_str(&saving_answer(*seq, trouble)),
                _ => trouble.fmt(f),
            },
        }
    }
}

/// Some calls, as they are named together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calls {
    /// How many.
    pub count: usize,
    /// The tools they are of, each once.
    pub tools: String,
}

/// Why a change wasn't done, or may not have been.
#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// The service refused it, or no answer came that shows that, and then it [may have been
    /// done](Self::may_be_done).
    Failed(Error),
    /// No answer came to a delete, and the person's next try failed too, either the delete itself or the read before it.
    /// The first may have been done.
    Unsure(Error),
    /// What has to be read first couldn't be, so nothing was sent.
    NotSent(Error),
    /// The session that a message was to start got no answer that can be read. The message wasn't sent, and the
    /// session may have been made all the same, with nothing in it.
    NotMade(Error),
    /// Someone else has changed the context since, so it was left as it is.
    Changed {
        /// The context as it is.
        now: Context,
    },
    /// Someone else has placed the item in other contexts since, or named one of them otherwise, so it was left as it is.
    PlacedAnew {
        /// The contexts it is in.
        now: Vec<ContextId>,
        /// The way down to each of those that were compared, where they are the same contexts.
        names: Names,
    },
    /// The session has another name since, or something has happened in it, or a call waits in it that nobody told of. So it
    /// was left as it is.
    ChatChanged {
        /// The session as it is.
        now: Box<Session>,
        /// Whether a call in it waits for a decision.
        waits: bool,
        /// Whether that is what nobody told of.
        is_untold: bool,
    },
    /// What it was about is gone, and not by an earlier try of this client's.
    Gone,
    /// The context that it was to put something in is gone.
    NoPlace {
        /// What that was called, by the way down to it, or its id.
        name: String,
    },
    /// What was chosen in a dialog's tree isn't there any more.
    ChoiceLost {
        /// What it was called, by the way down to it.
        name: String,
    },
    /// No answer came to a rename, and the context has another name than it was to have.
    NotRenamed {
        /// What it is called.
        now: Name,
    },
    /// No answer came to a move, and the context isn't where it was to be.
    NotMoved,
    /// No answer came to a create, and there is a context by that name where it was to be.
    MaybeMade {
        /// The name.
        name: Name,
    },
    /// The rule to remove was gone already.
    RuleGone,
    /// No answer came as a rule was added, and it isn't on the context.
    NotAdded {
        /// The rule, as `rule_called` says it.
        rule: String,
    },
    /// No answer came as a rule was removed, and it is on the context still.
    NotRemoved {
        /// The same.
        rule: String,
    },
    /// No answer came as a session was saved or unsaved, and it is as it was.
    NotKept {
        /// Whether it was to be saved.
        is_saved: bool,
    },
    /// No answer came as what the agent said was saved, and there is no analysis of it.
    NotSaved,
    /// No answer came as something was to be kept of a chat, and the look for it failed for now.
    NotLooked(Error),
    /// The same, and no other look can say more. So nothing holds back another try.
    CannotTell(Error),
    /// The work ended before its answer, so it may have been done.
    Died,
    /// The session that it was written in is gone, before it was sent.
    NoSession,
    /// It was only written, in a session that was gone for a while.
    OnlyWritten,
    /// A message that nobody knew of did arrive. What came back to its draft was changed since, so that is still there.
    Arrived,
    /// The answer that decisions started was cut off before it said that the service has them.
    NotSaid,
    /// Decisions of which nobody knew don't seem to have arrived: the calls waited still at every look.
    NotDecided,
    /// The calls that a person had chosen on don't wait any more, and what they chose wasn't sent. Who decided them can't be
    /// known: another client, or a message of the person's own, which has the service deny them.
    WaitNoMore,
    /// The calls don't wait any more, and what the person chose may have arrived. Whether that decided them can't be known.
    /// Another call may wait by now where this is said, of the same tool even.
    DecidedUnclear {
        /// Those on which a choice may have arrived.
        sent: Calls,
        /// Those that went with them, on which what was chosen wasn't sent.
        unsent: Calls,
    },
    /// What an approval for always would add is no longer what the person was told as they ticked it, so it is one for once
    /// again.
    AlwaysOtherwise {
        /// The tools of these calls.
        tools: String,
        /// What was said of the choices before, which is so still, as when one read tells both.
        before: Option<Box<Trouble>>,
    },
    /// A call that a person had chosen on has become another.
    AskChanged,
    /// The calls were read again before the decisions went, and this kept them back.
    Withheld(Refusal),
    /// The same, where that read brought another word, which is of something earlier and doesn't say it.
    WithheldToo(Box<Trouble>),
}

impl Trouble {
    /// Why a session for a first message wasn't made: the service's refusal, or that nobody knows.
    pub(crate) fn of_new_session(error: Error) -> Self {
        let refused = Self::Failed(error);
        match refused {
            Self::Failed(error) if Self::Failed(error.clone()).may_be_done() => {
                Self::NotMade(error)
            }
            refused => refused,
        }
    }

    /// Whether nobody knows if the change was done, and it may still be found out. It is known of one that [arrived](Self::Arrived).
    ///
    /// Only a refusal shows that a change wasn't done: a status of 400 to 499, which says so whoever sends it, and the
    /// service's own 503 that says why, since it does so before it begins. Any other failure may come after the change.
    /// What stands before the service sends 502 and 504 once it has passed a request on. The service answers 500 to
    /// what it didn't expect, and a bare 503 to a lost database, and either can happen as it stores the change.
    pub fn may_be_done(&self) -> bool {
        match self {
            Self::Failed(error) => {
                let is_unread = matches!(
                    error,
                    Error::Service(
                        ServiceError::Decode {
                            status: 200..=299,
                            ..
                        } | ServiceError::TooLarge { .. }
                    )
                );
                let has_failed = matches!(error, Error::Service(ServiceError::Refused(problem))
                    if problem.status >= 500 && !says_why(problem));
                is_unread || has_failed || is_unanswered(error)
            }
            Self::Unsure(_)
            | Self::Died
            | Self::NotSaid
            | Self::MaybeMade { .. }
            | Self::NotLooked(_) => true,
            Self::NotSent(_)
            | Self::NotMade(_)
            | Self::Changed { .. }
            | Self::PlacedAnew { .. }
            | Self::ChatChanged { .. }
            | Self::Gone
            | Self::NoPlace { .. }
            | Self::ChoiceLost { .. }
            | Self::NotRenamed { .. }
            | Self::NotMoved
            | Self::NoSession
            | Self::OnlyWritten
            | Self::RuleGone
            | Self::NotAdded { .. }
            | Self::NotRemoved { .. }
            | Self::NotKept { .. }
            | Self::NotSaved
            | Self::CannotTell(_)
            | Self::NotDecided
            | Self::WaitNoMore
            | Self::DecidedUnclear { .. }
            | Self::AlwaysOtherwise { .. }
            | Self::AskChanged
            | Self::Withheld(_)
            | Self::WithheldToo(_)
            | Self::Arrived => false,
        }
    }

    /// Whether the same change can still be done later, as far as anyone knows.
    pub(crate) fn may_pass(&self) -> bool {
        let is_passing = matches!(self, Self::Failed(error) | Self::NotSent(error) | Self::NotMade(error) if error.is_transient());
        is_passing || self.may_be_done()
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.tell("been done", f)
    }
}

/// A [`Trouble`] of a message, in the words for one.
struct OfMessage<'a>(&'a Trouble);

impl fmt::Display for OfMessage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.tell("arrived", f)
    }
}

impl Trouble {
    /// The same of a message, which may have arrived where a change may have been done.
    pub fn of_message(&self) -> String {
        OfMessage(self).to_string()
    }

    /// The same of decisions on calls.
    pub fn of_decisions(&self) -> String {
        match self {
            Self::Failed(error) if is_unanswered(error) => {
                format!("No answer came to your decisions, so they may have arrived. {error}")
            }
            Self::Failed(error) if self.may_be_done() => {
                format!("Your decisions may have arrived. {error}")
            }
            Self::Died => {
                "Your decisions may have arrived: what was sending them ended early.".to_owned()
            }
            Self::NoSession => "The session is gone, so your decisions weren't sent.".to_owned(),
            _ => self.of_message(),
        }
    }

    /// Whether it says that decisions which a person has just sent didn't go.
    pub(crate) fn says_withheld(&self) -> bool {
        match self {
            Self::WaitNoMore
            | Self::AskChanged
            | Self::Withheld(_)
            | Self::WithheldToo(_)
            | Self::AlwaysOtherwise { before: None, .. } => true,
            Self::AlwaysOtherwise {
                before: Some(before),
                ..
            } => before.says_withheld(),
            _ => false,
        }
    }

    /// Says it, with what may have happened to it all the same.
    fn tell(&self, happened: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(error) if is_unanswered(error) => {
                write!(f, "No answer came, so it may have {happened}. {error}")
            }
            Self::Failed(error) if self.may_be_done() => {
                write!(f, "It may have {happened}. {error}")
            }
            Self::Failed(error) => fmt::Display::fmt(error, f),
            Self::Unsure(error) => {
                // The error is the second try's. Of the first it is known only that it may have been done.
                write!(
                    f,
                    "It may have {happened}. Trying again failed. {error}"
                )
            }
            Self::NotSent(error) => write!(f, "Nothing was changed. {error}"),
            Self::NotMade(error) if !is_unanswered(error) => write!(
                f,
                "Your message wasn't sent, but an empty session may have been made. {error}"
            ),
            Self::NotMade(error) => write!(
                f,
                "Your message wasn't sent. No answer came, so an empty session may have been made. {error}"
            ),
            Self::Changed { now } => {
                write!(
                    f,
                    "Someone else has changed {} since, so it was left as it is.",
                    now.name()
                )
            }
            Self::PlacedAnew { .. } => f.write_str(
                "Someone else has changed the contexts it is in since, so it was left as it is.",
            ),
            // The question over it says so.
            Self::ChatChanged {
                is_untold: true, ..
            } => {
                f.write_str("A call in it waits for a decision, so it was left as it is.")
            }
            Self::ChatChanged { .. } => f.write_str(
                "It has another name since, or something has happened in it, so it was left as it is.",
            ),
            Self::Gone => f.write_str("It was gone already."),
            Self::NoPlace { name } => f.write_str(&is_gone(name)),
            Self::ChoiceLost { name } => write!(
                f,
                "{name} isn't there any more: it was moved, renamed or deleted. Choose again."
            ),
            Self::NotRenamed { now } => write!(
                f,
                "No answer came, but it is called {now}, so it wasn't renamed. You can try again."
            ),
            Self::NotMoved => f.write_str(
                "No answer came, but it isn't in the context you chose, so it wasn't moved. You can try again.",
            ),
            Self::RuleGone => f.write_str("That rule was gone already."),
            Self::NotAdded { rule } => write!(
                f,
                "No answer came, but {rule} isn't on the context, so it wasn't added. You can try again."
            ),
            Self::NotRemoved { rule } => write!(
                f,
                "No answer came, but {rule} is still on the context, so it wasn't removed. You can try again."
            ),
            Self::NotKept { is_saved: true } => {
                f.write_str("No answer came, but it isn't saved. You can try again.")
            }
            Self::NotKept { is_saved: false } => {
                f.write_str("No answer came, but it is still saved. You can try again.")
            }
            Self::NotSaved => f.write_str(
                "No answer came, but there is no analysis of it, so it wasn't saved yet. You can try again.",
            ),
            Self::NotLooked(error) => write!(
                f,
                "No answer came, so it may have {happened}. Finding out failed. {error} That is tried again once the connection comes back, or when you reload."
            ),
            Self::CannotTell(error) if error.is_gone() => f.write_str(
                "No answer came, and what became of it can't be found out: the session is gone.",
            ),
            Self::CannotTell(error) => write!(
                f,
                "No answer came, and what became of it can't be found out. {error} Trying again may do it twice."
            ),
            Self::MaybeMade { name } => write!(
                f,
                "No answer came, but there is a context called {name} there now. It may be the one just made."
            ),
            Self::NoSession => f.write_str("The session is gone, so this wasn't sent."),
            Self::OnlyWritten => f.write_str("You wrote this before, and didn't send it."),
            Self::Arrived => {
                f.write_str("Your message did arrive. What is written here now wasn't sent.")
            }
            Self::NotSaid => f.write_str(
                "The answer stopped before it said whether your decisions were taken.",
            ),
            Self::NotDecided => f.write_str(
                "The calls still waited each time the session was read, so your decisions don't seem to have arrived. One that you approved may have run all the same. You can send your choices again.",
            ),
            Self::WaitNoMore => f.write_str(
                "The calls you had chosen on wait no more. What you chose wasn't sent.",
            ),
            Self::DecidedUnclear { sent, unsent } => {
                let tools = &sent.tools;
                if sent.count == 1 {
                    write!(
                        f,
                        "The earlier call of {tools} waits no more. Whether your choice decided it isn't known."
                    )?;
                } else {
                    write!(
                        f,
                        "The earlier calls of {tools} wait no more. Whether your choices decided them isn't known."
                    )?;
                }
                let tools = &unsent.tools;
                match unsent.count {
                    0 => Ok(()),
                    1 => write!(f, " What you chose on one more, of {tools}, wasn't sent."),
                    count => write!(f, " What you chose on {count} more, of {tools}, wasn't sent."),
                }
            }
            Self::AlwaysOtherwise { tools, before } => {
                if let Some(before) = before {
                    write!(f, "{before} ")?;
                }
                write!(
                    f,
                    "What \u{201c}Always allow {tools}\u{201d} would add isn't what it was as you ticked it, so that was taken back."
                )?;
                // What was said before may be of something that was.
                if before.is_none() {
                    f.write_str(" Nothing was sent.")?;
                }
                f.write_str(" Look at it again.")
            }
            Self::AskChanged => f.write_str(
                "A call you had chosen on has changed since. Nothing was sent. Look at it again.",
            ),
            Self::Withheld(why) => write!(f, "Your decisions weren't sent. {why}"),
            Self::WithheldToo(other) => {
                write!(f, "{} What you sent just now didn't go.", other.of_decisions())
            }
            Self::Died => write!(f, "The work for it ended early, so it may have {happened}."),
        }
    }
}

/// What a person is told of a session that was saved, or is no longer. What the service does then, they are told as they do
/// it: that is no loss yet, and doing it again takes it back.
pub(crate) fn session_saved(is_saved: bool, lasts: Lasts) -> String {
    match when_deleted(lasts) {
        _ if is_saved => "Saved the session.".to_owned(),
        None => "The session is no longer saved.".to_owned(),
        Some(when) => {
            format!("The session is no longer saved. The server deletes it {when}.")
        }
    }
}

/// What becomes of a session that isn't saved, and of one that is, which the control that saves it says of itself.
pub(crate) fn becomes_of(is_saved: bool, lasts: Lasts) -> String {
    match when_deleted(lasts) {
        None => "the server keeps it until it is deleted, saved or not".to_owned(),
        Some(when) if is_saved => {
            format!("the server keeps it; once unsaved, it is deleted {when}")
        }
        Some(when) => format!("until it is saved, the server deletes it {when}"),
    }
}

/// When the service deletes a session that isn't saved, or `None` where a person alone deletes one. An older service, which
/// does, counts from what it moves a session's `active_at` for: a message, a turn of the answer, and an unsave. To read it
/// counts for nothing, nor does saving an answer. It says nowhere how many days it was set to.
fn when_deleted(lasts: Lasts) -> Option<String> {
    // The moment that one names is that of a session as it was read, and moves with each message.
    (lasts != Lasts::UntilDeleted).then(|| {
        format!(
            "{} days after its last message or its unsaving, unless the server is set otherwise",
            Session::IDLE_DAYS
        )
    })
}

/// What a person is told of the answer of a turn that was saved: as what, and where that is found from the session.
pub(crate) fn answer_saved(seq: u32, name: &str) -> String {
    format!("Answer {seq} is saved as {name}. The link to it is under Answers.")
}

/// What went wrong as the answer of a turn was saved, with which one: a dialog has them all.
pub(crate) fn saving_answer(seq: u32, trouble: impl fmt::Display) -> String {
    format!("Saving answer {seq}: {trouble}")
}

/// What a rule is called in a sentence, by what it says where that is known.
pub(crate) fn rule_called(name: Option<&str>) -> String {
    name.map_or_else(|| "the rule".to_owned(), |name| format!("the rule {name}"))
}

/// What a person is told of a context that was deleted while they were to use it. By whom can't be known.
pub(crate) fn is_gone(name: &str) -> String {
    format!("{name} is gone: it was deleted.")
}

/// Whether the service itself says why it won't do anything now. Its own problems name their `instance`.
fn says_why(problem: &Problem) -> bool {
    let is_own = problem.member::<String>("instance").is_some();
    problem.status == 503 && is_own && problem.detail.is_some()
}

/// Whether nothing came back.
pub(crate) fn is_unanswered(error: &Error) -> bool {
    matches!(
        error,
        Error::Service(ServiceError::Network(_) | ServiceError::Timeout | ServiceError::Ended)
    )
}

impl From<Error> for Trouble {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}
