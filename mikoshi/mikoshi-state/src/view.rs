//! What the main pane shows at each place.

use std::num::{NonZeroU16, NonZeroU64};
use std::time::Duration;

use mikoshi_domain::chat::Session;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::recording::Trouble;
use mikoshi_domain::content::{Asked as AskedFor, Part, Preview};
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId, SessionId, SubagentId};
use mikoshi_domain::items::{IngestState, Item, ItemDetail, Making, Origin, Provenance};
use mikoshi_domain::search::{Conditions, Query, Search};
use mikoshi_domain::stages::{Stage, Stages, Standing};
use native_core::page::{At, PageRequest};

use crate::kit::list::{Growing, again};
use crate::kit::load::Load;
use crate::location::{Location, Terms, UnknownPath};
use crate::removal::NAMED;
use crate::request::{Covered, Found, Names, Paging, Request};
use crate::signals::SignalsView;
use crate::state::Live;

/// What the main pane shows. The context it is in is the state's selected one, and isn't repeated here.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    /// The items a context covers.
    Context(ContextView),
    /// One item.
    Item(Box<ItemView>),
    /// A search.
    Search(SearchView),
    /// The chats of every context. The state [holds](crate::state::State::conversations) them, since they show beside other
    /// views too.
    Chats,
    /// A context's chat sessions.
    Sessions(SessionsView),
    /// One chat session. What is in it outlives the view, so the state
    /// [holds](crate::state::State::chat) it.
    Session(SessionView),
    /// How the ingest jobs cross the architecture.
    Signals(Box<SignalsView>),
    /// Nothing lives here.
    Unknown(UnknownPath),
}

/// The items a context covers, a page at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextView {
    pub(crate) page: PageRequest,
    /// The page's number as it is being typed, until it is asked for.
    pub(crate) typed: Option<String>,
    pub(crate) covered: Load<Covered, Error>,
    /// Which page was read last: what is known of the others where one can't be read, which leaves this as it is.
    pub(crate) last: Option<Paging>,
    /// Which answer the items came in.
    pub(crate) edition: u64,
    /// Whether the page being read is the last there was, asked for in the place of one beyond the end.
    pub(crate) is_instead: bool,
}

/// One item.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemView {
    pub(crate) id: ItemId,
    /// The text of it that a search had found, where a person came by that match.
    pub(crate) found_in: Option<Sha256>,
    pub(crate) detail: Load<ItemDetail, Error>,
    /// What its origin names, and what it is placed in, is called. What was read before stays while that is read again.
    pub(crate) names: Load<Names, Error>,
    pub(crate) content: Option<ContentView>,
    pub(crate) stages: Option<StagesView>,
    /// Whether the system prompt of its origin shows.
    pub(crate) shows_prompt: bool,
    /// Whether all of a long text showed, and was let go of since.
    pub(crate) lost_whole: bool,
}

/// What a link of an analysis's origin leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lead {
    /// The context of the chat that made it.
    Context,
    /// The context a sub-agent worked over.
    Target,
    /// The chat session that made it.
    Session,
    /// What the sub-agent said and did there.
    Subagent,
    /// The analysis it goes on from.
    Continues,
    /// An item it cites, by the place of the cited text among those and of the occurrence among the text's.
    Cited(usize, usize),
}

/// What is in an item.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentView {
    pub(crate) of: Box<Item>,
    pub(crate) turn: u64,
    pub(crate) asked: AskedFor,
    pub(crate) read: u64,
    pub(crate) shown: Load<Preview, Error>,
    pub(crate) rest: Remainder,
    /// What spoke against a recording before it was asked for. It stays while that is fetched, which a person may stop.
    pub(crate) doubt: Option<Trouble>,
    /// Where a recording stopped that is opened once more: it goes on from there, as its bar showed it.
    pub(crate) resumes: Option<Duration>,
}

