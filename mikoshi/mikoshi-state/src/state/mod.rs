//! Everything the client shows, and what each command does to it.
//!
//! This module is the shell of one store (the Elm Architecture): it holds the state and says which part each
//! command, change, and answer belongs to. Three are closed modules, whose data only their own commands and answers
//! change: [`crate::settings`], [`crate::uploads`] and `crate::drafts`. `settings_held`, `uploads_held` and `drafts_held`
//! turn their events into notices and the outbox. Each other feature is still a file of `State`, sharing its privacy, with whether its commands can be run,
//! what they do, and what its answers change: `places`, `areas`, `contexts`, `items`, `content`, `search`, `rules`, `signals`,
//! and for chat `chat`, `conversations`, `posts`, `decisions`, `answers`, and `keep`. The rest is what they share: `overlay` is
//! what is open on top and what that covers, `changes` sends a change and takes it back, `fresh` reads again
//! what an event made old, and `focus` keeps the focus on something a person can use.

mod answers;
mod areas;
mod beside;
mod changes;
mod chat;
mod chats_deleted;
mod content;
mod contexts;
mod conversations;
mod copying;
mod decisions;
mod doubts;
mod drafts_held;
mod ended;
mod focus;
mod fresh;
mod items;
mod keep;
mod list_beside;
mod overlay;
mod places;
mod posts;
mod removals;
mod rules;
mod search;
mod settings_held;
mod signals;
mod stopped;
mod undo;
mod uploads_held;

use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::{ContextId, SessionId};
use mikoshi_domain::time::Zone;
use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::always::Always;
use crate::area::{self, Areas};
use crate::chat::Chat;
use crate::command::{Command, Field, NoticeKey, Pick, Refusal, Task};
use crate::conversations::Conversations;
use crate::details::Details;
use crate::dialog::Dialog;
use crate::disk::Left;
use crate::doubt::{Doubts, Keep};
use crate::drafts;
use crate::focus::{Focus, InHeader, InView};
use crate::handed::Came;
use crate::kept_answers::KeptAnswers;
use crate::kit::history::History;
use crate::kit::load::Load;
use crate::kit::notices::{Notice, Notices};
use crate::kit::turns::Turns;
use crate::location::Location;
use crate::picker::Picker;
use crate::request::{Answer, Heard, Listen, Report, Request, Source, Wait};
use crate::settings;
use crate::tree::{Tree, TreeId};
use crate::uploads;
use crate::view::View;
use beside::Beside;
use changes::Sending;
use fresh::{Pin, Topic};
use list_beside::ListBeside;
pub(crate) use list_beside::begins_chat;
use overlay::{Overlay, Pane};
use places::{Called, Kept, Step};
use posts::Post;
use stopped::Stopped;
use undo::Undo;

pub use content::{Loudness, Save, Saving};
use copying::Copies;
pub use copying::{Copying, Opens};
pub use ended::AllNotices;
use ended::Ended;
pub use fresh::Live;

/// What a person is told where the machine's time zone can't be read.
const NO_ZONE: &str =
    "Times are shown and typed in UTC, since this machine's time zone can't be read.";

/// How many rounds of answers [`State::settle_with`] gives: each is for what the one before had the state ask. The
/// longest that the state goes on by itself is the way down a tree, [`REVEALED`](crate::tree::REVEALED) pages, and this is twice
/// that.
pub const ROUNDS: usize = 2 * crate::tree::REVEALED;

/// How a client opens.
#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    /// Where.
    pub location: Location,
    /// The person's time zone, or why it couldn't be read. Then times are in UTC, and a notice says so.
    pub zone: Result<Zone, Error>,
    /// Whether the window has room for the side pane beside the view.
    pub is_wide: bool,
    /// What the client before this one [left](crate::disk::Disk::open) on this machine.
    pub left: Left,
    /// Whether it listens to what others change. Without, what shows is as old as its last read.
    pub is_live: bool,
    /// Where what a person downloads goes, if the system says.
    pub downloads: Option<PathBuf>,
    /// Whether this system opens a copy of a file in another program. Where it doesn't, nothing offers that.
    pub opens_copies: bool,
    /// Whether it may only read at the service, which refuses every command that [writes](Command::writes).
    pub is_read_only: bool,
}

impl Start {
    /// A wide window at the root, with the side pane, which listens, for a person in `zone`. There is no start without
    /// one: a wrong zone shows as nothing but a time that is hours off.
    pub fn in_zone(zone: Zone) -> Self {
        Self {
            location: Location::HOME,
            zone: Ok(zone),
            is_wide: true,
            left: Left::default(),
            is_live: true,
            downloads: None,
            opens_copies: false,
            is_read_only: false,
        }
    }
}

