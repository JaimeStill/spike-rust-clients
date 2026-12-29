//! Everything a person can ask of the client, as plain data.

use std::fmt;
use std::num::{NonZeroU16, NonZeroU64};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use mikoshi_domain::chat::{Decided, NewMessage, Pending, SessionName};
use mikoshi_domain::content::pdf::Sight;
use mikoshi_domain::contexts::{Context, Move, Name, NewContext};
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::filter::Op;
use mikoshi_domain::id::{ContextId, ItemId, RuleId, SessionId, SubagentId};
use mikoshi_domain::items::Item;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_domain::signals::JobId;

use crate::area::Areas;
use crate::details::{Fit, Tab};
use crate::drafts::UnsentId;
use crate::focus::{Focus, InDialog};
use crate::handed::{Handed, ListedId};
use crate::kit::controls::node_id;
use crate::location::Location;
use crate::numbers::CallNumber;
use crate::settings;
use crate::tree::{RowKey, TreeId};
use crate::uploads::UploadId;

/// What a person wants done. A click, a key, a menu, a screen reader, and a script all send the same one.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Go somewhere. A search is a place, so this also searches and filters.
    Open(Location),
    /// Go to an item from the match of a search that this text of it is, which the place then knows.
    OpenMatch(Sha256, ItemId),
    /// Open what this row leads to beside its list, where that [stays](crate::area::Areas::List), and leave the focus in the list.
    /// A click on the row sends it, and the UI does once a row has had the focus for a moment, so that a person who goes on down
    /// the list opens nothing on the way.
    Look(ListRow),
    /// Go into what this row leads to, and open that first where it isn't.
    GoInto(ListRow),
    /// Go back to the place before.
    Back,
    /// Go forward again.
    Forward,
    /// Read what shows again, the tree included. While all that failed is tried again already, this ends the rests between the
    /// tries, and leaves a request that is out as it is.
    Reload,
    /// Show or hide the side pane.
    ToggleContexts,
    /// Show or hide the notices.
    ToggleNotices,
    /// Take a notice away.
    Dismiss(NoticeKey),
    /// Show what the keys do.
    ShowHelp,
    /// Show what can be chosen about the client itself.
    ShowSettings,
    /// Goes to a control of the open settings, as a row's Up and Down do.
    GoToSetting(InDialog),
    /// Go to the first choice that the rule being written lacks, as a browser goes to the first field of a form that keeps it
    /// from being sent.
    GoToMissing,
    /// One of the settings': a choice, or what the catalog tells of the sets.
    Settings(settings::Command),
    /// The window has room for the side pane beside the view, or hasn't. The UI tells it when that changes.
    SetWide(bool),
    /// The layout shows the [areas](crate::area::Area) so. The UI tells it when that changes, as the window has room for both or no
    /// more, and what has the focus then: where there is room for one, the one that a person is in stays.
    SetAreas(Areas, Focus),
    /// Go to the search field.
    EditSearch,
    /// Leave the search field, keeping its text.
    LeaveSearch,
    /// Show a context's children in a tree.
    Expand(TreeId, ContextId),
    /// Hide them.
    Collapse(TreeId, ContextId),
    /// Read more of a context's children.
    ReadMore(TreeId, ContextId),
    /// Go to a row of a tree.
    GoToRow(TreeId, RowKey),
    /// Show another page of a context's items.
    ShowPage(NonZeroU64),
    /// Show the page whose number was typed, or the nearest there is. What isn't a number leaves the page that shows.
    ShowTypedPage,
    /// Show this many items a page, from the first page.
    ShowPageSize(NonZeroU16),
    /// Start on something that needs to be filled in or confirmed first.
    Begin(Task),
    /// Put away what is open on top, and whatever was filled in there.
    Close,
    /// Write this text in a field, in place of what is there.
    Write(Field, String),
    /// The person has been at this field of the open dialog, and goes on: from now it says what is wrong with it.
    Leave(Field),
    /// Make the new context of this kind.
    ChooseKind(Kind),
    /// Move the context into this one.
    ChooseParent(ContextId),
    /// Upload into this context.
    ChooseTarget(ContextId),
    /// Change the conditions being edited.
    EditFilter(FilterEdit),
    /// Change the rule being written.
    EditRule(RuleEdit),
    /// Show more of the sessions.
    ReadOlder,
    /// Show more of them.
    ReadMoreConversations,
    /// Have the list of every context's chats be of those of this context and of all beneath it, or of all again.
    LookWithin(Option<ContextId>),
    /// Send a message, and listen to its answer. It isn't a [`Change`], since an answer can take minutes, and
    /// changes wait for each other.
    Say(Address, NewMessage),
    /// Send a message that [wasn't sent](crate::state::State::unsent) once more, alone and as it is.
    SendAgain(UnsentId),
    /// Put it into the draft, before what is written there.
    EditUnsent(UnsentId),
    /// Send one whose session is gone as a new session in the same context.
    SendAnew(UnsentId),
    /// Put its text on the clipboard.
    CopyUnsent(UnsentId),
    /// Have the keys of the draft send nothing for a moment: the focus fell there from what had it, and a key may be on its way
    /// that was for that. What the person changes since is sent.
    HoldDraft,
    /// Give it up, until it is put back or the person goes on.
    Discard(UnsentId),
    /// Take a [`Discard`](Self::Discard) back.
    PutBack(UnsentId),
    /// Stop the answer that streams into a session. What the service has kept of it stays.
    Stop(SessionId),
    /// Choose on a call that waits for a decision, which has to wait still just as this has it: as the person was shown it.
    /// It is kept until the last of them is decided, and nothing is sent by it: where nothing is left to decide beside it,
    /// that takes [`Decide`](Self::Decide).
    Choose(SessionId, Pending, Choice),
    /// Choose on the last call that a session waits with: whether it may run. That sends all of these decisions, this one and
    /// those that were chosen before, and listens to the answer that goes on. They have to be just what is chosen then.
    Decide(SessionId, Pending, bool, Vec<Decided>),
    /// Have room to write what a denial of a call tells the agent.
    AddNote(CallNumber),
    /// Ask the person for files or for a place, which the shell does with the system's own dialog.
    Pick(Pick),
    /// Upload these files into a context. Like a message it isn't a [`Change`], since it can take hours. Only the
    /// upload dialog sends it, which lists them.
    Upload(ContextId, Vec<PathBuf>),
    /// Take files that the system handed over. Those picked for the context that the upload dialog still has chosen are
    /// uploaded there, since the person has just seen both. All others are listed in that dialog, which opens for them,
    /// and wait for the person's word.
    Take(Handed),
    /// Take a listed file off the list, so that it isn't uploaded.
    LeaveOut(ListedId),
    /// Take every listed file off the list.
    LeaveAllOut,
    /// Put away what is said of files that weren't taken.
    ClearRefused,
    /// Show more rows of the open dialog's list of files.
    ShowMoreFiles,
    /// Show more rows of its uploads.
    ShowMoreUploads,
    /// Stop an upload for now.
    Pause(UploadId),
    /// Go on with an upload that was paused or failed.
    GoOn(UploadId),
    /// Give an upload up.
    Cancel(UploadId),
    /// Take a finished upload off the list.
    Clear(UploadId),
    /// Read the content that couldn't be read, or that is too large to read unasked: all of a text, whose beginning shows.
    Fetch,
    /// Stop reading all of a text. Its beginning stays.
    StopFetching,
    /// This shows of the PDF, as of this moment. The UI tells it when that changes, and once more when the width has
    /// [settled](mikoshi_domain::content::pdf::Pdf::settles).
    SeePages(Sight, Instant),
    /// Draw this page of the PDF again, which couldn't be drawn.
    TryPage(usize),
    /// Do this with the recording in the item that shows.
    Recording(Playing),
    /// Show or hide the details of the item that shows.
    ToggleDetails,
    /// Show this tab of them.
    ShowTab(Tab),
    /// This is how much room there is for them. The UI tells it when that changes.
    FitDetails(Fit),
    /// The person has gone into what is open beside the list, at this [step](crate::state::State::step). The UI tells it when the
    /// focus comes there by a click or by moving: Enter on the row says it by itself.
    SeeOpened(u64),
    /// Show this job of the signal flow from now on, in place of the latest.
    ShowJob(JobId),
    /// Shows the system prompt that the analysis was made with, or hides it.
    TogglePrompt,
    /// Write an item's content to this file.
    Save(Box<Item>, PathBuf),
    /// Stop that.
    StopSaving(ItemId),
    /// Open a copy of the content of the item that shows, in the program that the person's system has for it. What they
    /// change in it doesn't come back.
    OpenCopy(ItemId),
    /// Stop that, for as long as no program has it.
    StopOpening(ItemId),
    /// Change what the service holds.
    Change(Change),
    /// Take back the last change that can be.
    Undo,
}