/// How a person who wants to play a recording stands with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    /// Nobody asked for it.
    Unasked,
    /// It is on its way, and so many of its bytes have come.
    Coming(u64),
    /// It didn't come, or couldn't be opened, and may another time.
    Lost,
    /// It is open.
    Open,
}

/// How all of a text stands whose beginning shows, for whoever may ask for it.
#[derive(Debug, Clone, PartialEq)]
pub enum Remainder {
    /// Nobody asked for it, or a person stopped it.
    Unasked,
    /// It is being read, while the beginning stays.
    Reading,
    /// It couldn't be read.
    Failed(Error),
    /// It showed before, and was let go of for the memory it took.
    LetGo,
}

impl ContentView {
    /// Whose it is: the item, and the content that it has.
    pub fn of(&self) -> (ItemId, Sha256) {
        (self.of.id, self.of.sha256)
    }

    /// What there is to show.
    pub fn shown(&self) -> &Load<Preview, Error> {
        &self.shown
    }

    /// How many of the item's bytes have come, while a file of it is fetched, or all of a text is read.
    pub fn read(&self) -> u64 {
        self.read
    }

    /// Why a recording probably won't play, where that was known before it was fetched.
    pub fn doubt(&self) -> Option<&Trouble> {
        self.doubt.as_ref()
    }

    /// How a person stands with it who wants to play it, where it is a recording that plays here, or may.
    pub fn playback(&self) -> Option<Playback> {
        match &self.shown {
            Load::Ready(Preview::Playable(..)) => Some(Playback::Unasked),
            Load::Ready(Preview::Recording(_)) => Some(Playback::Open),
            Load::Reading(_) if self.is_played() => Some(Playback::Coming(self.read)),
            // It may be known before anybody asks that the system lacks what plays it.
            Load::Failed(Error::Unplayed(_), _) => Some(Playback::Lost),
            Load::Failed(..) if self.is_played() => Some(Playback::Lost),
            _ => None,
        }
    }

    pub(crate) fn is_coming(&self) -> bool {
        matches!(self.playback(), Some(Playback::Coming(_)))
    }

    /// Whether it is a recording that a person asked to play, whatever has come of that.
    fn is_played(&self) -> bool {
        let is_recording = matches!(Kind::of(&self.of.media_type), Kind::Audio | Kind::Video);
        is_recording && self.asked == AskedFor::ByPerson
    }

    /// Whether a card stands for it: it can't be shown, or it is for a person to play.
    pub fn has_card(&self) -> bool {
        self.playback().is_some() || self.shown.shown().is_some_and(Preview::is_unshown)
    }

    /// How all of it stands, where the text that shows is the beginning of one that a person can ask for all of.
    pub fn rest(&self) -> Option<&Remainder> {
        let can_ask =
            matches!(&self.shown, Load::Ready(Preview::Text(text)) if text.part == Part::Beginning);
        can_ask.then_some(&self.rest)
    }

    /// How much memory the text takes that shows.
    pub(crate) fn weight(&self) -> usize {
        match self.shown.shown() {
            Some(Preview::Text(text)) => text.weight,
            _ => 0,
        }
    }

    /// Whether all of a text shows that a person asked for.
    fn is_asked_whole(&self) -> bool {
        self.asked == AskedFor::ByPerson
            && matches!(self.shown.shown(), Some(Preview::Text(text)) if text.part == Part::Whole)
    }
}

/// How an item's ingest goes.
#[derive(Debug, Clone, PartialEq)]
pub struct StagesView {
    pub(crate) turn: u64,
    pub(crate) stages: Stages,
    pub(crate) live: Live,
    /// Whether an end or a retry was told since the item was last held against them.
    pub(crate) is_told: bool,
    /// How they told that it goes on since it was last read: that it runs, of one that waited, or was retried, of one that was
    /// over. What becomes of that the next read says, so it doesn't seem to wait, or to be over, again meanwhile.
    pub(crate) news: Option<News>,
    pub(crate) history: History,
}