/// What happened, which the state hands the frame loop by its outbox, [`State::events`].
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// What became of a change.
    Reported(Box<Report>),
    /// What a person is to be told, such as that a session waits for a decision, or an upload ended.
    Told(String),
    /// The same of a session. Where that shows, the UI may say these words in their place already.
    ToldOf {
        /// The session.
        session: SessionId,
        /// What there is to tell, as the session says it where it shows.
        what: String,
        /// The same with which session it is.
        text: String,
    },
    /// The shell is to ask the person for this with the system's own dialog. Its answer comes back as a command
    /// that carries all of it.
    PickWanted(Pick),
    /// The dialog that wanted [files](Pick::Files) has gone, so the shell closes the system's, if one is open still: what is
    /// picked there would come where nobody waits for it.
    PickOver,
    /// The shell is to put this on the clipboard.
    CopyWanted(String),
    /// This has come to the open upload dialog, and the UI is to bring it into view, once. The focus stays where it is.
    FilesCame(Came),
    /// The UI is to move the focus here, at once where the control is there and can have it, and otherwise not at
    /// all, as the DOM's `focus()` does. The UI owns the focus; the state keeps none.
    FocusRequested(Focus),
    /// The UI is to give the focus back to what had it before it came to a control, where it is there still, and to leave
    /// everything where it is scrolled.
    FocusReturned {
        /// The control that is left.
        from: Focus,
        /// Where it goes if what had it is gone.
        to: Focus,
    },
}

impl std::fmt::Display for Event {
    /// What a person is told of it; nothing for what only the UI acts on.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reported(report) => report.fmt(f),
            Self::Told(text) | Self::ToldOf { text, .. } => f.write_str(text),
            Self::PickWanted(_)
            | Self::PickOver
            | Self::CopyWanted(_)
            | Self::FilesCame(_)
            | Self::FocusRequested(_)
            | Self::FocusReturned { .. } => Ok(()),
        }
    }
}

impl Event {
    /// What a person is to hear of it, if anything.
    pub fn told(&self) -> Option<String> {
        match self {
            Self::Reported(_) | Self::Told(_) | Self::ToldOf { .. } => Some(self.to_string()),
            Self::PickWanted(_)
            | Self::PickOver
            | Self::CopyWanted(_)
            | Self::FilesCame(_)
            | Self::FocusRequested(_)
            | Self::FocusReturned { .. } => None,
        }
    }
}

/// Everything the client shows. Only commands and answers change it, so every state is one a person could
/// reach, and no two parts of it disagree.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    zone: Zone,
    /// Whether that is the machine's own, and not UTC for want of one.
    has_own_zone: bool,
    history: History<Step>,
    /// What the disk has of where the client is.
    kept: Kept,
    /// The step that shows: the visit that first opened it.
    step: u64,
    selected: ContextId,
    path: Load<Path, Error>,
    /// What a context was called when its path was last read, for where that can't be read any more.
    was_called: Option<Called>,
    view: View,
    tree: Tree,
    pane: Pane,
    details: Details,
    areas: Areas,
    /// What shows of the chats beside the view, where the layout has both.
    beside: Option<Beside>,
    /// The list that what shows was opened from, where the layout has both.
    list: Option<ListBeside>,
    /// The step of what a person going down the list has only passed so far.
    passed: Option<u64>,
    /// Where the person was last in each area.
    left: area::Left,
    settings: settings::Model,
    uploads: uploads::Model,
    saves: Vec<Save>,
    loudness: Loudness,
    /// How the last download of each item ended.
    saved: Ended,
    /// The copies that are being opened, or were.
    copies: Copies,
    /// What is typed in the search and wasn't asked.
    unasked: Option<String>,
    overlay: Option<Overlay>,
    notices: Notices<NoticeKey, Location>,
    stopped: Stopped,
    sending: Option<Sending>,
    doubts: Doubts,
    undo: Option<Undo>,
    turns: Turns,
    asked_in: u64,
    /// How many views have opened: a view's controls are new ones in each.
    visits: u64,
    /// How many dialogs have opened: each is a layer of its own.
    dialogs: u64,
    /// Whether the person has been at the name in the open dialog, and gone on.
    name_was_left: bool,
    chats: Vec<Chat>,
    conversations: Conversations,
    always: Always,
    kept_answers: KeptAnswers,
    posts: Vec<Post>,
    drafts: drafts::Model,
    /// What happened since the frame loop last asked, for [`State::events`].
    outbox: Vec<Event>,
    is_live: bool,
    is_read_only: bool,
    downloads: Option<PathBuf>,
    /// Whether this system opens a copy of a file in another program.
    opens_copies: bool,
    live: Live,
    pins: Vec<Pin>,
}