impl Command {
    /// Whether it changes what the service holds, or is begun or written only to: what a client that only reads
    /// refuses, so that a person isn't let fill in what can't be sent. Every command answers, so a new one
    /// decides.
    pub fn writes(&self) -> bool {
        match self {
            Self::Change(_)
            | Self::Undo
            | Self::Say(..)
            | Self::SendAgain(_)
            | Self::EditUnsent(_)
            | Self::SendAnew(_)
            | Self::Stop(_)
            | Self::Choose(..)
            | Self::Decide(..)
            | Self::AddNote(_)
            | Self::Pick(Pick::Files(_))
            | Self::Upload(..)
            | Self::Take(_)
            | Self::GoOn(_)
            | Self::ChooseKind(_)
            | Self::ChooseParent(_)
            | Self::ChooseTarget(_)
            | Self::EditRule(_)
            | Self::GoToMissing
            | Self::Write(
                Field::Message | Field::Note(_) | Field::Name | Field::AnswerName(_),
                _,
            )
            | Self::Begin(
                Task::CreateContext
                | Task::RenameContext
                | Task::MoveContext
                | Task::DeleteContext
                | Task::DeleteItem
                | Task::RenameChat(..)
                | Task::DeleteChat(..)
                | Task::Answers,
            ) => true,
            Self::Open(_)
            | Self::OpenMatch(..)
            | Self::Look(_)
            | Self::GoInto(_)
            | Self::Back
            | Self::Forward
            | Self::Reload
            | Self::ToggleContexts
            | Self::ToggleNotices
            | Self::Dismiss(_)
            | Self::ShowHelp
            | Self::ShowSettings
            | Self::GoToSetting(_)
            | Self::Settings(_)
            | Self::SetWide(_)
            | Self::SetAreas(..)
            | Self::EditSearch
            | Self::LeaveSearch
            | Self::Expand(..)
            | Self::Collapse(..)
            | Self::ReadMore(..)
            | Self::GoToRow(..)
            | Self::ShowPage(_)
            | Self::ShowTypedPage
            | Self::ShowPageSize(_)
            | Self::Begin(
                Task::FilterSearch
                | Task::LookWithin
                | Task::EditRules
                | Task::Upload
                | Task::Citations
                | Task::Events,
            )
            | Self::Close
            | Self::HoldDraft
            | Self::Discard(_)
            | Self::PutBack(_)
            | Self::CopyUnsent(_)
            | Self::Leave(_)
            | Self::Write(Field::Search | Field::Chats | Field::Page | Field::Condition(_), _)
            | Self::EditFilter(_)
            | Self::ReadOlder
            | Self::ReadMoreConversations
            | Self::LookWithin(_)
            | Self::Pick(Pick::Place(_))
            | Self::LeaveOut(_)
            | Self::LeaveAllOut
            | Self::ClearRefused
            | Self::ShowMoreFiles
            | Self::ShowMoreUploads
            | Self::Pause(_)
            | Self::Cancel(_)
            | Self::Clear(_)
            | Self::Fetch
            | Self::StopFetching
            | Self::SeePages(..)
            | Self::TryPage(_)
            | Self::Recording(_)
            | Self::ToggleDetails
            | Self::ShowTab(_)
            | Self::FitDetails(_)
            | Self::SeeOpened(_)
            | Self::ShowJob(_)
            | Self::TogglePrompt
            | Self::Save(..)
            | Self::StopSaving(_)
            | Self::OpenCopy(_)
            | Self::StopOpening(_) => false,
        }
    }

