//! The made-up service's contexts, and its answers to what the state asks of them.

use crate::item::Held;
use crate::keeping::Keeping;
use crate::rules::{Kept, Ruling};
use crate::search::Went;
use crate::session::{self, Talk};
use mikoshi_domain::chat::{Conversation, Session, Sought};
use mikoshi_domain::contexts::{Contents, Context, ContextParts, Name, NewContext, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId};
use mikoshi_domain::items::IngestState;
use mikoshi_fixture::answers::item;
use mikoshi_fixture::chat::{SESSION, conversation, numbered, session as listed};
use mikoshi_state::command::Change;
use mikoshi_state::request::{Answer, Covered, Outcome, Request, Trouble};
use native_core::error::Error as ServiceError;
use native_core::page::{At, Page};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// How many children the service sends at once.
const PAGE: usize = 50;

/// A page of a context's children, or why it can't be read.
type Children = Result<Page<Entry<Context, ContextId>>, Error>;

/// What the made-up service has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    /// A tree as a person would have it, with one context that is slow to read and one that fails.
    Some,
    /// The same, opened on a context three pages down, [`DEEP`].
    Deep,
    /// This many contexts in all, read at once.
    Many(u64),
    /// Nothing but the root.
    Empty,
    /// It never answers.
    Silent,
    /// It can't be reached, the first time.
    Broken,
}

/// The contexts: each one's id, which it's in, and its name. A name that ends in `?` is a query's.
const SOME: [(u64, u64, &str); 17] = [
    (1, 0, "Agreements"),
    (2, 0, "Invoices"),
    (3, 0, "Waiting for a signature?"),
    (4, 0, "Slow to read"),
    (5, 0, "Fails to read"),
    (6, 0, "Nothing in it"),
    (7, 1, "Carriers"),
    (8, 1, "Warehouses"),
    (9, 1, "Customs"),
    (10, 7, "Northern route"),
    (11, 7, "Coast"),
    (
        12,
        8,
        "The agreements with every warehouse between the harbor and the border, with their amendments",
    ),
    (
        13,
        8,
        "Lagervereinbarungen-und-Zusatzvereinbarungen-für-Gefahrgut-im-Nordhafen",
    ),
    (14, 8, "東京倉庫との契約"),
    (15, 13, "2025"),
    (16, 15, "Signed"),
    (17, 16, "Scans"),
];
/// The one with more children than a page.
const LONG: u64 = 2;
/// The context [`Stock::Deep`] opens on, among the children of [`LONG`], past its first pages.
pub const DEEP: u64 = 220;
const SLOW: u64 = 4;
const FAILS: u64 = 5;
/// The number of the first one that is made here.
const MADE: u64 = 900_000;

/// What the items are: the name of each, how it ends, and its media type.
const KINDS: [(&str, &str, &str); 9] = [
    ("Waybill", "pdf", "application/pdf"),
    ("Lagervereinbarung", "pdf", "application/pdf"),
    ("東京倉庫との契約", "pdf", "application/pdf"),
    ("Weights and tolls of", "csv", "text/csv"),
    ("Interview with the harbor master in", "wav", "audio/wav"),
    ("The quay in", "jpg", "image/jpeg"),
    ("What the terms agree on since", "md", "text/markdown"),
    ("Loading at the second berth in", "mp4", "video/mp4"),
    ("Keys of", "bin", "application/octet-stream"),
];