/// What shows.
impl State {
    /// The state a client opens in, waiting for its first reads.
    pub fn new(start: Start) -> Self {
        let Left {
            settings,
            place,
            uploads,
            news,
        } = start.left;
        let (uploads, found) = uploads::Model::take_up(uploads, start.is_read_only);
        let mut state = Self {
            zone: Zone::UTC,
            has_own_zone: false,
            history: History::default(),
            kept: Kept::new(place),
            step: 0,
            selected: ContextId::ROOT,
            path: Load::Reading(None),
            was_called: None,
            view: View::Signals(Box::default()),
            tree: Tree::new(),
            details: Details::default(),
            pane: if start.is_wide {
                Pane::Docked
            } else {
                Pane::Drawer { is_open: false }
            },
            areas: Areas::Tabs,
            list: None,
            passed: None,
            beside: None,
            left: area::Left::default(),
            settings: settings::Model::new(settings),
            uploads,
            saves: Vec::new(),
            loudness: Loudness::default(),
            saved: Ended::default(),
            copies: Copies::default(),
            unasked: None,
            overlay: None,
            notices: Notices::default(),
            stopped: Stopped::default(),
            sending: None,
            doubts: Doubts::default(),
            undo: None,
            turns: Turns::default(),
            asked_in: 0,
            visits: 0,
            dialogs: 0,
            name_was_left: false,
            chats: Vec::new(),
            conversations: Conversations::default(),
            always: Always::default(),
            kept_answers: KeptAnswers::default(),
            posts: Vec::new(),
            drafts: drafts::Model::default(),
            outbox: news.into_iter().map(Event::Told).collect(),
            is_live: start.is_live,
            is_read_only: start.is_read_only,
            downloads: start.downloads,
            opens_copies: start.opens_copies,
            live: Live::default(),
            pins: Vec::new(),
        };
        state.take_upload_events(found);
        state.show(start.location);
        state.take_zone(start.zone);
        state.settled();
        state
    }

    /// Takes the person's zone. Without one it stays UTC, and a person is told that, by eye as well: nothing else about a
    /// time says that it is hours off.
    fn take_zone(&mut self, zone: Result<Zone, Error>) {
        match zone {
            Ok(zone) => (self.zone, self.has_own_zone) = (zone, true),
            Err(_) => {
                let text = NO_ZONE.to_owned();
                let to = self.location();
                let notice = Notice {
                    text: text.clone(),
                    to,
                };
                let _ = self.notices.set(NoticeKey::Zone, notice);
                self.tell(text);
            }
        }
    }

    /// Where the client is. Of a view and the chats beside it, that is the one which a person went to last.
    pub fn location(&self) -> Location {
        let beside = self.beside.filter(|it| it.is_last);
        beside.map_or_else(|| self.view_place(), |it| it.talk.location())
    }

    /// The selected context, which is the one the location is in, or was in last when it spans every context.
    pub fn selected(&self) -> ContextId {
        self.selected
    }

    /// The way down to the selected context.
    pub fn path(&self) -> &Load<Path, Error> {
        &self.path
    }

    /// What the main pane shows.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// The side pane's tree, or the open dialog's, when it has one.
    pub fn tree(&self, tree: TreeId) -> Option<&Tree> {
        match tree {
            TreeId::Side => Some(&self.tree),
            TreeId::Target => self.dialog()?.picker().map(Picker::tree),
        }
    }

    /// The context a tree marks: the selected one, or the one chosen in the open dialog.
    pub fn marked(&self, tree: TreeId) -> Option<ContextId> {
        match tree {
            TreeId::Side => Some(self.selected),
            TreeId::Target => self.dialog()?.picker()?.chosen().map(|it| it.id),
        }
    }

    /// Whether the client may only read at the service: a condition that holds from its start to its end.
    pub fn is_read_only(&self) -> bool {
        self.is_read_only
    }

    /// Why what shows isn't kept up to date now, when it isn't. That is another fact than whether the service answers, which
    /// `native_http::presence` alone knows: it may answer every read and refuse to be listened to. The listening has lost it,
    /// or isn't connected and the way down failed for want of an answer, which a launch at a closed port says at once. It holds until the listening is back,
    /// which it tries by itself, and then what shows is read again. A read that fails while the listening holds, such as
    /// a 503, is that read's own trouble, shown with why and Try again.
    pub fn unreachable(&self) -> Option<&Error> {
        match &self.live {
            Live::Lost(error) => Some(error),
            Live::Waiting | Live::Reconnecting => {
                self.path.error().filter(|error| error.is_transient())
            }
            Live::Connected | Live::Ended => None,
        }
    }

    /// Whether something that shows couldn't be read: a person is told that the service is out of reach, or is offered to
    /// have the view read again.
    fn has_unread(&self) -> bool {
        let again = [Focus::View, Focus::List, Focus::Chat].map(|part| part(InView::Reload));
        self.unreachable().is_some() || again.iter().any(|it| self.control(it).is_some())
    }

    /// The zone times are shown and typed in.
    pub fn zone(&self) -> &Zone {
        &self.zone
    }

    /// Whether times are in UTC since the machine's zone couldn't be read, which each time in a filter says beside it: one
    /// that is hours off finds what wasn't asked for.
    pub fn lacks_zone(&self) -> bool {
        !self.has_own_zone
    }

    /// Everything the state waits for. Whoever runs it starts these, cancels what isn't among them any more,
    /// and hands what comes back to [`answer`](Self::answer).
    pub fn waits_for(&self) -> Vec<Wait> {
        let reads = self.reads().into_iter().map(|request| self.wait(request));
        let settings = self
            .settings
            .effects()
            .map(|wait| wait.map(Request::Settings));
        let writes = settings.into_iter().chain(self.place_write());
        let writes = writes.chain(self.uploads.writes());
        let sends = self.sends().into_iter().chain(writes);
        let unseen = self.drafts.waits().chain(self.unseen_removal());
        let unseen = unseen
            .chain(self.held_decisions())
            .chain(self.history_waits());
        sends.chain(reads).chain(unseen).collect()
    }