    /// What a person means by the press that sends it, as a number, for a control that may come to send another command by
    /// itself: where that means something else, a press for the one before isn't for it. It is none where the press only
    /// says what is lacking, as a refusal does.
    ///
    /// Each kind of command means something of its own, and so does each thing that it is done to. Two that differ mean the
    /// same only where this says so, and why; every command answers, so a new one decides. One that tells apart too much loses
    /// a press at most, which a person sees and makes again; one that tells apart too little does what nobody meant.
    pub(crate) fn meaning(&self) -> Option<u64> {
        let kind = std::mem::discriminant(self);
        let meaning = match self {
            Self::GoToMissing => return None,
            // They are of what shows as a whole, or turn what is the person's own alone.
            Self::Back
            | Self::Forward
            | Self::Reload
            | Self::ToggleContexts
            | Self::ToggleDetails
            | Self::ToggleNotices
            | Self::ShowHelp
            | Self::ShowSettings
            | Self::EditSearch
            | Self::LeaveSearch
            | Self::ShowTypedPage
            | Self::Close
            | Self::ReadOlder
            | Self::ReadMoreConversations
            | Self::HoldDraft
            | Self::LeaveAllOut
            | Self::ClearRefused
            | Self::ShowMoreFiles
            | Self::ShowMoreUploads
            | Self::Fetch
            | Self::StopFetching
            | Self::TogglePrompt
            | Self::Undo => node_id(&kind),
            // What the person wrote or chose for it is theirs, and changes only by them: to send, to queue and to interrupt
            // are one thing too.
            Self::Say(address, _) => node_id(&(kind, address)),
            Self::Upload(context, _) => node_id(&(kind, context)),
            Self::Write(field, _) => node_id(&(kind, field)),
            Self::Take(_) => node_id(&kind),
            Self::Open(Location::Search { context, .. }) => node_id(&(kind, context)),
            // Whether it sends them all is by the others too, and is said where the control is, by `State::meaning`. The ask has a name of its own, by which the service knows it.
            Self::Choose(session, ask, Choice::Approve) | Self::Decide(session, ask, true, _) => {
                node_id(&("approves", session, &ask.id))
            }
            Self::Choose(session, ask, Choice::Deny) | Self::Decide(session, ask, false, _) => {
                node_id(&("denies", session, &ask.id))
            }
            Self::Choose(session, ask, always) => node_id(&(kind, session, &ask.id, always)),
            Self::AddNote(call) => node_id(&(kind, call)),
            // Where the system names no folder for it, a person is asked for one.
            Self::Save(item, _) | Self::Pick(Pick::Place(item)) => node_id(&("save", item.id)),
            Self::Pick(Pick::Files(context)) => node_id(&(kind, context)),
            Self::Change(change) => node_id(&(kind, change.meaning())),
            // To any other place, to the very thing, and to the very value.
            Self::Open(place) => node_id(&(kind, place.to_string())),
            Self::OpenMatch(text, item) => node_id(&(kind, text, item)),
            Self::Look(row) | Self::GoInto(row) => node_id(&(kind, row)),
            Self::Settings(settings::Command::Set(setting)) => node_id(&(kind, setting)),
            Self::Settings(told) => node_id(&(kind, std::mem::discriminant(told))),
            Self::Dismiss(notice) => node_id(&(kind, notice)),
            Self::GoToSetting(control) => node_id(&(kind, control)),
            // No press sends it: the window tells it.
            Self::SeePages(..) => node_id(&kind),
            // Another page may be the one that is read by then.
            Self::TryPage(page) => node_id(&(kind, page)),
            Self::Recording(playing) => node_id(&(kind, std::mem::discriminant(playing))),
            Self::SetWide(way) => node_id(&(kind, way)),
            Self::ShowTab(tab) => node_id(&(kind, tab)),
            Self::FitDetails(fit) => node_id(&(kind, fit)),
            Self::SeeOpened(step) => node_id(&(kind, step)),
            // The window tells it too, and what has the focus says nothing more of what it does.
            Self::SetAreas(areas, _) => node_id(&(kind, areas)),
            Self::Expand(tree, context)
            | Self::Collapse(tree, context)
            | Self::ReadMore(tree, context) => node_id(&(kind, tree, context)),
            Self::GoToRow(tree, row) => node_id(&(kind, tree, row)),
            Self::ShowPage(page) => node_id(&(kind, page)),
            Self::ShowPageSize(size) => node_id(&(kind, size)),
            Self::Begin(task) => node_id(&(kind, task)),
            Self::Leave(field) => node_id(&(kind, field)),
            Self::ChooseKind(chosen) => node_id(&(kind, chosen)),
            Self::ChooseParent(context) | Self::ChooseTarget(context) => node_id(&(kind, context)),
            Self::EditFilter(edit) => node_id(&(kind, edit)),
            Self::LookWithin(context) => node_id(&(kind, context)),
            Self::EditRule(edit) => node_id(&(kind, edit)),
            Self::SendAgain(id)
            | Self::EditUnsent(id)
            | Self::SendAnew(id)
            | Self::CopyUnsent(id)
            | Self::Discard(id)
            | Self::PutBack(id) => node_id(&(kind, id)),
            Self::Stop(session) => node_id(&(kind, session)),
            Self::LeaveOut(file) => node_id(&(kind, file)),
            Self::Pause(upload)
            | Self::GoOn(upload)
            | Self::Cancel(upload)
            | Self::Clear(upload) => node_id(&(kind, upload)),
            Self::ShowJob(job) => node_id(&(kind, job)),
            Self::StopSaving(item) | Self::OpenCopy(item) | Self::StopOpening(item) => {
                node_id(&(kind, item))
            }
        };
        Some(meaning.0)
    }