/// How the ingest goes on, as its events told.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct News {
    state: IngestState,
    /// Whether a read of the item was under way as the retry was heard, whose answer is older than that.
    is_newer: bool,
}

/// How far the service has told what happened before it was asked: all of that comes again at each connection, and nothing
/// marks its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum History {
    /// There is no connection yet to tell it.
    Awaited,
    /// It is being told, until nothing more has come for a moment. Each is the turn of a pause.
    Coming {
        /// Since the last of it came.
        quiet: u64,
        /// Since the first could come, so that an ingest which never pauses is known too.
        whole: u64,
    },
    /// What comes now is news.
    Told,
}

impl StagesView {
    /// Whether what happened before has been told. Until then the stages are being read, and what comes isn't news.
    pub fn knows_history(&self) -> bool {
        self.history == History::Told
    }

    /// How the ingest goes that was read as `read`.
    pub(crate) fn ingest(&self, read: &IngestState) -> IngestState {
        self.stages.lifted(self.latest(read))
    }

    fn latest<'a>(&'a self, read: &'a IngestState) -> &'a IngestState {
        self.news.as_ref().map_or(read, |it| &it.state)
    }

    /// Holds on to it where they tell that it goes on. That it `is_retried` is news only once what happened before is told.
    pub(crate) fn note_news(&mut self, detail: &Load<ItemDetail, Error>, is_retried: bool) {
        let Some(read) = detail.shown().map(|it| &it.item.ingest) else {
            return;
        };
        if is_retried && read.is_ended() && self.history == History::Told {
            self.news = Some(News {
                state: IngestState::Pending,
                is_newer: detail.is_reading(),
            });
        }
        let is_waiting = *self.latest(read) == IngestState::Pending;
        if is_waiting && self.ingest(read) == IngestState::Running {
            // That it runs its stages tell too, whatever is read of one that waits. Only the retry holds against a read.
            self.news = Some(News {
                state: IngestState::Running,
                is_newer: self.news.as_ref().is_some_and(|it| it.is_newer),
            });
        }
    }

    /// The item was read, or couldn't be. What was heard since that was asked for is newer, and stands until the next.
    pub(crate) fn item_read(&mut self, came_through: bool) {
        let is_newer = self
            .news
            .as_mut()
            .map(|it| std::mem::take(&mut it.is_newer));
        if came_through && is_newer == Some(false) {
            self.news = None;
        }
    }

    /// The stages, as far as they were told.
    pub fn stages(&self) -> &Stages {
        &self.stages
    }

    /// Whether more is still told.
    pub fn live(&self) -> &Live {
        &self.live
    }
}

/// A search, or the prompt for one.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchView {
    pub(crate) conditions: Conditions,
    pub(crate) asked: Option<Asked>,
    /// Which answer the matches came in.
    pub(crate) edition: u64,
}

/// A context's chat sessions, the newest first.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionsView {
    pub(crate) sessions: Growing<Entry<Session, SessionId>, Error>,
}

/// One chat session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionView {
    /// The session.
    pub session: SessionId,
    /// The sub-agent whose side shows, or `None` for the main agent's.
    pub agent: Option<SubagentId>,
}

/// How many entries the service gives at once when it isn't told, and at the most.
pub(crate) const PAGE_SIZES: (u16, u16) = (20, 100);

impl SessionsView {
    /// The sessions read so far, and what follows them.
    pub fn sessions(&self) -> &Growing<Entry<Session, SessionId>, Error> {
        &self.sessions
    }
}

/// A search that was asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// What to find.
    pub query: Query,
    /// What was found. While that is being read, what the search before it found stays.
    pub found: Load<Found, Error>,
}

impl ContextView {
    /// The page that shows or is being read.
    pub fn page(&self) -> &PageRequest {
        &self.page
    }