    fn reads(&self) -> Vec<Request> {
        let path = self.path.is_reading();
        let path = path.then_some(Request::Path(self.selected));
        let view = (!self.begins_beside()).then(|| self.view.waits_for(self.selected));
        let view = view.flatten();
        let list = self.list().and_then(|list| list.waits_for(self.selected));
        let trees = [TreeId::Side, TreeId::Target].into_iter();
        let pages = trees.filter_map(|id| Some((id, self.tree(id)?)));
        let pages = pages.flat_map(|(tree, read)| {
            read.waits_for()
                .map(move |(parent, page)| Request::Children(tree, parent, page.clone()))
        });
        let dialog = self.dialog().and_then(Dialog::waits_for);
        // The way down to the selected one is read already.
        let looks = self.doubts.looks().map(Request::Path);
        let looks = looks.filter(|it| Some(it) != path.as_ref());
        let rules: BTreeSet<ContextId> = self
            .doubts
            .rule_looks()
            .chain(self.always.rule_reads())
            .collect();
        let rules = rules.into_iter().map(Request::Rules);
        let rules = rules.filter(|it| Some(it) != dialog.as_ref());
        let looks: Vec<Request> = looks.chain(rules).collect();
        let mut wanted = self.ways_wanted();
        wanted.extend(self.always.way_reads());
        wanted.sort_unstable();
        wanted.dedup();
        let ways = wanted.into_iter().map(Request::Path);
        let ways = ways.filter(|it| Some(it) != path.as_ref());
        let ways: Vec<Request> = ways.filter(|it| !looks.contains(it)).collect();
        let reads = path
            .iter()
            .cloned()
            .chain(looks)
            .chain(ways)
            .chain(view)
            .chain(list);
        let reads = reads.chain(pages).chain(dialog);
        let chats: Vec<Request> = self.chat_reads();
        let kept = self.doubts.looks_at_kept().map(Keep::request);
        let kept: Vec<Request> = kept.filter(|it| !chats.contains(it)).collect();
        let chats = chats.into_iter().chain(kept).chain(self.cited_read());
        let names = self.names_of_contents();
        let all = self.conversations.awaited();
        let all = all.map(|(sought, page)| Request::Conversations(sought.clone(), page.clone()));
        reads.chain(chats).chain(names).chain(all).collect()
    }

    /// Everything the state listens to. Whoever runs it starts these, and cancels what isn't among them any
    /// more, which is how an answer is stopped. What comes goes to [`hear`](Self::hear), in order for each.
    pub fn listens(&self) -> Vec<Listen> {
        let events = self.is_live && self.live != Live::Ended;
        let events = events.then_some(Listen {
            turn: 0,
            source: Source::Events,
        });
        let posts = events.into_iter().chain(self.post_listens());
        let files = self.uploads.listens().chain(self.content_listens());
        let files = files.chain(self.copies_listen());
        posts.chain(files).chain(self.signals_listen()).collect()
    }

    /// What happened since this was last asked, oldest first, each once: the frame loop's outbox.
    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.outbox)
    }

    /// Tells a person `text`, by the outbox.
    fn tell(&mut self, text: String) {
        self.outbox.push(Event::Told(text));
    }

    fn next_turn(&mut self) -> u64 {
        self.turns.take()
    }
}

/// Commands.
impl State {
    /// Whether `command` can be run now, and why not. Every way of giving a command asks here, and nothing runs
    /// that it refuses.
    ///
    /// While a dialog or the drawer is open, what it covers is out of reach for a palette and a script too:
    /// they get [`Refusal::Covered`], as a key or a click on a covered control does. So the answer doesn't depend on who asks, and
    /// nobody's half-filled dialog is closed or overtaken by a command that never mentions it. Whoever means to
    /// leave it sends [`Command::Close`] first.
    ///
    /// So what the service tells unasked, such as an event, has to come in as an answer and never as a command,
    /// which a dialog would keep out. A shell that is handed a link while a dialog is open gets
    /// [`Refusal::Covered`] for it, and decides whether to send [`Command::Close`] first.
    pub fn check(&self, command: &Command) -> Result<(), Refusal> {
        if !self.reaches(command) {
            return Err(Refusal::Covered);
        }
        self.check_uncovered(command)
    }