    /// Whether it stops something: what the same control started a moment ago, so that the second press of a double click leaves that
    /// going, or what may end by itself and leave the control for something else, which a press on its way isn't for either. Every
    /// command answers, so a new one decides.
    pub fn stops(&self) -> bool {
        match self {
            Self::Stop(_)
            | Self::Pause(_)
            | Self::StopFetching
            | Self::StopSaving(_)
            | Self::StopOpening(_)
            | Self::Cancel(_)
            | Self::Recording(Playing::Pause) => true,
            Self::OpenCopy(_)
            | Self::Change(_)
            | Self::Undo
            | Self::Say(..)
            | Self::SendAgain(_)
            | Self::EditUnsent(_)
            | Self::HoldDraft
            | Self::Discard(_)
            | Self::PutBack(_)
            | Self::SendAnew(_)
            | Self::CopyUnsent(_)
            | Self::Choose(..)
            | Self::Decide(..)
            | Self::AddNote(_)
            | Self::Pick(_)
            | Self::Upload(..)
            | Self::Take(_)
            | Self::LeaveOut(_)
            | Self::LeaveAllOut
            | Self::ClearRefused
            | Self::ShowMoreFiles
            | Self::ShowMoreUploads
            | Self::GoOn(_)
            | Self::ChooseKind(_)
            | Self::ChooseParent(_)
            | Self::ChooseTarget(_)
            | Self::EditRule(_)
            | Self::Write(..)
            | Self::Begin(_)
            | Self::Open(_)
            | Self::OpenMatch(..)
            | Self::Look(_)
            | Self::GoInto(_)
            | Self::Back
            | Self::Forward
            | Self::Reload
            | Self::ToggleContexts
            | Self::ToggleNotices
            | Self::Dismiss(_)
            | Self::ShowHelp
            | Self::ShowSettings
            | Self::GoToSetting(_)
            | Self::GoToMissing
            | Self::Settings(_)
            | Self::SetWide(_)
            | Self::SetAreas(..)
            | Self::EditSearch
            | Self::LeaveSearch
            | Self::Expand(..)
            | Self::Collapse(..)
            | Self::ReadMore(..)
            | Self::GoToRow(..)
            | Self::ShowPage(_)
            | Self::ShowTypedPage
            | Self::ShowPageSize(_)
            | Self::Close
            | Self::Leave(_)
            | Self::EditFilter(_)
            | Self::LookWithin(_)
            | Self::ReadOlder
            | Self::ReadMoreConversations
            | Self::Clear(_)
            | Self::Fetch
            | Self::SeePages(..)
            | Self::TryPage(_)
            | Self::ToggleDetails
            | Self::ShowTab(_)
            | Self::FitDetails(_)
            | Self::SeeOpened(_)
            | Self::ShowJob(_)
            | Self::TogglePrompt
            | Self::Save(..)
            | Self::Recording(_) => false,
        }
    }