    /// Which page shows, or which was asked for where that can't be read. `None` until a page has been.
    pub fn paging(&self) -> Option<Paging> {
        self.covered.shown().map(Covered::paging).or_else(|| {
            let last = self.last?;
            let number = match self.page.at {
                At::Number(number) => number,
                At::First => NonZeroU64::MIN,
                // The service names none: it is the one after what was read.
                At::After(_) => last.number.saturating_add(1),
            };
            let size = self.page.size.map_or(last.size, |it| it.get().into());
            // What follows is known of the page that was read alone.
            let is_last = (number, size) == (last.number, last.size);
            Some(Paging {
                number,
                size,
                has_more: is_last && last.has_more,
                ..last
            })
        })
    }

    /// The page's number as its field has it: what is being typed, or the one that shows.
    pub fn number(&self) -> String {
        let shown = self.paging().map(|it| it.number);
        let typed = self.typed.clone();
        typed.unwrap_or_else(|| shown.map_or(String::new(), |number| number.to_string()))
    }

    /// Whether another page than the one that shows was asked for, and is still being read.
    pub fn is_turning(&self) -> bool {
        let Some(shown) = self.covered.shown() else {
            return self.covered.is_reading();
        };
        let is_other = match &self.page.at {
            At::First => shown.number() != NonZeroU64::MIN,
            At::Number(number) => shown.number() != *number,
            At::After(_) => true,
        };
        let size = self.page.size.map(|size| usize::from(size.get()));
        self.covered.is_reading() && (is_other || size.is_some_and(|it| it != shown.page.size))
    }

    /// Lets go of another page that was asked for and hasn't come: what a person comes back to is what they left.
    fn keep_page(&mut self) {
        if self.is_turning()
            && let Some(shown) = self.covered.shown()
        {
            let size = u16::try_from(shown.page.size)
                .ok()
                .and_then(NonZeroU16::new);
            self.page = PageRequest {
                at: At::Number(shown.number()),
                size: size.or(self.page.size),
            };
        }
    }

    /// Which answer the items that show came in, by a number that no other has had: the same as long as they are.
    pub fn edition(&self) -> u64 {
        self.edition
    }

    /// The items.
    pub fn covered(&self) -> &Load<Covered, Error> {
        &self.covered
    }
}

impl ItemView {
    /// The item's id.
    pub fn id(&self) -> ItemId {
        self.id
    }

    /// The item.
    pub fn detail(&self) -> &Load<ItemDetail, Error> {
        &self.detail
    }

    /// Names for the links of its [`origin`](Self::origin) and for the contexts it is placed in, or `None` until they are
    /// read. What has no name here shows its id. The chosen context isn't among them for being one of those: its path is
    /// read already.
    pub fn names(&self) -> Option<&Names> {
        self.names.shown()
    }

    /// What is in the item, once the item itself is read.
    pub fn content(&self) -> Option<&ContentView> {
        self.content.as_ref()
    }

    /// Lets go of what is in it, which is read again when it shows: where a person had asked for all of it, only its
    /// beginning is, until they ask again.
    pub(crate) fn let_go_of_content(&mut self) {
        let content = self.content.take();
        self.lost_whole |= content.is_some_and(|it| it.is_asked_whole());
    }

    /// How its ingest goes, for a file.
    pub fn stages(&self) -> Option<&StagesView> {
        self.stages.as_ref()
    }

    /// The stages themselves. `None` for an ingest that is over for as long as its events may come still. The service keeps those for a
    /// week only, and after that the stages stand as the item says that they ended.
    pub fn steps(&self) -> Option<[Stage; 5]> {
        let view = self.stages.as_ref()?;
        let (told, ingest) = (&view.stages, self.ingest()?);
        let is_untold = *told == Stages::default() && ingest.is_ended() && !view.knows_history();
        (!is_untold).then(|| told.each(&ingest))
    }

    /// The step at which its ingest failed, as [`Self::steps`] has it, and which of them it is, once all that is kept has been told:
    /// what came before is told again, too, and where an earlier attempt failed is no news. Why is that step's
    /// [reason](Stage::reason), where anybody says so.
    pub fn failed_at(&self) -> Option<(usize, Stage)> {
        self.stages().filter(|it| it.knows_history())?;
        self.ingest().filter(IngestState::is_ended)?;
        let mut steps = self.steps()?.into_iter().enumerate();
        steps.find(|(_, it)| it.standing == Standing::Failed)
    }