/// A page of a list of twice as many items: more than a phone shows, and for a bench as many as a page has at the most. All are
/// complete but for one of each other way, and of several kinds.
fn items(talk: Talk) -> Option<Covered> {
    let count = if matches!(talk, Talk::Many(_)) {
        100
    } else {
        12
    };
    let items = (0..count).map(|at| {
        let id = format!("00000000-0000-0000-0001-{at:012}");
        let (called, end, media_type) = KINDS[at % KINDS.len()];
        let own = item(&id, &format!("{called} {}.{end}", 1900 + at));
        let own = own.replace("application/pdf", media_type);
        let own = if end == "md" {
            own.replace(r#""file""#, r#""analysis""#)
        } else {
            own
        };
        let own = match at {
            1 => own.replace("completed", "running"),
            4 => own.replace("completed", "failed"),
            _ => own,
        };
        Some(Ok(serde_json::from_str(&own).ok()?))
    });
    Some(Covered {
        page: Page {
            items: items.collect::<Option<_>>()?,
            size: count,
            more: true,
            next: None,
            page: Some(1),
            total: Some(2 * count as u64),
        },
        below: vec![None; count],
    })
}

/// A page of the chats of a context, of which one is saved.
fn chats() -> Option<Page<Entry<Session, SessionId>>> {
    let chats = (1..=8).map(|at| {
        let day = |json: String| json.replace("-12-19T", &format!("-12-{:02}T", 20 - at));
        let own = day(listed(&numbered(at)));
        let own = if at == 2 {
            own.replace(r#""saved":false"#, r#""saved":true"#)
        } else {
            own
        };
        Some(Ok(serde_json::from_str(&own).ok()?))
    });
    Some(Page {
        items: chats.collect::<Option<_>>()?,
        size: 20,
        more: true,
        next: Some("after".to_owned()),
        page: None,
        total: None,
    })
}

/// The chats of every context: what each began with, its context, and whether it waits for a decision. The first is the one
/// that the preview opens on, and the third has no name, as an older service gives none.
const TALKS: [(Option<&str>, u64, bool); 9] = [
    (Some("How long must we keep records?"), session::IN, true),
    (Some("Which warehouses take goods by sea?"), 12, false),
    (None, 1, false),
    (Some("東京倉庫との契約はいつ終わりますか"), 14, false),
    (
        Some(
            "Compare the penalties for late delivery in all of the agreements with the carriers, and say which is the highest",
        ),
        8,
        false,
    ),
    (Some("Summarize the order planning"), 2, false),
    (Some("What changed since 1906?"), 0, false),
    (
        Some("Lagervereinbarungen-und-Zusatzvereinbarungen-für-Gefahrgut"),
        13,
        true,
    ),
    (Some("Tolls"), 1, false),
];

/// How many contexts are below any that is to be deleted.
const BELOW: u64 = 12;
/// The value that no condition can have.
pub const REFUSED: &str = "by-the-moon";

/// A made-up service.
pub struct Service {
    stock: Stock,
    talk: Talk,
    /// What is in the item that it has.
    held: Option<Held>,
    /// How a search of it goes.
    went: Option<Went>,
    /// Its tool rules.
    rules: Kept,
    /// How its answers are saved.
    keeping: Option<Keeping>,
    has_failed: Cell<bool>,
    /// Whether the context that shows was deleted since.
    is_gone: Cell<bool>,
    /// Whether it is away, so that no item and no rules are read any more.
    is_away: Cell<bool>,
    /// Whether a read of an item or of rules is left without an answer.
    is_silent: Cell<bool>,
    /// What every read of the session is refused with.
    no_session: Cell<Option<(u16, &'static str)>>,
    /// Whether no sub-agent's side can be read.
    is_side_lost: Cell<bool>,
    has_first_passed: Cell<bool>,
    /// Whether a read of the session is left without an answer.
    is_session_held: Cell<bool>,
    has_chats: Cell<bool>,
    /// Whether the sub-agent that worked has ended.
    has_agent_ended: Cell<bool>,
    /// The contexts that were made since.
    made: RefCell<Vec<Context>>,
    /// What those that had another name before are called.
    renamed: RefCell<BTreeMap<u64, Name>>,
}

impl Service {
    /// One with this stock of contexts, this conversation in its session, this in its item, a search that goes like this,
    /// tool rules that stand like this, and answers that are saved like this.
    pub(crate) fn talking(
        stock: Stock,
        talk: Talk,
        (held, went): (Option<Held>, Option<Went>),
        (ruling, keeping): (Option<Ruling>, Option<Keeping>),
    ) -> Self {
        Self {
            keeping,
            held,
            went,
            rules: Kept::new(ruling),
            stock,
            talk,
            has_failed: Cell::new(false),
            is_gone: Cell::new(false),
            is_away: Cell::new(false),
            is_silent: Cell::new(false),
            no_session: Cell::default(),
            is_side_lost: Cell::new(false),
            has_first_passed: Cell::new(false),
            is_session_held: Cell::default(),
            has_chats: Cell::default(),
            has_agent_ended: Cell::new(false),
            made: RefCell::default(),
            renamed: RefCell::default(),
        }
    }

    /// Has the sub-agent that worked end.
    pub fn end_agent(&self) {
        self.has_agent_ended.set(true);
    }

    /// What is said in the session now.
    fn talk(&self) -> Talk {
        if self.has_agent_ended.get() {
            Talk::AgentsEnded
        } else if self.has_first_passed.get() {
            Talk::Passed
        } else {
            self.talk
        }
    }

    /// Has another client decide the first call that waits, and another one come.
    pub fn pass_first(&self) {
        self.has_first_passed.set(true);
    }

    /// Deletes the session that shows, as the service does with one that lies idle.
    pub fn lose_session(&self) {
        let gone = "there is no such session";
        self.no_session.set(Some((404, gone)));
    }

    /// Lets nobody in to the session any more, as where a key's rights were taken away.
    pub fn bar_session(&self) {
        let barred = "this key may not read the session";
        self.no_session.set(Some((403, barred)));
    }

    /// Has chats in every context, from here on.
    pub fn list_chats(&self) {
        self.has_chats.set(true);
    }

    /// Answers no read of a session from here on, nor says that the time is over that a person's decisions wait for one.
    pub fn hold_session(&self) {
        self.is_session_held.set(true);
    }

    /// Fails to read each sub-agent's side.
    pub fn lose_side(&self) {
        self.is_side_lost.set(true);
    }

    /// Deletes the context that shows, as another client would.
    pub fn lose(&self) {
        self.is_gone.set(true);
    }

    /// Loses the connection to it from here on, as a person sees it by the item or the rules that show.
    pub fn go_away(&self) {
        self.is_away.set(true);
    }

    /// Leaves the next reads of the item or the rules without an answer.
    pub fn fall_silent(&self) {
        self.is_silent.set(true);
    }

    /// Gives a context another name, as another client would.
    pub fn rename(&self, context: ContextId, name: Name) {
        self.renamed.borrow_mut().insert(number(context), name);
    }

    /// What it answers, or `None` while it doesn't.
    pub fn answer(&self, request: &Request) -> Option<Answer> {
        let gone = || session::refused(404, "there is no such context");
        match request {
            Request::Session(..) | Request::Pause(_) if self.is_session_held.get() => None,
            Request::Item(_) | Request::Rules(_) if self.is_silent.get() => None,
            Request::Item(_) | Request::Rules(_) if self.is_away.get() => {
                let lost = ServiceError::Network("the connection was lost".to_owned());
                Some(request.failed(lost.into()))
            }
            Request::Path(_) if self.is_gone.get() => Some(Answer::Path(Err(gone()))),
            Request::Sessions(..) if self.is_gone.get() => Some(Answer::Sessions(Err(gone()))),
            Request::Children(_, parent, page) => {
                let after = match &page.at {
                    At::After(cursor) => cursor.parse().unwrap_or(0),
                    _ => 0,
                };
                let children = self.children(number(*parent), after)?;
                Some(Answer::Children(children))
            }
            Request::Path(id) => Some(Answer::Path(Ok(self.path(number(*id))?))),
            Request::Rules(id) => self.rules.read(&self.way(number(*id)), |id| self.path(id)),
            Request::Change(change @ (Change::AddRule(..) | Change::RemoveRule(..)), _) => {
                self.rules.change(change)
            }
            Request::Change(Change::RetryIngest(_), _) => {
                Some(Answer::Change(Ok(Outcome::Retried(IngestState::Pending))))
            }
            Request::Change(Change::SaveSession(_, _, is_saved), _) => {
                Some(Answer::Change(Ok(Outcome::SessionSaved(*is_saved))))
            }
            Request::Change(change @ Change::SaveAnswer { .. }, _) => self.keeping?.change(change),
            Request::Names(..) => match self.held? {
                Held::Analysis(made) => made.names(request, |id| self.path(number(id))),
                _ => None,
            },
            Request::Pause(_) => Some(Answer::Paused),
            Request::Note(..) => Some(Answer::Note(Ok(()))),
            Request::Covered(..) => Some(Answer::Covered(Ok(items(self.talk)?))),
            Request::Conversations(sought, page) if page.at == At::First => {
                Some(Answer::Conversations(Ok(self.conversations(sought)?)))
            }
            Request::Sessions(_, page) if self.has_chats.get() && page.at == At::First => {
                Some(Answer::Sessions(Ok(chats()?)))
            }
            Request::Item(_) => Some(Answer::Item(Box::new(Ok(self.held?.detail()?)))),
            Request::Search(search) => self.went?.answer(search),
            Request::Session(..) if self.no_session.get().is_some() => {
                let (status, why) = self.no_session.get()?;
                Some(Answer::Session(Box::new(Err(session::refused(
                    status, why,
                )))))
            }
            Request::Subagent(..) if self.is_side_lost.get() => {
                let lost = session::refused(500, "the sub-agent's side couldn't be read");
                Some(Answer::Subagent(Box::new(Err(lost))))
            }
            Request::Subagent(_, _, agent) => {
                let read = session::read_agent(self.talk(), *agent)?;
                Some(Answer::Subagent(Box::new(read)))
            }
            Request::Session(..) => Some(Answer::Session(Box::new(session::read(self.talk())?))),
            Request::Change(Change::CreateContext(_), _) if self.is_gone.get() => {
                Some(Answer::Change(Err(Trouble::Failed(gone()))))
            }
            Request::Change(Change::CreateContext(new), _) => {
                Some(Answer::Change(self.make(new)?.map_err(Trouble::Failed)))
            }
            Request::Change(Change::RenameContext(context, name), _) => {
                let before = self.context(number(*context))?;
                self.rename(*context, name.clone());
                let after = self.context(number(*context))?;
                Some(Answer::Change(Ok(Outcome::Altered { before, after })))
            }
            // It never deletes: it counts what is below, which the dialog then asks about.
            Request::Change(Change::DeleteContext { .. }, _) => {
                let counted = Error::Unconfirmed { descendants: BELOW };
                Some(Answer::Change(Err(Trouble::Failed(counted))))
            }
            _ => None,
        }
    }

    fn conversations(&self, sought: &Sought) -> Option<Page<Entry<Conversation, SessionId>>> {
        let has_any = self.stock != Stock::Empty;
        // The first is the one that shows, which may be gone.
        let gone = usize::from(self.no_session.get().is_some());
        let talks = TALKS.iter().filter(|_| has_any).enumerate().skip(gone).map(
            |(at, (name, context, waits))| {
                let path = self.path(*context)?;
                let path = path.contexts();
                let ids: Vec<_> = path.iter().map(|it| it.id().to_string()).collect();
                let names = path.iter().map(|it| it.name().as_str());
                let path: Vec<_> = ids.iter().map(String::as_str).zip(names).collect();
                let id = if at == 0 {
                    SESSION.to_owned()
                } else {
                    numbered(at as u32)
                };
                let own = listed(&id).replace("-12-19T", &format!("-12-{:02}T", 28 - at));
                let mut own: serde_json::Value = serde_json::from_str(&own).ok()?;
                own["name"] = serde_json::to_value(name).ok()?;
                own["context_id"] = path.last()?.0.into();
                let own = conversation(&own.to_string(), &path, *waits);
                Some(Ok(serde_json::from_str(&own).ok()?))
            },
        );
        let mut items: Vec<Entry<Conversation, SessionId>> = talks.collect::<Option<_>>()?;
        // As the service finds them: each of the words in the name, or in one of a context on the way to it.
        items.retain(|it| {
            let Ok(it) = it else { return false };
            let own = it.session.name.as_deref();
            let own = own
                .into_iter()
                .chain(it.path.iter().skip(1).map(|it| it.name.as_str()));
            let own = own.collect::<Vec<_>>().join("\n").to_lowercase();
            let is_within = |id| it.path.iter().any(|it| it.id == id);
            let words = sought.words().to_lowercase();
            sought.context().is_none_or(is_within) && words.split(' ').all(|it| own.contains(it))
        });
        let has_any = has_any && sought.is_all();
        Some(Page {
            items,
            size: 20,
            more: has_any,
            next: has_any.then(|| "after".to_owned()),
            page: None,
            total: None,
        })
    }

    /// The way up from a context to the root, itself first.
    fn way(&self, id: u64) -> Vec<u64> {
        let mut way = vec![id];
        while let Some(above) = way.last().and_then(|id| self.above(*id)) {
            way.push(above);
        }
        way
    }

    fn path(&self, id: u64) -> Option<Path> {
        let way = self.way(id);
        let contexts = way.iter().rev().filter_map(|id| self.context(*id));
        Path::try_from(contexts.collect::<Vec<_>>()).ok()
    }

    /// Makes a context, where there is none with its name yet.
    fn make(&self, new: &NewContext) -> Option<Result<Outcome, Error>> {
        let here = self.children(number(new.parent), 0)?.ok()?.items;
        let mut here = here.iter().flatten();
        if here.any(|context| context.name() == &new.name) {
            return Some(Err(session::refused(
                409,
                &format!("a context named {:?} is already there", new.name.as_str()),
            )));
        }
        let conditions = new.filter.iter().flat_map(|filter| filter.conditions());
        let values = conditions
            .enumerate()
            .map(|(at, it)| (at, format!("{:?}", it.values())));
        let refused: Vec<usize> = values
            .filter(|(_, values)| values.contains(REFUSED))
            .map(|(at, _)| at)
            .collect();
        if let Some(first) = refused.first() {
            let detail = format!("filter[{first}]: there is no route {REFUSED:?}");
            return Some(Err(Error::Conditions { refused, detail }));
        }
        let mut made = self.made.borrow_mut();
        let contents = match &new.filter {
            Some(filter) => Contents::Query(Some(filter.clone())),
            None => Contents::Explicit,
        };
        let context = Context::new(ContextParts {
            id: name_of(MADE + made.len() as u64)?,
            parent: Some(new.parent),
            name: new.name.clone(),
            contents,
            created: "2026-12-20T09:00:00Z".parse().ok()?,
        });
        made.push(context.ok()?.clone());
        made.last().cloned().map(Outcome::Created).map(Ok)
    }

    fn made(&self, id: u64) -> Option<Context> {
        let made = self.made.borrow();
        made.get(usize::try_from(id.checked_sub(MADE)?).ok()?)
            .cloned()
    }

    fn above(&self, id: u64) -> Option<u64> {
        if let Some(made) = self.made(id) {
            return made.parent().map(number);
        }
        match (self.stock, id) {
            (_, 0) => None,
            (Stock::Many(_), _) => Some(0),
            (_, 100..) => Some(LONG),
            _ => SOME.iter().find(|(own, ..)| *own == id).map(|it| it.1),
        }
    }

    fn name(&self, id: u64) -> String {
        if let Some(name) = self.renamed.borrow().get(&id) {
            return name.to_string();
        }
        match (self.stock, id) {
            (_, 0) => "root".to_owned(),
            (Stock::Many(_), _) => format!("Context {id:04}"),
            (_, 100..) => format!("Invoice {}", id + 1900),
            _ => {
                let own = SOME.iter().find(|(own, ..)| *own == id);
                own.map_or(String::new(), |it| it.2.to_owned())
            }
        }
    }

    fn context(&self, id: u64) -> Option<Context> {
        if let Some(made) = self.made(id) {
            return Some(made);
        }
        let name = self.name(id);
        let contents = if name.ends_with('?') {
            Contents::Query(None)
        } else {
            Contents::Explicit
        };
        let parts = ContextParts {
            id: name_of(id)?,
            parent: self.above(id).and_then(name_of),
            name: Name::new(name.trim_end_matches('?')).ok()?,
            contents,
            created: "2026-12-19T16:03:28Z".parse().ok()?,
        };
        Context::new(parts).ok()
    }

    fn children(&self, parent: u64, after: usize) -> Option<Children> {
        let is_first = !self.has_failed.get();
        let (mut ids, size): (Vec<u64>, usize) = match (self.stock, parent) {
            (Stock::Silent, _) | (_, SLOW) => return None,
            (Stock::Broken, 0) | (Stock::Some, FAILS) if is_first => {
                self.has_failed.set(true);
                let trouble = ServiceError::Network("the service can't be reached".to_owned());
                return Some(Err(Error::Service(trouble)));
            }
            (Stock::Many(count), 0) => ((1..count).collect(), count as usize),
            (Stock::Many(_) | Stock::Empty, _) => (Vec::new(), PAGE),
            (_, LONG) => ((100..230).collect(), PAGE),
            _ => {
                let own = SOME.iter().filter(|(_, above, _)| *above == parent);
                (own.map(|(id, ..)| *id).collect(), PAGE)
            }
        };
        let made = self
            .made
            .borrow()
            .iter()
            .map(|it| (number(it.id()), it.parent()))
            .collect::<Vec<_>>();
        let made = made
            .into_iter()
            .filter(|(_, above)| above.map(number) == Some(parent));
        ids.extend(made.map(|(id, _)| id));
        let end = (after + size).min(ids.len());
        let here = ids.get(after..end).unwrap_or_default();
        let items: Vec<_> = here
            .iter()
            .filter_map(|id| self.context(*id))
            .map(Ok)
            .collect();
        let has_more = end < ids.len();
        Some(Ok(Page {
            items,
            size,
            more: has_more,
            next: has_more.then(|| end.to_string()),
            page: None,
            total: None,
        }))
    }
}

/// The id of the made-up context with this number.
pub fn name_of(id: u64) -> Option<ContextId> {
    format!("00000000-0000-0000-0000-{id:012}").parse().ok()
}

fn number(id: ContextId) -> u64 {
    let id = id.to_string();
    let last = id.rsplit('-').next().unwrap_or_default();
    last.parse().unwrap_or(0)
}