    /// Whether it starts what goes on by itself: a read, a download, an answer, a change that is sent, a dialog of the system's.
    /// The second press of a double click would do it twice, or meet something else by then, and is for nothing. What a press does
    /// at once says no, since there each click counts: a choice, a check box, a page, a row, a setting. So
    /// [`ReadMore`](Self::ReadMore) says no, which is a row of a tree, and [`ReadOlder`](Self::ReadOlder) yes, whose button stands
    /// where it was once more sessions have come, and is "Try again" where they haven't. Every command answers, so a new one
    /// decides.
    pub fn starts(&self) -> bool {
        match self {
            Self::Reload
            | Self::ReadOlder
            | Self::ReadMoreConversations
            | Self::Say(..)
            | Self::SendAgain(_)
            | Self::SendAnew(_)
            | Self::Decide(..)
            | Self::Pick(_)
            | Self::Upload(..)
            | Self::GoOn(_)
            | Self::Fetch
            | Self::TryPage(_)
            | Self::Recording(Playing::Play)
            | Self::Save(..)
            | Self::OpenCopy(_)
            | Self::Change(_)
            | Self::Undo => true,
            Self::Stop(_)
            | Self::Pause(_)
            | Self::StopFetching
            | Self::StopSaving(_)
            | Self::StopOpening(_)
            | Self::Cancel(_)
            | Self::EditUnsent(_)
            | Self::HoldDraft
            | Self::Discard(_)
            | Self::PutBack(_)
            | Self::CopyUnsent(_)
            | Self::Choose(..)
            | Self::AddNote(_)
            | Self::Take(_)
            | Self::LeaveOut(_)
            | Self::LeaveAllOut
            | Self::ClearRefused
            | Self::ShowMoreFiles
            | Self::ShowMoreUploads
            | Self::ChooseKind(_)
            | Self::ChooseParent(_)
            | Self::ChooseTarget(_)
            | Self::EditRule(_)
            | Self::Write(..)
            | Self::Begin(_)
            | Self::Open(_)
            | Self::OpenMatch(..)
            | Self::Look(_)
            | Self::GoInto(_)
            | Self::Back
            | Self::Forward
            | Self::ToggleContexts
            | Self::ToggleNotices
            | Self::Dismiss(_)
            | Self::ShowHelp
            | Self::ShowSettings
            | Self::GoToSetting(_)
            | Self::GoToMissing
            | Self::Settings(_)
            | Self::SetWide(_)
            | Self::SetAreas(..)
            | Self::EditSearch
            | Self::LeaveSearch
            | Self::Expand(..)
            | Self::Collapse(..)
            | Self::ReadMore(..)
            | Self::GoToRow(..)
            | Self::ShowPage(_)
            | Self::ShowTypedPage
            | Self::ShowPageSize(_)
            | Self::Close
            | Self::Leave(_)
            | Self::EditFilter(_)
            | Self::LookWithin(_)
            | Self::Clear(_)
            | Self::SeePages(..)
            | Self::ToggleDetails
            | Self::ShowTab(_)
            | Self::FitDetails(_)
            | Self::SeeOpened(_)
            | Self::ShowJob(_)
            | Self::TogglePrompt
            | Self::Recording(_) => false,
        }
    }

    /// Whether it acts for the person where it can't be taken back: what they decide on a call that waits, an approval for
    /// always included, and what sends that. A press for it is for what they have [seen to stand
    /// there](native_interface::Control::is_final). Every command and every [change](Change) answers, so a new one decides. A
    /// setting can be set back, and what is picked is only named by it.
    pub fn is_final(&self) -> bool {
        match self {
            Self::Choose(..) | Self::Decide(..) => true,
            Self::Change(change) => change.is_final(),
            Self::Stop(_)
            | Self::Pause(_)
            | Self::StopFetching
            | Self::StopSaving(_)
            | Self::OpenCopy(_)
            | Self::StopOpening(_)
            | Self::Undo
            | Self::Say(..)
            | Self::SendAgain(_)
            | Self::EditUnsent(_)
            | Self::HoldDraft
            | Self::Discard(_)
            | Self::PutBack(_)
            | Self::SendAnew(_)
            | Self::CopyUnsent(_)
            | Self::AddNote(_)
            | Self::Pick(_)
            | Self::Upload(..)
            | Self::Take(_)
            | Self::LeaveOut(_)
            | Self::LeaveAllOut
            | Self::ClearRefused
            | Self::ShowMoreFiles
            | Self::ShowMoreUploads
            | Self::GoOn(_)
            | Self::ChooseKind(_)
            | Self::ChooseParent(_)
            | Self::ChooseTarget(_)
            | Self::EditRule(_)
            | Self::Write(..)
            | Self::Begin(_)
            | Self::Open(_)
            | Self::OpenMatch(..)
            | Self::Look(_)
            | Self::GoInto(_)
            | Self::Back
            | Self::Forward
            | Self::Reload
            | Self::ToggleContexts
            | Self::ToggleNotices
            | Self::Dismiss(_)
            | Self::ShowHelp
            | Self::ShowSettings
            | Self::GoToSetting(_)
            | Self::GoToMissing
            | Self::Settings(_)
            | Self::SetWide(_)
            | Self::SetAreas(..)
            | Self::EditSearch
            | Self::LeaveSearch
            | Self::Expand(..)
            | Self::Collapse(..)
            | Self::ReadMore(..)
            | Self::GoToRow(..)
            | Self::ShowPage(_)
            | Self::ShowTypedPage
            | Self::ShowPageSize(_)
            | Self::Close
            | Self::Leave(_)
            | Self::EditFilter(_)
            | Self::ReadOlder
            | Self::LookWithin(_)
            | Self::ReadMoreConversations
            | Self::Cancel(_)
            | Self::Clear(_)
            | Self::Fetch
            | Self::Recording(_)
            | Self::SeePages(..)
            | Self::TryPage(_)
            | Self::ToggleDetails
            | Self::ShowTab(_)
            | Self::FitDetails(_)
            | Self::SeeOpened(_)
            | Self::ShowJob(_)
            | Self::TogglePrompt
            | Self::Save(..) => false,
        }
    }
}

