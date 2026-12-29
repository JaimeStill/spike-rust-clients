//! The stand-in Mikoshi as a state meets it: each request is answered whole, by the client's own service.

pub mod chat;
pub mod files;
pub mod live;
pub mod orders;
pub mod service;
pub mod states;
pub mod stream;
pub mod walk;

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::sync::Arc;

use mikoshi_domain::contexts::{Contents, Context, ContextParts, Name, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::events;
use mikoshi_domain::filter::Condition;
use mikoshi_domain::id::{ContextId, ItemId, SessionId};
use mikoshi_domain::items::{IngestState, ItemDetail};
use mikoshi_domain::search::{Conditions, Query, SEARCH_FIELDS};
use mikoshi_domain::signals::{Flow, JobId, Signal};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers;
use mikoshi_fixture::contexts::{self as fixture, Contexts};
use mikoshi_fixture::relay::Run;
use mikoshi_fixture::server::Service as Server;
use mikoshi_fixture::store::{Held, Store};
use mikoshi_state::app::App;
use mikoshi_state::command::{Change, Command, Pick, Refusal};
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::Focus;
use mikoshi_state::location::{Location, Terms};
use mikoshi_state::request::{Answer, Heard, Outcome, Request, Source, Wait};
use mikoshi_state::rules::Ruled;
use mikoshi_state::service::{Options, Service};
use mikoshi_state::settings::{self, Offered};
use mikoshi_state::state::{Event, Start, State};
use mikoshi_state::tree::{Rest, Row, Shows, TreeId};
use native_core::error::Error as ServiceError;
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
    /// What shows.
    fn shows(&self) -> &State;
    /// Runs a command.
    fn send(&mut self, command: Command) -> Result<(), Refusal>;

    /// Everything in the outbox, as a UI takes it, with the last focus it asked for.
    fn take(&mut self) -> Taken {
        let events = self.outbox();
        let mut taken = Taken::default();
        for event in &events {
            match event {
                Event::Reported(_) | Event::Told(_) | Event::ToldOf { .. } => {
                    taken.told.extend(event.told())
                }
                Event::PickOver | Event::FilesCame(_) | Event::CopyWanted(_) => {}
                Event::PickWanted(pick) => taken.pick = Some(pick.clone()),
                Event::FocusRequested(focus) | Event::FocusReturned { to: focus, .. } => {
                    taken.focus = Some(focus.clone())
                }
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
            Event::FocusRequested(focus) | Event::FocusReturned { to: focus, .. } => {
                taken.focus = Some(focus.clone())
            }
            Event::PickWanted(pick) => taken.pick = Some(pick.clone()),
            Event::Reported(_)
            | Event::Told(_)
            | Event::ToldOf { .. }
            | Event::PickOver
            | Event::FilesCame(_)
            | Event::CopyWanted(_) => {}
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
    fn shows(&self) -> &State {
        self
    }

    fn outbox(&mut self) -> Vec<Event> {
        self.events()
    }

    fn send(&mut self, command: Command) -> Result<(), Refusal> {
        self.run(command)
    }
}

impl Frame for App {
    fn shows(&self) -> &State {
        self.state()
    }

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

/// A job of the signal flow, as an event names it.
pub fn a_job() -> JobId {
    let queued = Run::new(1, "a", 0).queued(0);
    let mut flow = Flow::default();
    flow.take(Signal::read(&queued.json), queued.at.parse().unwrap());
    flow.shown().unwrap().id.clone()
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
    /// The contexts, the sessions, and the items.
    pub store: Store,
    /// What the store doesn't hold.
    pub chats: RefCell<Chats>,
    server: Server,
    service: Service,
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

/// A context as the stand-in holds it.
pub fn held(id: ContextId, parent: ContextId, name: &str) -> fixture::Context {
    fixture::Context::new(&id.to_string(), &parent.to_string(), name)
}

impl World {
    pub fn new() -> Self {
        let mut store = Store::new(1, |it| it);
        store.usual = PAGE.get();
        store.contexts = Contexts::new([], |count| {
            context(100 + u32::try_from(count).unwrap()).to_string()
        });
        let server = store.serve(|_, _| false);
        let options = Options {
            pauses: Vec::new(),
            ..Options::default()
        };
        let mut world = Self {
            service: Service::new(Disk::none(server.client()), options),
            chats: RefCell::new(Chats::new(Arc::clone(&store.sessions))),
            store,
            server,
        };
        world.fill();
        world
    }

    /// Puts everything back as it was at first. It takes far less than a new world, whose client takes 12 ms to make.
    pub fn fill(&mut self) {
        let views = fixture::Context {
            filter: Some(parse(r#"[{"field":"route","op":"eq","value":"audio"}]"#)),
            ..held(context(VIEWS), ROOT, "views")
        };
        self.store.contexts.fill([
            held(context(SHARE), ROOT, "share"),
            held(context(PSYOPS), context(SHARE), "psyops"),
            held(context(TAPES), context(PSYOPS), "tapes"),
            held(context(TOUR), ROOT, "tour"),
            views,
            held(context(ZULU), ROOT, "zulu"),
        ]);
        for number in [FAILED, ANALYSIS, PLAIN] {
            self.store.put(placed_item(number));
        }
        self.chats = RefCell::new(Chats::new(Arc::clone(&self.store.sessions)));
    }

    /// The way to a context that is there.
    pub fn path(&self, id: ContextId) -> Path {
        match self.serve(Request::Path(id)) {
            Answer::Path(path) => path.unwrap(),
            other => panic!("{other:?}"),
        }
    }

    /// Changes what is in a session as if it had happened there.
    pub fn keeps(&self, id: SessionId, change: impl FnOnce(&mut mikoshi_fixture::chat::Held)) {
        change(self.store.sessions.lock().unwrap().held(&id.to_string()));
    }

    fn serve(&self, request: Request) -> Answer {
        self.server.wait(self.service.answer(request))
    }

    /// Answers a request as the service would. What the store doesn't hold, the sub-agents, the rules, and what is
    /// done to a session, comes from [`Chats`].
    pub fn answer(&self, request: &Request) -> Option<Answer> {
        Some(match request.clone() {
            Request::Subagent(_, session, agent) => {
                Answer::Subagent(Box::new(self.chats.borrow().subagent(session, agent)))
            }
            Request::SavedAs(_, session, seq) => {
                Answer::SavedAs(Ok(self.chats.borrow().saved_as(session, seq)))
            }
            Request::Rules(context) => {
                let (rules, tools, mut named) = self.chats.borrow().ruled(context);
                named.retain(|id| self.store.contexts.find(&id.to_string()).is_ok());
                Answer::Rules(Box::new(Ok(Ruled {
                    rules,
                    tools,
                    paths: named.into_iter().map(|id| (id, self.path(id))).collect(),
                })))
            }
            // As the service refuses it.
            Request::Change(Change::RemoveRule(_, rule), _)
                if !self.chats.borrow().has_rule(rule) =>
            {
                request.failed(gone())
            }
            Request::Change(change, expected) => match self.changed_chat(&change) {
                Some(outcome) => Answer::Change(Ok(outcome)),
                None => self.serve(Request::Change(change, expected)),
            },
            // No test waits for a clock.
            Request::Pause(_) => Answer::Paused,
            request => self.serve(request),
        })
    }

    /// What comes of a change to a chat, to a rule, or to an ingest, or `None` when the store makes it.
    fn changed_chat(&self, change: &Change) -> Option<Outcome> {
        Some(match change {
            Change::CreateContext(_)
            | Change::RenameContext(..)
            | Change::MoveContext(..)
            | Change::DeleteContext { .. }
            | Change::DeleteItem(_)
            | Change::DeleteSession(..) => return None,
            Change::RetryIngest(_) => Outcome::Retried(IngestState::Pending),
            Change::SaveSession(_, session, is_saved) => {
                self.chats.borrow_mut().save(*session, *is_saved);
                Outcome::SessionSaved(*is_saved)
            }
            Change::SaveAnswer {
                session, seq, name, ..
            } => {
                let mut chats = self.chats.borrow_mut();
                let saved = chats.save_answer(*session, *seq, name.as_deref());
                Outcome::AnswerSaved(Box::new(saved))
            }
            Change::AddRule(context, rule) => {
                let added = self.chats.borrow_mut().add_rule(*context, rule);
                Outcome::RuleAdded(Box::new(added))
            }
            Change::RemoveRule(_, rule) => {
                self.chats.borrow_mut().remove_rule(*rule);
                Outcome::RuleRemoved
            }
        })
    }

    /// A state at `path`, with every read answered.
    pub fn open(&self, path: &str) -> State {
        self.open_as(Start {
            opens_copies: true,
            location: Location::read(path),
            ..Start::in_zone(Zone::UTC)
        })
    }

    /// A state opened at `start`, with every read answered, and its outbox read, as a frame does.
    pub fn open_as(&self, start: Start) -> State {
        self.open_telling(start).0
    }

    /// The same, with what the opening told. It hears what happens from then on, where it is meant to.
    pub fn open_telling(&self, start: Start) -> (State, Vec<String>) {
        let mut state = State::new(start);
        self.settle(&mut state);
        let listens = state.listens().into_iter();
        for listen in listens.filter(|it| it.source == Source::Events) {
            let connected = events::Heard::Connected { missed: false };
            state.hear(&listen, Heard::Events(connected));
        }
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
    let (_, body) = answers::problem(status, detail, "");
    Error::Service(ServiceError::Refused(parse(&body)))
}

pub fn silence() -> Error {
    Error::Service(ServiceError::Timeout)
}

/// What a proxy says once it has passed a request on and waited long enough.
pub fn gave_up() -> Error {
    page_of_a_proxy(504, "Gateway Timeout")
}

/// What isn't the service's own word, but that of something between.
pub fn page_of_a_proxy(status: u16, reason: &str) -> Error {
    let page = Problem::from_answer(status, reason, "text/html", b"<html>");
    Error::Service(ServiceError::Refused(page))
}

/// An item as the store holds it. A search finds [`PLAIN`] alone, by any word of what it says.
fn placed_item(number: u32) -> Held {
    let place = context(if number == PLAIN { SHARE } else { PSYOPS });
    let (id, name) = (item(number).to_string(), format!("item {number}"));
    let says: &[u8] = if number == PLAIN {
        b"one or two ghost tapes, a and b"
    } else {
        b""
    };
    let mut held = Held::file(&id, &name, "application/pdf", says, &[&place.to_string()]);
    if number == FAILED {
        held.ingest = "failed".to_owned();
    }
    if number == ANALYSIS {
        let cited = answers::occurrence(&item(PLAIN).to_string(), "output");
        held.origin = Some(format!(
            r#"{{"context_id":"{place}","session_id":"{place}","model":"m","instruction":"i","schema":{{}},"citations":[{{"handle":"h1","occurrences":[{cited},{cited}]}}]}}"#
        ));
    }
    held
}

/// What a read of an item that nobody changed gives.
pub fn detail(id: ItemId) -> ItemDetail {
    let known = [FAILED, ANALYSIS, PLAIN].into_iter();
    let number = known.into_iter().find(|&number| item(number) == id);
    parse(&placed_item(number.unwrap()).detail())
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