    /// The state of its ingest, as the events or the item tell it.
    pub fn ingest(&self) -> Option<IngestState> {
        let read = &self.detail.shown()?.item.ingest;
        let stages = self.stages.as_ref();
        Some(stages.map_or_else(|| read.clone(), |it| it.ingest(read)))
    }

    /// Where an analysis came from.
    pub fn origin(&self) -> Option<&Origin> {
        match &self.detail.shown()?.origin {
            Provenance::Known(origin) => Some(origin),
            Provenance::None | Provenance::Unreadable => None,
        }
    }

    /// Whether it has an origin that this client can't read.
    pub fn has_unreadable_origin(&self) -> bool {
        let detail = self.detail.shown();
        detail.is_some_and(|it| it.origin == Provenance::Unreadable)
    }

    /// The places its origin leads to, in the order they are said. The items are seen from the context the citations were
    /// found in.
    pub fn leads(&self) -> Vec<(Lead, Location)> {
        let Some(origin) = self.origin() else {
            return Vec::new();
        };
        let home = origin.context;
        let session = |agent| Location::Session {
            context: home,
            session: origin.session,
            agent,
        };
        let mut leads = vec![(Lead::Context, Location::Context(home))];
        let (mut context, mut subagent) = (home, None);
        if let Making::Bound {
            target,
            subagent: made_by,
            ..
        } = &origin.making
        {
            leads.push((Lead::Target, Location::Context(*target)));
            (context, subagent) = (*target, made_by.as_ref());
        }
        let item = |item| Location::Item { context, item };
        leads.push((Lead::Session, session(None)));
        leads.extend(subagent.map(|it| (Lead::Subagent, session(Some(it.id)))));
        let continues = subagent.and_then(|it| it.continues);
        leads.extend(continues.map(|it| (Lead::Continues, item(it))));
        for (text, cited) in origin.citations.iter().enumerate() {
            let places = cited.occurrences.iter().enumerate();
            leads.extend(places.map(|(at, it)| (Lead::Cited(text, at), item(it.item))));
        }
        leads
    }

    /// The contexts it is placed in, the earliest first. None until it is read.
    pub(crate) fn placements(&self) -> &[ContextId] {
        self.detail.shown().map_or(&[], |it| &it.item.placements)
    }

    /// Whether its origin or a place of it names this context, by a link or on the way to one.
    pub(crate) fn names_context(&self, context: ContextId) -> bool {
        let is_led_to = |(_, to): (Lead, Location)| to == Location::Context(context);
        let ways = self.names().into_iter().flat_map(|it| &it.contexts);
        let mut on_ways = ways.flat_map(|(_, path)| path.contexts());
        self.placements().contains(&context)
            || self.leads().into_iter().any(is_led_to)
            || on_ways.any(|it| it.id() == context)
    }

    /// Whether its origin names this item.
    pub(crate) fn names_item(&self, item: ItemId) -> bool {
        let is_it = |to: &Location| matches!(to, Location::Item { item: own, .. } if *own == item);
        self.leads().iter().any(|(_, to)| is_it(to))
    }

    /// Whether the system prompt shows that an analysis was made with, which a person asks for.
    pub fn shows_prompt(&self) -> bool {
        self.shows_prompt
    }
}

impl SearchView {
    /// What narrows it.
    pub fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    /// Asks it again if it failed and `may` says so of why.
    fn ask_again(&mut self, may: impl Fn(&Error) -> bool) {
        let asked = self.asked.as_mut();
        if let Some(asked) = asked.filter(|it| it.found.error().is_some_and(may)) {
            asked.found.again();
        }
    }