/// A row of a list, by what it leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListRow {
    /// An item, in the list of what a context covers.
    Item(ItemId),
    /// A match of a search, by its text and item.
    Match(Sha256, ItemId),
    /// A chat, in the list of its context's or of all.
    Chat(SessionId),
}

/// What a person does with a recording.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Playing {
    /// Fetch it where it isn't here yet, and play it: on from its place, or from the beginning after its end.
    Play,
    /// Stop at its place.
    Pause,
    /// Go to this place, playing or paused as it is.
    Seek(Duration),
    /// Make it this loud, from 0 to 1, and every recording after it. It ends a mute.
    Volume(f32),
    /// Silence it, and every recording after it, or give them back how loud they were.
    Mute(bool),
}

/// What the system's own dialog is to ask a person for.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// Files to [upload](Command::Upload) into a context. What is dropped on the client goes the same way.
    Files(ContextId),
    /// A place to [save](Command::Save) an item's content. What to suggest is the
    /// [safe form](native_http::file::safe_name) of its name, which anyone may have given it.
    Place(Box<Item>),
}

/// Who a message is for, apart from the sub-agent that the [message](NewMessage::agent) itself names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Address {
    /// A new session in a context, which is made for it.
    New(ContextId),
    /// A session of a context.
    Session(ContextId, SessionId),
}

impl Address {
    /// The context it is in.
    pub fn context(self) -> ContextId {
        match self {
            Self::New(context) | Self::Session(context, _) => context,
        }
    }
}

/// What a person chooses on a call, one part at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Choice {
    /// It may run.
    Approve,
    /// It may not. What it is told is a [`Field::Note`].
    Deny,
    /// Whether an approval is for always.
    Always(bool),
}

/// A change to the rule being written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RuleEdit {
    /// Set its tool, by name.
    Tool(String),
    /// Set what becomes of the calls.
    Effect(Effect),
    /// Set the context it is about, for a tool whose rules are about one.
    Target(ContextId),
}

/// Something a dialog asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Task {
    /// Making a context in the selected one.
    CreateContext,
    /// Renaming the selected context.
    RenameContext,
    /// Moving the selected context.
    MoveContext,
    /// Deleting the selected context.
    DeleteContext,
    /// Deleting the item that shows.
    DeleteItem,
    /// Giving a session of a context another name.
    RenameChat(ContextId, SessionId),
    /// Deleting a session of a context, wherever a person sees it.
    DeleteChat(ContextId, SessionId),
    /// Narrowing the search that shows.
    FilterSearch,
    /// Choosing the context whose chats, and those of all beneath it, the list of every context's is to be of.
    LookWithin,
    /// Seeing, adding, and removing the tool rules of the selected context.
    EditRules,
    /// Uploading files, and seeing how they stand.
    Upload,
    /// Seeing every place that the side of the session that shows cites.
    Citations,
    /// Saving the answers of the session that shows.
    Answers,
    /// Seeing every event that the signal-flow view read.
    Events,
}

/// A change to what the service holds. It says all there is to say, so it needs no dialog.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Change {
    /// Make a context.
    CreateContext(NewContext),
    /// Rename a context.
    RenameContext(ContextId, Name),
    /// Move a context.
    MoveContext(ContextId, Move),
    /// Delete a context and the contexts below it.
    DeleteContext {
        /// The context.
        context: ContextId,
        /// How many contexts below it the person agreed to lose. With another number there, nothing is
        /// deleted, and the person is asked.
        descendants: u64,
    },
    /// Delete an item, out of every context.
    DeleteItem(ItemId),
    /// Ingest an item's content again.
    RetryIngest(ItemId),
    /// Give a session of a context another name.
    RenameSession(ContextId, SessionId, SessionName),
    /// Delete a session of a context, with everything in it.
    DeleteSession(ContextId, SessionId),
    /// Save what the main agent said in one turn as an analysis.
    SaveAnswer {
        /// The session's context.
        context: ContextId,
        /// The session.
        session: SessionId,
        /// The turn.
        seq: u32,
        /// The analysis's name, or `None` for one the service gives.
        name: Option<String>,
    },
    /// Add a tool rule to a context.
    AddRule(ContextId, NewRule),
    /// Remove a tool rule from its context.
    RemoveRule(ContextId, RuleId),
}

