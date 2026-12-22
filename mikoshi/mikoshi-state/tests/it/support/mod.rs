//! The stand-in Mikoshi's contexts, and what else a state asks for, given to it at once as the domain's own types.

pub mod chat;
pub mod files;
pub mod live;
pub mod service;
pub mod states;
pub mod stream;

use std::cell::RefCell;
use std::num::{NonZeroU64, NonZeroUsize};

use mikoshi_domain::contexts::{Contents, Context, ContextParts, Name, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Condition;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::{IngestState, Item, ItemDetail};
use mikoshi_domain::search::{Conditions, Match, Matches, Query, SEARCH_FIELDS, Search, Semantic};
use mikoshi_fixture::answers::{self, DIGEST};
use mikoshi_fixture::contexts::{self as fixture, Contexts, Refusal as Refused};
use mikoshi_state::app::App;
use mikoshi_state::command::{Change, Command, Pick, Refusal};
use mikoshi_state::focus::Focus;
use mikoshi_state::location::{Location, Terms};
use mikoshi_state::request::{
    Answer, Covered, Found, Names, Outcome, Request, Ruled, Trouble, Wait,
};
use mikoshi_state::settings::{self, Offered};
use mikoshi_state::state::{Event, Start, State};
use mikoshi_state::tree::{Rest, Row, Shows, TreeId};
use native_core::error::Error as ServiceError;
use native_core::page::{At, Page, PageRequest};
use native_core::problem::Problem;

use chat::{Chats, parse};

/// Everything one reading of the outbox gave, by kind, and the events themselves.
#[derive(Debug, Default)]
pub struct Taken {
    /// What a person is told, reports included, oldest first.
    pub told: Vec<String>,
    /// Where the UI is to move the focus.
    pub focus: Option<Focus>,
    /// What the shell is to ask for with the system's own dialog.
    pub pick: Option<Pick>,
    /// All of them, in order.
    pub events: Vec<Event>,
}

/// What a frame loop does with a state or its runner: it reads the outbox, and tells what the UI and the catalog
/// know, as commands. Each reading empties the whole outbox, and keeps all of it.
pub trait Frame {
    /// The outbox.
    fn outbox(&mut self) -> Vec<Event>;
    /// Runs a command.
    fn send(&mut self, command: Command) -> Result<(), Refusal>;

    /// Everything in the outbox, as a UI takes it, with the last focus it asked for.
    fn take(&mut self) -> Taken {
        let events = self.outbox();
        let mut taken = Taken::default();
        for event in &events {
            match event {
                Event::Reported(_) | Event::Told(_) => taken.told.extend(event.told()),
                Event::PickWanted(pick) => taken.pick = Some(pick.clone()),
                Event::FocusRequested(focus) => taken.focus = Some(focus.clone()),
            }
        }
        taken.events = events;
        taken
    }

    /// What a person is told, reports included, oldest first. It fails
    /// where the outbox holds a pick too, which a test reads with [`take`](Self::take), so that it isn't lost.
    fn told(&mut self) -> Vec<String> {
        let taken = self.take();
        assert_eq!(taken.pick, None, "{:?}", taken.events);
        taken.told
    }

    /// The UI says whether the window is wide.
    fn set_wide(&mut self, is_wide: bool) {
        assert_eq!(self.send(Command::SetWide(is_wide)), Ok(()));
    }

    /// The catalog tells what is wrong with the look.
    fn tell_of_look(&mut self, told: Option<String>) {
        let command = Command::Settings(settings::Command::TellOfLook(told));
        assert_eq!(self.send(command), Ok(()));
    }

    /// The catalog offers its sets.
    fn offer_sets(&mut self, offered: Offered) {
        let command = Command::Settings(settings::Command::Offer(offered));
        assert_eq!(self.send(command), Ok(()));
    }
}

/// Waits as [`App::finish`] does, for `limit` at most, and takes what it gave as a UI does.
pub fn finished(app: &mut App, limit: std::time::Duration) -> Taken {
    let events = app.finish(limit);
    let mut taken = Taken {
        told: told_of(events.clone()),
        ..Taken::default()
    };
    for event in &events {
        match event {
            Event::FocusRequested(focus) => taken.focus = Some(focus.clone()),
            Event::PickWanted(pick) => taken.pick = Some(pick.clone()),
            Event::Reported(_) | Event::Told(_) => {}
        }
    }
    taken.events = events;
    taken
}

/// What of `events` a person is told, oldest first.
pub fn told_of(events: Vec<Event>) -> Vec<String> {
    events.iter().filter_map(Event::told).collect()
}

impl Frame for State {
    fn outbox(&mut self) -> Vec<Event> {
        self.events()
    }

    fn send(&mut self, command: Command) -> Result<(), Refusal> {
        self.run(command)
    }
}

impl Frame for App {
    fn outbox(&mut self) -> Vec<Event> {
        self.events()
    }

    fn send(&mut self, command: Command) -> Result<(), Refusal> {
        self.run(command)
    }
}

pub const ROOT: ContextId = ContextId::ROOT;
/// How many children a page holds, so that some lists go on.
pub const PAGE: NonZeroUsize = NonZeroUsize::new(2).unwrap();

pub fn context(number: u32) -> ContextId {
    format!("00000000-0000-0000-0000-{number:012}")
        .parse()
        .unwrap()
}

pub fn item(number: u32) -> ItemId {
    format!("11111111-0000-0000-0000-{number:012}")
        .parse()
        .unwrap()
}

pub fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

pub const SHARE: u32 = 1;
pub const PSYOPS: u32 = 2;
pub const TAPES: u32 = 3;
pub const TOUR: u32 = 4;
pub const VIEWS: u32 = 5;
pub const ZULU: u32 = 6;

/// An item placed in psyops that can be retried.
pub const FAILED: u32 = 1;
/// An analysis, placed in psyops.
pub const ANALYSIS: u32 = 2;
/// An item placed in share.
pub const PLAIN: u32 = 3;

/// The service: a tree of contexts, and three items.
///
/// ```text
/// root
///   share
///     psyops
///       tapes
///   tour
///   views (query)
///   zulu
/// ```
pub struct World {
    pub contexts: Contexts,
    pub chats: RefCell<Chats>,
}

pub fn make(id: ContextId, parent: Option<ContextId>, text: &str, contents: Contents) -> Context {
    Context::new(ContextParts {
        id,
        parent,
        name: name(text),
        contents,
        created: "2026-12-19T16:03:28Z".parse().unwrap(),
    })
    .unwrap()
}

type Children = Page<Entry<Context, ContextId>>;

/// A context as the stand-in holds it.
pub fn held(id: ContextId, parent: ContextId, name: &str) -> fixture::Context {
    fixture::Context::new(&id.to_string(), &parent.to_string(), name)
}

/// What a client reads of one.
fn given(held: &fixture::Context) -> Context {
    parse(&held.json())
}

impl World {
    pub fn new() -> Self {
        let views = fixture::Context {
            filter: Some(parse(r#"[{"field":"route","op":"eq","value":"audio"}]"#)),
            ..held(context(VIEWS), ROOT, "views")
        };
        let contexts = [
            held(context(SHARE), ROOT, "share"),
            held(context(PSYOPS), context(SHARE), "psyops"),
            held(context(TAPES), context(PSYOPS), "tapes"),
            held(context(TOUR), ROOT, "tour"),
            views,
            held(context(ZULU), ROOT, "zulu"),
        ];
        Self {
            contexts: Contexts::new(contexts, |count| {
                context(100 + u32::try_from(count).unwrap()).to_string()
            }),
            chats: RefCell::new(Chats::new()),
        }
    }

    pub fn path(&self, id: ContextId) -> Result<Path, Error> {
        let path = self.contexts.path(&id.to_string()).map_err(refused)?;
        let path: Vec<Context> = path.iter().map(given).collect();
        Ok(Path::try_from(path).unwrap())
    }

    fn children(&self, parent: ContextId, page: &PageRequest) -> Result<Children, Error> {
        let from = match &page.at {
            At::After(cursor) => cursor.parse().unwrap(),
            _ => 0,
        };
        let children = self
            .contexts
            .children(&parent.to_string(), from, PAGE.get())
            .map_err(refused)?;
        Ok(Page {
            items: children.here.iter().map(given).map(Ok).collect(),
            size: PAGE.get(),
            more: children.next.is_some(),
            next: children.next.map(|it| it.to_string()),
            page: None,
            total: None,
        })
    }

    /// Answers a request as the service would.
    pub fn answer(&self, request: &Request) -> Option<Answer> {
        Some(match request.clone() {
            Request::Path(id) => Answer::Path(self.path(id)),
            Request::Children(_, parent, page) => Answer::Children(self.children(parent, &page)),
            Request::Covered(_, page) => {
                let covered = covered(&page);
                Answer::Covered(Ok(covered))
            }
            Request::Item(id) => Answer::Item(Box::new(Ok(detail(id)))),
            Request::Names(_, contexts, items) => {
                let paths = contexts.into_iter();
                let names = Names {
                    contexts: paths
                        .filter_map(|id| Some((id, self.path(id).ok()?)))
                        .collect(),
                    items: items.into_iter().map(|id| (id, item_name(id))).collect(),
                };
                Answer::Names(names)
            }
            Request::Cited(items) => Answer::Names(Names {
                contexts: Vec::new(),
                items: items.into_iter().map(|id| (id, item_name(id))).collect(),
            }),
            Request::Note(..) => Answer::Note(Ok(())),
            Request::Settings(_) => Answer::Settings(Ok(None)),
            Request::Search(search) => {
                let found = found(&search);
                Answer::Search(Ok(found))
            }
            Request::Sessions(on, page) => {
                Answer::Sessions(Ok(self.chats.borrow().page(on, &page)))
            }
            Request::Session(on, session) => {
                Answer::Session(Box::new(self.chats.borrow().read(on, session)))
            }
            Request::Subagent(_, session, agent) => {
                Answer::Subagent(Box::new(self.chats.borrow().subagent(session, agent)))
            }
            Request::Rules(context) => {
                let named = self.chats.borrow().ruled(context);
                let paths = named.2.into_iter();
                let paths = paths.filter_map(|id| Some((id, self.path(id).ok()?)));
                Answer::Rules(Box::new(Ok(Ruled {
                    rules: named.0,
                    tools: named.1,
                    paths: paths.collect(),
                })))
            }
            Request::Change(change, _) => {
                Answer::Change(self.change(&change).map_err(Trouble::Failed))
            }
        })
    }

    fn change(&self, change: &Change) -> Result<Outcome, Error> {
        match change {
            Change::CreateContext(new) => {
                let filter = new
                    .filter
                    .as_ref()
                    .map(|it| serde_json::to_value(it).unwrap());
                let parent = new.parent.to_string();
                let created = self.contexts.create(&parent, new.name.as_str(), filter);
                Ok(Outcome::Created(given(&created.map_err(refused)?)))
            }
            Change::RenameContext(id, name) => {
                self.alter(*id, |contexts, id| contexts.rename(id, name.as_str()))
            }
            Change::MoveContext(id, to) => self.alter(*id, |contexts, id| {
                let name = to.name.as_ref().map(Name::as_str);
                contexts.relocate(id, &to.parent.to_string(), name)
            }),
            Change::DeleteContext {
                context,
                descendants,
            } => {
                let deleted = self.contexts.delete(&context.to_string(), *descendants);
                deleted.map_err(refused)?;
                Ok(Outcome::Deleted)
            }
            Change::DeleteItem(_) => Ok(Outcome::ItemDeleted),
            Change::RetryIngest(_) => Ok(Outcome::Retried(IngestState::Pending)),
            Change::SaveSession(_, session, is_saved) => {
                self.chats.borrow_mut().save(*session, *is_saved);
                Ok(Outcome::SessionSaved(*is_saved))
            }
            Change::SaveAnswer { .. } => {
                let item = detail(item(ANALYSIS)).item;
                Ok(Outcome::AnswerSaved(Box::new(item)))
            }
            Change::AddRule(context, rule) => {
                let added = self.chats.borrow_mut().add_rule(*context, rule);
                Ok(Outcome::RuleAdded(Box::new(added)))
            }
            Change::RemoveRule(_, rule) => {
                self.chats.borrow_mut().remove_rule(*rule);
                Ok(Outcome::RuleRemoved)
            }
        }
    }

    fn alter(
        &self,
        id: ContextId,
        change: impl FnOnce(&Contexts, &str) -> Result<fixture::Context, Refused>,
    ) -> Result<Outcome, Error> {
        let id = id.to_string();
        let before = self.contexts.find(&id).map_err(refused)?;
        let after = change(&self.contexts, &id).map_err(refused)?;
        Ok(Outcome::Altered {
            before: given(&before),
            after: given(&after),
        })
    }

    /// A state at `path`, with every read answered.
    pub fn open(&self, path: &str) -> State {
        self.open_as(Start {
            location: Location::read(path),
            ..Start::default()
        })
    }

    /// A state opened at `start`, with every read answered, and its outbox read, as a frame does.
    pub fn open_as(&self, start: Start) -> State {
        self.open_telling(start).0
    }

    /// The same, with what the opening told.
    pub fn open_telling(&self, start: Start) -> (State, Vec<String>) {
        let mut state = State::new(start);
        self.settle(&mut state);
        let told = state.take().told;
        (state, told)
    }

    /// Answers what `wait` asks.
    pub fn give(&self, state: &mut State, wait: &Wait) {
        state.answer(wait, self.answer(&wait.request).unwrap());
    }

    /// Answers everything the state waits for. What it told is in its outbox.
    pub fn settle(&self, state: &mut State) {
        state.settle_with(|request| self.answer(request));
        assert_eq!(state.waits_for(), []);
    }

    /// Runs `command`, and answers everything it leads to.
    pub fn run(&self, state: &mut State, command: Command) {
        assert_eq!(state.run(command), Ok(()));
        self.settle(state);
    }
}

pub fn gone() -> Error {
    refusal(404, "gone")
}

/// A refusal with nothing in it but its status and detail.
pub fn refusal(status: u16, detail: &str) -> Error {
    refused(answers::problem(status, detail, ""))
}

/// The refusal that the domain makes of the stand-in's.
fn refused((_, body): Refused) -> Error {
    let problem: Problem = parse(&body);
    match problem.member("descendants") {
        Some(descendants) => Error::Unconfirmed { descendants },
        None => Error::Service(ServiceError::Refused(problem)),
    }
}

pub fn silence() -> Error {
    Error::Service(ServiceError::Timeout)
}

fn item_name(id: ItemId) -> String {
    format!("item {}", &id.to_string()[35..])
}

pub fn item_json(id: ItemId) -> String {
    let json = answers::item(&id.to_string(), &item_name(id));
    let (place, ingest) = if id == item(PLAIN) {
        (SHARE, "completed")
    } else if id == item(FAILED) {
        (PSYOPS, "failed")
    } else {
        (PSYOPS, "completed")
    };
    let json = json.replace(answers::SHARE, &context(place).to_string());
    json.replace(
        r#""ingest":"completed""#,
        &format!(r#""ingest":"{ingest}""#),
    )
}

pub fn detail(id: ItemId) -> ItemDetail {
    let mut json = item_json(id);
    if id == item(ANALYSIS) {
        let (context, cited) = (context(PSYOPS), item(PLAIN));
        let cited = answers::occurrence(&cited.to_string(), "output");
        json = json.replace(r#""type":"file""#, r#""type":"analysis""#);
        json.pop();
        json += &format!(
            r#","origin":{{"context_id":"{context}","session_id":"{context}","model":"m","instruction":"i","schema":{{}},"citations":[{{"handle":"h1","occurrences":[{cited},{cited}]}}]}}}}"#
        );
    }
    serde_json::from_str(&json).unwrap()
}

/// Two pages of three items.
pub fn covered(page: &PageRequest) -> Covered {
    let number = match page.at {
        At::Number(number) => number,
        _ => NonZeroU64::MIN,
    };
    let items = if number.get() == 1 {
        vec![item(FAILED), item(ANALYSIS)]
    } else {
        vec![item(PLAIN)]
    };
    let items: Vec<Item> = items.into_iter().map(|id| detail(id).item).collect();
    Covered {
        below: items.iter().map(|_| None).collect(),
        page: Page {
            size: page.size.map_or(2, |size| size.get().into()),
            more: number.get() == 1,
            next: None,
            page: Some(number.get()),
            total: Some(3),
            items: items.into_iter().map(Ok).collect(),
        },
    }
}

pub fn found(search: &Search) -> Found {
    Found {
        matches: Matches {
            found: vec![Match {
                item: item(PLAIN),
                name: Some(item_name(item(PLAIN))),
                text_sha256: DIGEST.parse().unwrap(),
                snippet: format!("about {}", search.query.as_str()),
            }],
            unreadable: Vec::new(),
        },
        semantic: Semantic::Ran,
    }
}

pub fn terms(query: &str, conditions: Conditions) -> Terms {
    let query = (!query.is_empty()).then(|| Query::new(query).unwrap());
    Terms { query, conditions }
}

pub fn conditions(params: &[(&str, &str)]) -> Conditions {
    let read = params
        .iter()
        .map(|(name, text)| Condition::from_param(SEARCH_FIELDS, name, text).unwrap());
    Conditions::new(read.collect()).unwrap()
}

/// The tree as lines, each indented by its level, with `+` before what can be opened and `-` before what is.
pub fn drawn(state: &State) -> Vec<String> {
    let rows = state.tree(TreeId::Side).unwrap().rows();
    let line = |row: &Row<'_>| {
        let text = match &row.shows {
            Shows::Context { name, is_open, .. } => match is_open {
                None => (*name).to_owned(),
                Some(true) => format!("-{name}"),
                Some(false) => format!("+{name}"),
            },
            Shows::More(Rest::Reading(_)) => "reading".to_owned(),
            Shows::More(Rest::Failed(..)) => "failed".to_owned(),
            Shows::More(_) => "more".to_owned(),
            Shows::Unreadable(_) => "unreadable".to_owned(),
        };
        format!("{}{text}", "  ".repeat(row.level - 1))
    };
    rows.map(|row| line(&row)).collect()
}