    /// The search, or `None` before anything was asked, when the view prompts for it.
    pub fn asked(&self) -> Option<&Asked> {
        self.asked.as_ref()
    }

    /// A number for the answer that shows, another for each that found something else.
    pub fn edition(&self) -> u64 {
        self.edition
    }

    /// What was found that shows now.
    pub fn found(&self) -> Option<&Found> {
        self.asked.as_ref()?.found.shown()
    }

    /// Goes on showing what the search `before` this one found, until its own answer is there.
    pub(crate) fn follow(&mut self, before: &Self) {
        if let Some(asked) = &mut self.asked {
            asked.found = Load::Reading(before.found().cloned());
            self.edition = before.edition;
        }
    }

    /// The conditions the service refused, by their place.
    pub fn refused(&self) -> &[usize] {
        match self.asked.as_ref().and_then(|asked| asked.found.error()) {
            Some(Error::Conditions { refused, .. }) => refused,
            _ => &[],
        }
    }

    pub(crate) fn terms(&self) -> Terms {
        Terms {
            query: self.asked.as_ref().map(|asked| asked.query.clone()),
            conditions: self.conditions.clone(),
        }
    }
}

impl View {
    /// What shows first at `location`.
    pub(crate) fn at(location: Location) -> Self {
        match location {
            Location::Context(_) => Self::Context(ContextView {
                page: PageRequest::default(),
                typed: None,
                covered: Load::Reading(None),
                last: None,
                edition: 0,
                is_instead: false,
            }),
            Location::Item { item, .. } => Self::Item(Box::new(ItemView {
                id: item,
                found_in: None,
                detail: Load::Reading(None),
                names: Load::Reading(None),
                content: None,
                lost_whole: false,
                stages: None,
                shows_prompt: false,
            })),
            Location::Search { terms, .. } => Self::Search(SearchView {
                conditions: terms.conditions,
                edition: 0,
                asked: terms.query.map(|query| Asked {
                    query,
                    found: Load::Reading(None),
                }),
            }),
            Location::Chats => Self::Chats,
            Location::Sessions(_) => Self::Sessions(SessionsView {
                sessions: Growing::reading(),
            }),
            Location::Session { session, agent, .. } => {
                Self::Session(SessionView { session, agent })
            }
            Location::Signals => Self::Signals(Box::default()),
            Location::Unknown(path) => Self::Unknown(path),
        }
    }

    pub(crate) fn location(&self, context: ContextId) -> Location {
        match self {
            Self::Context(_) => Location::Context(context),
            Self::Item(view) => Location::Item {
                context,
                item: view.id,
            },
            Self::Search(view) => Location::Search {
                context,
                terms: view.terms(),
            },
            Self::Chats => Location::Chats,
            Self::Sessions(_) => Location::Sessions(context),
            Self::Session(view) => Location::Session {
                context,
                session: view.session,
                agent: view.agent,
            },
            Self::Signals(_) => Location::Signals,
            Self::Unknown(path) => Location::Unknown(path.clone()),
        }
    }

    /// Reads what shows again since a person asks for it: as [`read_again`](Self::read_again), and a search that failed is
    /// asked again whyever it did.
    pub(crate) fn ask_again(&mut self) {
        match self {
            Self::Search(view) => view.ask_again(|_| true),
            _ => self.read_again(),
        }
    }

    /// Reads what shows again since something happened. What a search found is the answer to a question a person asked
    /// then, and to ask it costs the service an embedding: it is asked again only where it failed for what can pass, and not
    /// where the service refused it.
    pub(crate) fn read_again(&mut self) {
        match self {
            Self::Context(view) => view.covered.again(),
            Self::Item(view) => view.detail.again(),
            Self::Search(view) => view.ask_again(Error::is_transient),
            Self::Sessions(view) => {
                let (usual, most) = PAGE_SIZES;
                let held = view.sessions.entries().len();
                view.sessions.restart(again(held, usual, most));
            }
            Self::Chats | Self::Session(_) | Self::Signals(_) | Self::Unknown(_) => {}
        }
    }