    /// The same, as if nothing were open over what it acts on, which is what a control offers.
    pub(crate) fn check_uncovered(&self, command: &Command) -> Result<(), Refusal> {
        if self.is_read_only && command.writes() {
            return Err(Refusal::ReadOnly);
        }
        match command {
            Command::Open(_)
            | Command::OpenMatch(..)
            | Command::Reload
            | Command::ToggleContexts
            | Command::ToggleNotices
            | Command::ShowHelp
            | Command::ShowSettings
            | Command::SetWide(_)
            | Command::FitDetails(_)
            | Command::SeeOpened(_)
            | Command::SetAreas(..)
            | Command::EditSearch
            | Command::LeaveSearch
            | Command::Write(Field::Search, _) => Ok(()),
            Command::Write(Field::Chats, _) => self.check_find_chats(),
            Command::LookWithin(context) => self.check_look_within(*context),
            Command::GoToSetting(control) => self.check_setting(control.clone()),
            Command::GoToMissing => self.missing().map(|_| ()).ok_or(Refusal::NotThere),
            Command::Settings(command) => self.settings.check(command),
            Command::Look(row) | Command::GoInto(row) => self.check_row_of_list(*row),
            Command::Back => self.check_back(),
            Command::Forward => self.check_forward(),
            Command::ShowPage(number) => self.check_page(*number),
            Command::ShowPageSize(_) => self.check_page_size(),
            Command::ShowTypedPage | Command::Write(Field::Page, _) => self.check_typed_page(),
            Command::Close => self.check_close(),
            Command::Dismiss(key) => self.check_dismiss(key),
            Command::Expand(tree, id) => self.check_expand(*tree, *id),
            Command::Collapse(tree, id) => self.check_collapse(*tree, *id),
            Command::ReadMore(tree, id) => self.check_read_more(*tree, *id),
            Command::GoToRow(tree, key) => self.check_row(*tree, *key),
            Command::Begin(Task::CreateContext) => self.check_begin_create(),
            Command::Begin(Task::RenameContext | Task::MoveContext | Task::DeleteContext) => {
                self.check_begin_on_context()
            }
            Command::Begin(Task::EditRules) => self.check_begin_rules(),
            Command::Begin(Task::DeleteItem) => self.check_begin_delete_item(),
            Command::Begin(Task::RenameChat(context, session)) => {
                let known = self.known_session(*context, *session);
                known.map(|_| ()).ok_or(Refusal::NotThere)
            }
            Command::Begin(Task::DeleteChat(context, session)) => {
                self.check_begin_delete_chat(*context, *session)
            }
            Command::Begin(Task::FilterSearch) => self.check_begin_filters(),
            Command::Begin(Task::LookWithin) => self.check_find_chats(),
            Command::Begin(Task::Upload) => Ok(()),
            Command::Begin(Task::Citations) => self.check_begin_citations(),
            Command::Begin(Task::Answers) => self.check_begin_answers(),
            Command::Begin(Task::Events) => self.check_begin_events(),
            Command::Write(Field::Name | Field::AnswerName(_) | Field::Condition(_), _)
            | Command::Leave(_)
            | Command::ChooseKind(_)
            | Command::ChooseParent(_)
            | Command::ChooseTarget(_)
            | Command::EditFilter(_)
            | Command::EditRule(_) => self.check_edit(command),
            Command::Write(Field::Message, _) => self.check_message(),
            Command::Write(Field::Note(call), _) => self.check_note(*call),
            Command::ReadOlder => self.check_read_older(),
            Command::ReadMoreConversations => self.check_more_conversations(),
            Command::Say(address, message) => self.check_say(*address, message),
            Command::SendAgain(id) => self.check_send_again(*id),
            Command::EditUnsent(id) => self.check_edit_unsent(*id),
            Command::HoldDraft => self.writes_here().map(|_| ()),
            Command::Discard(id) | Command::CopyUnsent(id) => self.check_unsent(*id),
            Command::PutBack(id) => self.check_put_back(*id),
            Command::SendAnew(id) => self.check_send_anew(*id),
            Command::Stop(session) => self.check_stop(*session),
            Command::Choose(session, call, choice) => self.check_choose(*session, call, *choice),
            Command::Decide(session, call, approves, all) => {
                self.check_decide(*session, (call, *approves), all)
            }
            Command::AddNote(call) => self.check_note(*call),
            Command::Pick(Pick::Files(context)) => self.check_pick(*context),
            Command::Pick(Pick::Place(item)) => self.check_pick_place(item),
            Command::Upload(context, files) => self.check_upload(*context, files),
            Command::Take(handed) => self.check_take(handed),
            Command::LeaveOut(id) => self.check_leave_out(*id),
            Command::ClearRefused => self.check_clear_refused(),
            Command::LeaveAllOut => self.check_leave_all_out(),
            Command::ShowMoreFiles => self.check_more_files(),
            Command::ShowMoreUploads => self.check_more_uploads(),
            Command::Pause(id) => self.uploads.check_pause(*id),
            Command::GoOn(id) => self.uploads.check_go_on(*id),
            Command::Cancel(id) => self.uploads.check_cancel(*id),
            Command::Clear(id) => self.uploads.check_clear(*id),
            Command::Fetch => self.check_fetch(),
            Command::StopFetching => self.check_stop_fetching(),
            Command::SeePages(..) => self.pdf().map(|_| ()).ok_or(Refusal::NotThere),
            Command::TryPage(page) => self.check_try_page(*page),
            Command::Recording(playing) => self.check_playing(*playing),
            Command::ToggleDetails | Command::ShowTab(_) => self.check_details(),
            Command::ShowJob(job) => self.check_show_job(job),
            Command::TogglePrompt => self.check_prompt(),
            Command::Save(item, _) => self.check_save(item),
            Command::StopSaving(item) => self.check_stop_save(*item),
            Command::OpenCopy(item) => self.check_open_copy(*item),
            Command::StopOpening(item) => self.check_stop_opening(*item),
            Command::Change(change) => self.check_change(change),
            Command::Undo => self.check_undo(),
        }
    }