impl Change {
    /// Whether a context is as this was to make it: a rename or a move of it.
    pub(crate) fn is_done(&self, now: &Context) -> bool {
        match self {
            Self::RenameContext(_, name) => now.name() == name,
            Self::MoveContext(_, to) => {
                let is_named = to.name.as_ref().is_none_or(|name| now.name() == name);
                now.parent() == Some(to.parent) && is_named
            }
            _ => false,
        }
    }

    /// Its part of [`Command::is_final`].
    fn is_final(&self) -> bool {
        match self {
            // It asks in a dialog of its own, which nothing else brings up, and which says what goes with it.
            Self::DeleteContext { .. } | Self::DeleteItem(_) | Self::DeleteSession(..) => false,
            // The person fills it in, in a dialog, or it can be made undone from there.
            Self::CreateContext(_)
            | Self::RenameContext(..)
            | Self::MoveContext(..)
            | Self::SaveAnswer { .. }
            | Self::AddRule(..)
            | Self::RenameSession(..)
            | Self::RemoveRule(..) => false,
            // It does the same again.
            Self::RetryIngest(_) => false,
        }
    }

    /// Its part of a command's [meaning](Command::meaning): what it is done to, and how, but for what the person wrote or chose
    /// in the dialog that it is sent from, which changes only by them.
    fn meaning(&self) -> u64 {
        let kind = std::mem::discriminant(self);
        let meaning = match self {
            Self::CreateContext(_) => node_id(&kind),
            Self::RenameContext(context, _)
            | Self::MoveContext(context, _)
            | Self::AddRule(context, _) => node_id(&(kind, context)),
            Self::RenameSession(context, session, _) => node_id(&(kind, context, session)),
            Self::SaveAnswer { session, seq, .. } => node_id(&(kind, session, seq)),
            // How many contexts go with it can change by another client.
            Self::DeleteContext { .. }
            | Self::DeleteItem(_)
            | Self::DeleteSession(..)
            | Self::RetryIngest(_)
            | Self::RemoveRule(..) => node_id(self),
        };
        meaning.0
    }
}

/// A field of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    /// What to search for.
    Search,
    /// What to find among the chats of every context.
    Chats,
    /// The name of the context being made or renamed.
    Name,
    /// The name to save the answer of a turn under. With none, the service gives it one.
    AnswerName(u32),
    /// The number of the page of items to show.
    Page,
    /// A condition's value.
    Condition(usize),
    /// The message being written, where the client is. Each session, each of its sub-agents, and each context's
    /// list of sessions keeps its own.
    Message,
    /// What an agent is told about a call that is denied.
    Note(CallNumber),
}

/// What decides which items a new context holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Items are placed in it.
    Explicit,
    /// A filter selects them.
    Query,
}

/// A change to the conditions being edited, each named by its place in the list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FilterEdit {
    /// Add a condition at the end.
    Add,
    /// Remove one.
    Remove(usize),
    /// Set the field one is on, by name.
    Field(usize, String),
    /// Set how one compares.
    Op(usize, Op),
    /// Set the one word it compares with, where the field takes only certain words.
    Word(usize, String),
    /// Add a word to its list, or take it out again.
    Toggle(usize, String),
}

/// What names a notice: what it is about. There is one notice about one thing, so what is said of it anew is said in its place,
/// by the same controls.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum NoticeKey {
    /// A change that failed with no dialog open to say so.
    Failed(Change),
    /// A session that waits for a person's decisions.
    Waits(SessionId),
    /// A session whose answer or decisions went wrong while something else showed.
    Broke(SessionId),
    /// The decisions sent to a session, of which nobody knows whether they arrived.
    Decided(SessionId),
    /// A message to an agent of a session that came back to its draft while something else showed.
    Unsent(SessionId, Option<SubagentId>),
    /// A message to a sub-agent of a session that the main agent took, since the sub-agent had ended.
    PassedOn(SessionId, SubagentId),
    /// An upload that failed, while it is the only one there is to say that of.
    Upload(UploadId),
    /// Several uploads that failed.
    Uploads,
    /// Files that were listed for upload as the dialog that listed them gave way to a place.
    Listed,
    /// An item whose content couldn't be saved to the disk.
    Save(ItemId),
    /// An analysis that an answer was saved as, while the dialog that says so wasn't open.
    SavedAnswer(ItemId),
    /// The sets the screen is drawn from: one chosen that is missing or damaged.
    Look,
    /// The machine's time zone, which couldn't be read.
    Zone,
}