    /// Lets go of what is large, listened to, or half typed, as the view is left for another that a person may come back from.
    pub(crate) fn put_away(&mut self) {
        match self {
            Self::Item(view) => {
                view.stages = None;
                // A text stays, since a person comes back to all that was read of it.
                let is_text =
                    |it: &mut ContentView| matches!(it.shown, Load::Ready(Preview::Text(_)));
                view.content = view.content.take_if(is_text);
                if let Some(content) = &mut view.content {
                    content.rest = Remainder::Unasked;
                }
            }
            Self::Context(view) => {
                (view.typed, view.is_instead) = (None, false);
                view.keep_page();
            }
            _ => {}
        }
    }

    /// Lets go of whatever was read, and keeps what the person chose: where it is, and a list's page and its size.
    pub(crate) fn let_go(&mut self) {
        match self {
            Self::Context(view) => view.covered = Load::Reading(None),
            Self::Item(view) => {
                (view.detail, view.names) = (Load::Reading(None), Load::Reading(None));
                view.let_go_of_content();
            }
            Self::Search(view) => {
                if let Some(asked) = &mut view.asked {
                    asked.found = Load::Reading(None);
                }
            }
            Self::Sessions(view) => view.sessions = Growing::reading(),
            Self::Chats | Self::Session(_) | Self::Signals(_) | Self::Unknown(_) => {}
        }
    }

    /// How much memory the text takes that it holds.
    pub(crate) fn weight(&self) -> usize {
        match self {
            Self::Item(view) => view.content.as_ref().map_or(0, ContentView::weight),
            _ => 0,
        }
    }

    pub(crate) fn waits_for(&self, context: ContextId) -> Option<Request> {
        match self {
            Self::Context(view) => view
                .covered
                .is_reading()
                .then(|| Request::Covered(context, view.page.clone())),
            Self::Item(view) if view.detail.is_reading() => Some(Request::Item(view.id)),
            Self::Item(view) => {
                let (mut contexts, mut items) = (Vec::new(), Vec::new());
                for (_, link) in view.leads() {
                    match link {
                        Location::Context(it) if !contexts.contains(&it) => contexts.push(it),
                        Location::Item { item, .. } if !items.contains(&item) => items.push(item),
                        _ => {}
                    }
                }
                for place in view.placements().iter().take(NAMED) {
                    if *place != context && !contexts.contains(place) {
                        contexts.push(*place);
                    }
                }
                let is_named =
                    !view.names.is_reading() || (contexts.is_empty() && items.is_empty());
                (!is_named).then_some(Request::Names(view.id, contexts, items))
            }
            Self::Search(view) => {
                let asked = view
                    .asked
                    .as_ref()
                    .filter(|asked| asked.found.is_reading())?;
                Some(Request::Search(Search {
                    context,
                    query: asked.query.clone(),
                    conditions: view.conditions.clone(),
                    size: None,
                }))
            }
            Self::Sessions(view) => {
                let page = view.sessions.awaited()?;
                Some(Request::Sessions(context, page.clone()))
            }
            Self::Chats | Self::Session(_) | Self::Signals(_) | Self::Unknown(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{At, ContextView, Load, NonZeroU64, PageRequest, Paging};

    /// The client asks for no page of items by what came before it, but a request can.
    #[test]
    fn a_page_asked_for_by_what_came_before_it_is_the_one_after() {
        let last = Paging {
            number: NonZeroU64::MIN,
            size: 20,
            total: None,
            has_more: true,
        };
        let view = ContextView {
            page: PageRequest {
                at: At::After("a".into()),
                size: None,
            },
            typed: None,
            covered: Load::Reading(None),
            last: Some(last),
            edition: 0,
            is_instead: false,
        };
        let expected = Paging {
            number: NonZeroU64::MIN.saturating_add(1),
            has_more: false,
            ..last
        };
        assert_eq!(view.paging(), Some(expected));
    }
}