    /// Runs `command`, or says why not, and then nothing has changed. What has to be read or sent for it is
    /// in [`waits_for`](Self::waits_for) afterwards.
    pub fn run(&mut self, command: Command) -> Result<(), Refusal> {
        self.check(&command)?;
        self.end_undo_by(&command);
        self.apply(command)?;
        self.settled();
        Ok(())
    }

    fn apply(&mut self, command: Command) -> Result<(), Refusal> {
        match command {
            Command::Open(location) => self.open(location),
            Command::OpenMatch(text, item) => self.open_match(text, item),
            Command::Look(row) => self.look(row),
            Command::GoInto(row) => self.go_into(row),
            Command::Back => self.go_back(),
            Command::Forward => self.go_forward(),
            Command::Reload => self.reload(),
            Command::ShowPage(number) => self.show_page(number),
            Command::ShowPageSize(size) => self.show_page_size(size),
            Command::ShowTypedPage => self.show_typed_page(),
            Command::ToggleContexts => self.toggle_contexts(),
            Command::ToggleNotices => self.toggle_notices(),
            Command::Dismiss(key) => self.dismiss(&key),
            Command::ShowHelp => self.ask(Dialog::Help),
            Command::ShowSettings => self.ask(Dialog::Settings),
            Command::GoToSetting(control) => self.request_focus(Focus::Dialog(control)),
            Command::GoToMissing => self.go_to_missing(),
            Command::Settings(command) => self.apply_settings(command),
            Command::SetWide(is_wide) => self.fit_width(is_wide),
            Command::SetAreas(areas, focus) => self.set_areas(areas, focus),
            Command::Close => self.close(),
            Command::EditSearch => {
                self.put_over(None);
                self.request_focus(Focus::Header(InHeader::Search));
            }
            Command::LeaveSearch => {
                self.outbox.push(Event::FocusReturned {
                    from: Focus::Header(InHeader::Search),
                    to: self.heading(),
                });
            }
            Command::Expand(tree, id) => self.with_tree(tree, |tree| tree.open(id)),
            Command::Collapse(tree, id) => self.with_tree(tree, |tree| tree.close(id)),
            Command::ReadMore(tree, id) => self.with_tree(tree, |tree| tree.read_more(id)),
            Command::GoToRow(tree, key) => self.go_to_row(tree, key),
            Command::Begin(Task::CreateContext) => self.begin_create(),
            Command::Begin(Task::RenameContext) => self.begin_rename()?,
            Command::Begin(Task::MoveContext) => self.begin_move(),
            Command::Begin(Task::DeleteContext) => self.begin_delete_context(),
            Command::Begin(Task::EditRules) => self.begin_rules(),
            Command::Begin(Task::DeleteItem) => self.begin_delete_item()?,
            Command::Begin(Task::RenameChat(context, session)) => {
                self.begin_rename_chat(context, session)?;
            }
            Command::Begin(Task::DeleteChat(context, session)) => {
                self.begin_delete_chat(context, session)?;
            }
            Command::Begin(Task::FilterSearch) => self.begin_filters()?,
            Command::Begin(Task::LookWithin) => self.begin_look_within(),
            Command::Begin(Task::Upload) => self.begin_upload(),
            Command::Begin(Task::Citations) => self.begin_citations(),
            Command::Begin(Task::Answers) => self.ask(Dialog::Answers { tried: None }),
            Command::Begin(Task::Events) => self.ask(Dialog::Events),
            Command::Write(Field::Search, text) => self.write_query(text),
            Command::Write(Field::Chats, text) => self.find_chats(text),
            Command::LookWithin(context) => self.look_within(context),
            Command::Write(Field::Page, text) => self.write_page(text),
            Command::Write(Field::Name, text) => self.write_name(text),
            Command::Write(Field::AnswerName(seq), text) => self.write_answer_name(seq, text),
            Command::Write(Field::Condition(index), text) => self.write_condition(index, text),
            Command::Leave(field) => self.leave_field(field),
            Command::ChooseKind(kind) => self.choose_kind(kind),
            Command::ChooseParent(parent) => self.choose_parent(parent),
            Command::ChooseTarget(target) => self.choose_target(target),
            Command::EditFilter(edit) => self.edit_filter(edit),
            Command::EditRule(edit) => self.edit_rule(edit),
            Command::Write(Field::Message, text) => self.write_message(text),
            Command::Write(Field::Note(call), note) => self.write_note(call, note),
            Command::ReadOlder => self.read_older(),
            Command::ReadMoreConversations => self.conversations.read_on(),
            Command::Say(address, message) => self.say(address, message),
            Command::SendAgain(id) => self.send_again(id)?,
            Command::EditUnsent(id) => self.edit_unsent(id),
            Command::HoldDraft => self.hold_draft(),
            Command::Discard(id) => self.discard_unsent(id),
            Command::PutBack(id) => self.put_back(id),
            Command::CopyUnsent(id) => self.copy_unsent(id),
            Command::SendAnew(id) => self.send_anew(id)?,
            Command::Stop(session) => self.stop(session),
            Command::Choose(session, call, choice) => self.choose(session, &call, choice),
            Command::Decide(session, call, approves, all) => {
                self.decide(session, (&call, approves), all);
            }
            Command::AddNote(call) => self.add_note(call),
            Command::Pick(pick) => self.pick(pick),
            Command::Upload(context, files) => self.upload_into(context, files),
            Command::Take(handed) => self.take_files(handed),
            Command::LeaveOut(id) => self.leave_out(id),
            Command::ClearRefused => self.clear_refused(),
            Command::LeaveAllOut => self.leave_all_out(),
            Command::ShowMoreFiles => self.show_more_files(),
            Command::ShowMoreUploads => self.show_more_uploads(),
            Command::Pause(id) => self.uploads.pause(id, &mut self.turns),
            Command::GoOn(id) => {
                let event = self.uploads.go_on(id, &mut self.turns);
                self.take_upload_events([event]);
            }
            Command::Cancel(id) => {
                let event = self.uploads.cancel(id, &mut self.turns);
                self.take_upload_events([event]);
            }
            Command::Clear(id) => {
                let event = self.uploads.clear(id);
                self.take_upload_events([event]);
            }
            Command::Fetch => self.fetch(),
            Command::StopFetching => self.stop_fetching(),
            Command::SeePages(sight, now) => self.see_pages(sight, now),
            Command::TryPage(page) => self.try_page(page),
            Command::Recording(playing) => self.do_playing(playing),
            Command::ToggleDetails => self.toggle_details(),
            Command::ShowTab(tab) => self.details.tab = tab,
            Command::FitDetails(fit) => self.details.take_room(fit),
            Command::SeeOpened(step) => self.see_opened(step),
            Command::ShowJob(job) => self.show_job(&job),
            Command::TogglePrompt => self.toggle_prompt(),
            Command::Save(item, to) => self.save(item, to),
            Command::StopSaving(item) => self.stop_save(item),
            Command::OpenCopy(item) => self.open_copy(item),
            Command::StopOpening(item) => self.stop_opening(item),
            Command::Change(change) => self.change(change),
            Command::Undo => self.take_back(),
        }
        Ok(())
    }
}