/// Why a command can't be run now. It shows as a sentence a person can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// There is nothing behind, or ahead, to go to.
    NowhereToGo,
    /// A dialog or the drawer is open over what this acts on, and comes first.
    Covered,
    /// What the command acts on isn't there, or not any more.
    NotThere,
    /// The selected context hasn't been read yet.
    NotRead,
    /// The chat session hasn't been read yet.
    SessionNotRead,
    /// The chat session couldn't be read, so what is written may not fit what it holds.
    SessionUnread,
    /// A query context holds no other contexts.
    HoldsNone,
    /// The root can't be renamed, moved, or deleted. A view may hide the control.
    Root,
    /// Another change is still being sent.
    Busy,
    /// What is filled in isn't complete, and this is what is wrong with it.
    Unfinished(String),
    /// An ingest can't be retried from its state.
    NotRetryable,
    /// No change is left that can be taken back.
    NothingToUndo,
    /// Nothing that was said here cites a source.
    CitesNothing,
    /// Nothing was answered here yet that can be saved.
    NoAnswer,
    /// What a sub-agent answers isn't saved from its side.
    MainAnswers,
    /// The message before this one hasn't been answered yet, not even by the start of an answer.
    Sending,
    /// Decisions were sent here, and nobody knows yet whether the service took them.
    Undecided,
    /// The decisions aren't those that are chosen now, on the calls that wait now.
    ChoicesChanged,
    /// The decisions go once the calls have been read again.
    Checking,
    /// The calls that wait couldn't be read again, so what shows may not be what waits now.
    CallsOld,
    /// Another agent than the person was shown made one of the calls that wait, or nobody knows any more which did.
    OtherAgent,
    /// The calls weren't read again in time, and what is sent long after the press may surprise the person. The read goes on.
    SlowRead,
    /// That read came since.
    ReadSince,
    /// The message has only just come back, so whoever sends it again can't have seen that yet.
    CameBack,
    /// What stood where the person presses has just moved, or gone into the draft, so a second press isn't for what is there
    /// now.
    JustMoved,
    /// What a delete is of has only just shown or changed, so whoever goes ahead with it can't have seen that yet.
    JustChanged,
    /// The sub-agent has ended, and takes no more messages.
    Ended,
    /// The session has no such sub-agent.
    NoAgent,
    /// The signal flow has read no job yet.
    NoJob,
    /// The sub-agent can't be read, so nobody knows whether it takes messages.
    UnreadAgent,
    /// The context is gone, and with it whatever took messages there.
    CutOff,
    /// No file can be uploaded into a query context.
    HoldsNoFiles,
    /// No file can be uploaded into a context that couldn't be read.
    Unreadable,
    /// The item is on its way to the disk already.
    Saving,
    /// A copy of the item is on its way to the person's system already.
    Opening,
    /// It isn't of a kind of which a copy is opened.
    NotOpened,
    /// The answer was saved here already. The service would make another analysis of it.
    IsSaved,
    /// The rule isn't on the context any more, though its row still says what it was.
    RuleGone,
    /// The condition is the only one of a query context, which holds what its conditions select.
    OnlyCondition,
    /// The client may only read at this service: it isn't one it may change.
    ReadOnly,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NowhereToGo => "There is nowhere to go.",
            Self::Covered => "Close what is open on top first.",
            Self::NotThere => "That isn't there.",
            Self::NotRead => "The context is still being read.",
            Self::SessionNotRead => "The session is still being read.",
            Self::SessionUnread => "The session couldn't be read, so nothing is sent to it.",
            Self::HoldsNone => "A query context holds no other contexts.",
            Self::Root => "The root can't be renamed, moved, or deleted.",
            Self::Busy => "Another change is still being sent.",
            Self::Unfinished(detail) => detail,
            Self::NotRetryable => "Only an ingest that ended unfinished can be retried.",
            Self::NothingToUndo => "There is nothing to undo.",
            Self::CitesNothing => "Nothing here cites a source yet.",
            Self::NoAnswer => "There is no answer to save yet.",
            Self::MainAnswers => "Only the main agent's answers can be saved.",
            Self::Sending => "The message before is still being sent.",
            Self::Undecided => {
                "Whether your decisions arrived isn't known yet. The session is read again to tell."
            }
            Self::ChoicesChanged => {
                "What waits here, or what you chose, has just changed. Look at it again."
            }
            Self::Checking => {
                "The calls that wait are being read again. Your decisions go if none has changed."
            }
            Self::CallsOld => {
                "The calls that wait couldn't be read again, so they may have changed."
            }
            Self::OtherAgent => {
                "Another agent may have made one of the calls than the one that showed. Look at them again."
            }
            Self::SlowRead => {
                "Reading the calls again takes long, and goes on. You are told once they are read."
            }
            Self::ReadSince => "The calls are read now, so you can decide.",
            Self::CameBack => "The message has just come back. Why is told beside it.",
            Self::JustMoved => "What stands here has just changed.",
            Self::JustChanged => "What this deletes has only just shown. Read it first.",
            Self::HoldsNoFiles => {
                "A query context's items are what its filter selects, so no file is uploaded into it."
            }
            Self::Unreadable => "The context couldn't be read, so no file is uploaded into it.",
            Self::Saving => "It is being saved already.",
            Self::Opening => "A copy of it is being opened already.",
            Self::NotOpened => {
                "Mikoshi opens no files of this kind, since they may do more than show something. Download it to open it yourself."
            }
            Self::ReadOnly => "This client only reads at this service, and changes nothing there.",
            Self::OnlyCondition => {
                "A query context needs a condition, and this is the only one. Change it, or add another first."
            }
            Self::IsSaved => "This answer is saved already.",
            Self::RuleGone => "This rule is removed already.",
            Self::CutOff => "This context is gone, so nothing can be sent here.",
            Self::Ended => {
                "This sub-agent has ended, so it takes no more messages: switch to the main agent to send one."
            }
            Self::NoAgent => "This session has no such sub-agent. Choose the main agent to go on.",
            Self::NoJob => "There is no job to choose from yet.",
            Self::UnreadAgent => {
                "This sub-agent can't be read. Choose the main agent to go on."
            }
        })
    }
}

impl std::error::Error for Refusal {}