/// What comes back.
impl State {
    /// Takes the answer to one of the [`waits_for`](Self::waits_for). One that nothing waits for any more
    /// changes nothing. What became of a change is an [`Event::Reported`].
    pub fn answer(&mut self, wait: &Wait, answer: Answer) {
        if !self.waits_for().contains(wait) {
            return;
        }
        let again = self.unpin(wait);
        if let Some(report) = self.take(wait, answer, &again) {
            self.outbox.push(Event::Reported(Box::new(report)));
        }
        if !again.is_empty() {
            self.touch(&again);
        }
        self.settled();
    }

    /// Whether what `listen` gives next has its turn. What hasn't is kept, with what follows it, until more has
    /// been heard.
    pub fn is_ready(&self, listen: &Listen, heard: &Heard) -> bool {
        self.has_turn(listen, heard)
    }

    /// Takes what one of the [`listens`](Self::listens) gives next. From one that nothing listens to any more it
    /// changes nothing. It never closes or covers anything, whatever is open.
    pub fn hear(&mut self, listen: &Listen, heard: Heard) {
        match (&listen.source, heard) {
            (Source::Events, Heard::Events(heard)) if self.is_live => {
                // What failed in a break too short to be a loss, or to be told of, is read again, as after one.
                let was_open = matches!(self.live, Live::Connected | Live::Reconnecting);
                let has_unread = self.has_unread() || self.conversations.is_unread();
                let heard = match heard {
                    Told::Connected { missed } => Told::Connected {
                        missed: missed || (was_open && has_unread),
                    },
                    heard => heard,
                };
                self.hear_event(heard);
            }
            (Source::Events, Heard::Lost) if self.is_live => self.live = Live::Ended,
            (Source::Events, _) => return,
            (Source::Message(..) | Source::Decisions(..), heard) => self.hear_post(listen, heard),
            _ if !self.listens().contains(listen) => return,
            (Source::Upload(id, _) | Source::Cancel(id, _), heard) => {
                let event = self.uploads.hear(*id, heard);
                self.take_upload_events(event);
            }
            (Source::Content(..), heard) => self.hear_content(heard),
            (Source::Page(..), heard) => self.hear_page(listen, heard),
            (Source::Recording(_), heard) => self.hear_recording(heard),
            (Source::Save(..), heard) => self.hear_save(listen, heard),
            (Source::Copy(_), heard) => self.hear_copy(listen, heard),
            (Source::Stages(_), heard) => self.hear_stage(heard),
            (Source::Signals, heard) => self.hear_signal(heard),
        }
        self.settled();
    }

    fn settled(&mut self) {
        self.number_calls();
        self.follow_conversations();
        self.follow_subject();
        self.follow_chat();
        self.see_chat();
        self.follow_unsent();
        self.follow_made();
        self.follow_always();
        self.send_checked();
        self.tell_of_slow_reads();
        self.ask_once_more();
        self.follow_stages();
        self.drop_pins();
        self.uploads.settle(self.is_read_only, &mut self.turns);
        self.keep_place();
    }

    /// Takes an answer, to be read `again` for these since something has happened that it may not hold.
    fn take(&mut self, wait: &Wait, answer: Answer, again: &[Topic]) -> Option<Report> {
        match (&wait.request, answer) {
            (Request::Path(id), Answer::Path(path)) => {
                self.take_look(*id, &path, again.contains(&Topic::Way(*id)));
                self.take_way(*id, &path);
                self.always.take_way(*id, &path);
                if *id == self.selected && self.path.is_reading() {
                    self.take_path(path);
                }
            }
            (Request::Children(tree, parent, page), Answer::Children(children)) => {
                self.take_children(*tree, *parent, page, children);
            }
            (Request::Covered(..), Answer::Covered(covered)) => self.take_covered(covered),
            (Request::Item(_), Answer::Item(detail)) => self.take_item(*detail),
            (Request::Names(..), Answer::Names(names)) => {
                self.take_removal_names(&wait.request, &names);
                self.take_names(&wait.request, names);
            }
            (Request::Search(_), Answer::Search(found)) => self.take_found(found),
            (Request::Sessions(_, page), Answer::Sessions(sessions)) => {
                self.take_sessions(page, sessions);
            }
            (Request::Conversations(_, page), Answer::Conversations(read)) => {
                self.take_conversations(page, read);
            }
            (Request::Session(context, session), Answer::Session(read)) => {
                // It may have been read for a change in doubt alone, while an answer streams into it.
                let is_awaited = self.awaited_chat(*session).as_ref() == Some(&wait.request);
                self.see_session(
                    (*context, *session),
                    read.as_ref().as_ref().map(|it| &it.session),
                    again.contains(&Topic::Kept(Keep::Session(*context, *session))),
                );
                if is_awaited {
                    self.take_session(*session, *read);
                }
            }
            (Request::SavedAs(context, session, seq), Answer::SavedAs(saved)) => {
                let of = (*context, *session, *seq);
                let is_old = again.contains(&Topic::Kept(Keep::Answer(of.0, of.1, of.2)));
                self.see_saved(of, saved, is_old);
            }
            (Request::Subagent(_, session, agent), Answer::Subagent(read)) => {
                self.take_subagent(*session, *agent, *read);
            }
            (Request::ContentName(content), Answer::ContentName(found)) => {
                self.take_content_name(*content, found);
            }
            (Request::Cited(items), Answer::Names(names)) => self.take_cited(items, names),
            (Request::Note(id, _), Answer::Note(written)) => {
                let event = self.uploads.note_written(*id, written);
                self.take_upload_events(event);
            }
            (Request::Place(_), Answer::Place(_)) => self.place_written(),
            (Request::Settings(request), Answer::Settings(written)) => {
                self.settings
                    .answer(&wait.clone().map(|_| request.clone()), written);
                self.take_settings_events();
            }
            (Request::Pause(_), Answer::Paused) => {
                self.drafts.seen(wait.turn);
                self.end_unseen_removal(wait.turn);
                self.let_decisions_go(wait.turn);
                self.end_history(wait.turn);
            }
            (Request::Rules(on), Answer::Rules(ruled)) => {
                self.take_rules(*on, *ruled, again.contains(&Topic::Rules(*on)));
            }
            (Request::Change(..), Answer::Change(result)) => return self.take_result(result),
            _ => {}
        }
        None
    }

    /// Answers what the state waits for with what `answer` makes of each request, and what it then waits for,
    /// until nothing is left or `answer` gives nothing more. What it leaves stays under way, so a test or a
    /// capture can show that too. What happened meanwhile is in [`events`](Self::events). A [pause](Request::Pause) is over
    /// only once nothing else is answered, since time goes by more slowly than any answer comes here.
    ///
    /// # Panics
    ///
    /// If each round of answers still has it wait for something else after [`ROUNDS`].
    pub fn settle_with(&mut self, mut answer: impl FnMut(&Request) -> Option<Answer>) {
        for _ in 0..ROUNDS {
            let waits = self.waits_for().into_iter();
            let (pauses, waits): (Vec<Wait>, Vec<Wait>) =
                waits.partition(|wait| matches!(wait.request, Request::Pause(_)));
            let mut answers_of = |waits: Vec<Wait>| -> Vec<(Answer, Wait)> {
                let waits = waits.into_iter();
                waits
                    .filter_map(|wait| Some((answer(&wait.request)?, wait)))
                    .collect()
            };
            let mut answers = answers_of(waits);
            if answers.is_empty() {
                answers = answers_of(pauses);
            }
            let before = self.waits_for();
            for (answer, wait) in answers {
                self.answer(&wait, answer);
            }
            if self.waits_for() == before {
                return;
            }
        }
        let waits = self.waits_for();
        panic!("settle_with: after {ROUNDS} rounds of answers it waits for {waits:?}");
    }
}
