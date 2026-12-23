//! The page the toolkit asks for before each frame and key: every control in order, by region, with what covers it.

use super::body::{BODY, LISTED, TEXT, VIEW};
use super::dialog::{KEYBOARD, THEME};
use super::names::{asked, field_of, is_below, name, offered, rows};
use super::picker::PARENT;
use super::search::MATCHES;
use super::{Command, Id, Region, Screen, TITLE};
use crate::Feed;
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::id::SessionId;
use mikoshi_domain::occurrence::Occurrence;
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Command as Asked, Field, Refusal, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{
    BINDINGS, Focus, InDialog, InFilter, InHeader, InNotices, InPane, InView, Offer,
};
use mikoshi_state::kit::list::Rest;
use mikoshi_state::request::Covered;
use mikoshi_state::view::{ContextView, View};
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{Key, Kind, Modifiers, Press, Shortcut};
use native_toolkit::{Control, Page, Stop};
use std::num::NonZeroU64;

/// What a banner says while the service can't be reached. It stays the same while that holds, so that it is told
/// once; why is its description.
const UNREACHABLE: &str =
    "Can't reach the service. The client tries again by itself; what shows may be out of date.";
/// What a banner says while the client only reads.
const READ_ONLY: &str = "Read only: this client looks at this service, and changes nothing there.";
/// What reads again what failed.
const TRY_AGAIN: &str = "Try again";
/// What a session says in which nothing was said, as the web client has it.
const EMPTY: &str = "No messages yet.";
/// What it says while it is read.
const READING: &str = "Reading the session\u{2026}";
/// What the list of sessions says in which there is none, as the web client has it, and what while it is read.
const NO_SESSIONS: &str = "No sessions yet: send a message to start one.";
const READING_SESSIONS: &str = "Reading the sessions\u{2026}";
/// What is said where nothing lives at the address, as the web client says it.
const NOWHERE: &str = "Nothing in the app lives at this address.";
/// What is said of a message that can't be sent any more, since its context is gone, after why.
const KEPT: &str = "What you wrote stays, to copy.";
/// What a tool is told the items are called, as the web client has it, and what is said while they are read, where there
/// are none, and where they can't be read.
const ITEMS: &str = "Documents";
const READING_ITEMS: &str = "Loading documents\u{2026}";
/// What a tool is told the part of an item's view is called that scrolls.
const ITEM: &str = "Details";
const NO_ITEMS: &str = "No documents.";
/// What is said of a page that has none, where it isn't known that there are none at all.
const NO_ITEMS_HERE: &str = "No documents on this page.";
pub(super) const UNREAD: &str = "Couldn't load the documents.";
/// What the heading over the sessions says.
const SESSIONS: &str = "Sessions";
/// What the part of a dialog that scrolls is called, where a person stops there to scroll it.
const CONTENT: &str = "Content";
/// What is said of something that the client will have, and this screen hasn't.
pub(super) const MISSING: &str = "This screen doesn't have that yet.";

/// Why none of what a control offers can be done. What Enter does in a field isn't why that can't be used:
/// [`State::check_typing`](mikoshi_state::state::State::check_typing) says it.
pub(super) fn refusal(kind: &Kind<Offer>) -> Option<&Refusal> {
    let offer = match kind {
        Kind::Inert | Kind::Field { .. } | Kind::Area { .. } => return None,
        Kind::Button(offer) | Kind::Link(offer) => offer,
        Kind::Check { toggle, .. } => toggle,
        Kind::Choice { options, .. } => options
            .iter()
            .map(|(_, offer)| offer)
            .find(|it| it.is_err())?,
        Kind::Row { activate, .. } => activate.as_ref()?,
    };
    offer.as_ref().err()
}

/// Whether a control opens something that isn't drawn here yet.
fn is_missing(at: &Focus) -> bool {
    matches!(
        at,
        Focus::Header(InHeader::Upload)
            | Focus::View(InView::Stages)
            | Focus::Pane(InPane::Begin(Task::EditRules))
    )
}

/// Whether a control stands in the list of the view: a context's items, its sessions, or a search's matches.
fn is_listed(id: &Id) -> bool {
    matches!(
        id,
        Id::View(
            InView::Reload
                | InView::Session(_)
                | InView::Older
                | InView::Item(_)
                | InView::Match(..)
        )
    )
}

/// Whether a control is one of the items, the sessions or the matches, or reads more of those.
pub(super) fn is_row(id: &Id) -> bool {
    matches!(
        id,
        Id::View(InView::Session(_) | InView::Older | InView::Item(_) | InView::Match(..))
    )
}

/// Whether a control is of an item itself, and scrolls beneath the tabs.
fn is_of_item(id: &Id) -> bool {
    matches!(id, Id::View(at) if !matches!(at, InView::Top | InView::Context | InView::Chat))
}

/// Where in an item an occurrence is, as the web client says it.
pub(super) fn place_of(at: &Occurrence) -> String {
    let (source, span) = (at.source.as_str(), at.span);
    format!("{source}, bytes {}\u{2013}{}", span.start, span.end)
}

/// What stands over the items: which of how many show, where the service says so, and that they are read, or that there
/// are none, at all or on this page.
fn counted(view: &ContextView) -> String {
    let covered = view.covered();
    let shown = covered.shown();
    let range = shown.and_then(Covered::range);
    let range = range.map(|(first, last, all)| format!("Showing {first}\u{2013}{last} of {all}"));
    let is_empty = shown.is_some_and(|shown| shown.page.items.is_empty());
    let is_none = shown.is_some_and(|shown| match shown.page.total {
        Some(total) => total == 0,
        None => shown.number() == NonZeroU64::MIN,
    });
    let standing = match covered {
        // The same page read again behind what shows is no news.
        _ if view.is_turning() => Some(READING_ITEMS.to_owned()),
        _ if is_empty && is_none => Some(NO_ITEMS.to_owned()),
        _ if is_empty => Some(NO_ITEMS_HERE.to_owned()),
        _ => None,
    };
    let said: Vec<String> = [range, standing].into_iter().flatten().collect();
    said.join(" \u{b7} ")
}

impl<F: Feed> Screen<F> {
    /// What going back or forward does: nothing where there is nowhere to go, as in a browser, and where something lies
    /// over the page it says why not.
    fn travel(&self, way: Asked) -> Option<Command> {
        let offer = match self.feed.state().check(&way) {
            Ok(()) => Ok(way),
            Err(Refusal::NowhereToGo) => return None,
            Err(refusal) => Err(refusal),
        };
        Some(Command::Mikoshi(Box::new(offer)))
    }

    /// Declares the page: what there is, in the order Tab goes, each in its region, and what covers it.
    pub(super) fn declare(&self) -> Page<'_, Id, Command> {
        let state = self.feed.state();
        let mut page = Page::default();
        let cover = |page: &mut Page<'_, Id, Command>, at: &Focus| {
            page.cover(state.covers(at).then(|| Refusal::Covered.to_string()));
        };
        let region = |id: &Id| match id {
            Id::Header(_) => Region::Header,
            Id::Notice(..) => Region::Notices,
            Id::Pane(_) => Region::Pane,
            Id::View(_) => Region::View,
            _ => Region::Dialog,
        };
        // What Escape does wherever a control doesn't say otherwise.
        let left = state.place(&Focus::Elsewhere).leave;
        let mut open = None;
        let mut has_talk = self.has_conversation();
        // Whether what stands above the list is still to be declared.
        let mut has_list = self.has_list();
        // Whether a context's items or a search's matches are still to be declared, all at once, as the rows of their list.
        let mut has_items = self.has_items() || self.has_search();
        // Whether what there is to say of the item, what there is of its content, and a text in it are still to be declared.
        let (mut has_facts, mut has_content) = (self.item().is_some(), self.item().is_some());
        let mut has_text = self.has_text();
        // Whether the rows themselves are being declared.
        let mut has_rows = false;
        // Whether the open dialog's body is being declared.
        let mut has_body = false;
        for at in state.order() {
            let Some(id) = name(state, &at) else {
                continue;
            };
            let around = region(&id);
            if open != Some(around) {
                if open == Some(Region::View) && std::mem::take(&mut has_talk) {
                    self.talk(&mut page);
                }
                if open == Some(Region::View) && std::mem::take(&mut has_list) {
                    self.sessions_head(&mut page);
                }
                if open == Some(Region::View) && std::mem::take(&mut has_items) {
                    self.declare_entries(&mut page);
                }
                if open == Some(Region::View) {
                    if std::mem::take(&mut has_facts) {
                        self.facts_said(&mut page);
                    }
                    if std::mem::take(&mut has_content) {
                        self.content_said(&mut page);
                    }
                    if std::mem::take(&mut has_text) {
                        self.text_said(&mut page);
                    }
                }
                if std::mem::take(&mut has_body) {
                    page.close();
                }
                if std::mem::take(&mut has_rows) {
                    page.close();
                }
                if open.is_some() {
                    page.close();
                }
                cover(&mut page, &at);
                if open == Some(Region::Header)
                    && state.shows_notices()
                    && state.notices().is_empty()
                {
                    page.add(Id::Region(Region::Notices), self.region(Region::Notices));
                }
                open = Some(around);
                page.open(Id::Region(around), self.region(around), Vec::new());
                if around == Region::View {
                    page.scrolls(VIEW);
                }
                if around == Region::View {
                    for (banner, holds) in [
                        (Region::Unreachable, state.unreachable().is_some()),
                        (Region::ReadOnly, state.is_read_only()),
                    ] {
                        if holds {
                            page.add(Id::Region(banner), self.region(banner));
                        }
                    }
                }
            }
            match &id {
                Id::Pane(InPane::Row(_)) => {
                    if let Some(rows) = rows(state) {
                        let tree = Id::Region(Region::Contexts);
                        self.tree.declare(&mut page, (tree, "Context tree"), rows);
                    }
                    continue;
                }
                Id::Dialog(InDialog::Row(_)) => {
                    self.declare_picker(&mut page);
                    continue;
                }
                id if is_below(id) && std::mem::take(&mut has_talk) => self.talk(&mut page),
                id if is_listed(id) && std::mem::take(&mut has_list) => {
                    self.sessions_head(&mut page);
                }
                _ => {}
            }
            // One that can't be read is no stop, so there may be none in the order.
            let is_entry = matches!(id, Id::View(InView::Item(_) | InView::Match(..)));
            if (is_entry || id == Id::View(InView::PageSize)) && std::mem::take(&mut has_items) {
                self.declare_entries(&mut page);
            }
            if is_entry {
                continue;
            }
            let scrolls = is_row(&id) || self.item().is_some() && is_of_item(&id);
            if !scrolls && std::mem::take(&mut has_rows) {
                // What follows them stays while they scroll.
                page.close();
            }
            if scrolls && !std::mem::replace(&mut has_rows, true) {
                let listed = Region::Listed;
                page.open(Id::Region(listed), self.region(listed), Vec::new());
                page.scrolls(if self.has_text() { TEXT } else { LISTED });
            }
            if scrolls && !matches!(id, Id::View(InView::Delete)) {
                if std::mem::take(&mut has_facts) {
                    self.facts_said(&mut page);
                }
                let is_after = match id {
                    Id::View(
                        InView::Reload
                        | InView::Fetch
                        | InView::FetchBelow
                        | InView::SaveBelow
                        | InView::Origin(_),
                    ) => true,
                    Id::View(InView::Save) => self.says_all(),
                    _ => false,
                };
                if is_after && std::mem::take(&mut has_content) {
                    self.content_said(&mut page);
                }
                // The button for the rest of a text stands over it.
                let is_over = matches!(id, Id::View(InView::Fetch));
                if is_after && !is_over && std::mem::take(&mut has_text) {
                    self.text_said(&mut page);
                }
            }
            if id == Id::Dialog(InDialog::Confirm) && std::mem::take(&mut has_body) {
                page.close();
                if self.chosen_parent().is_some() {
                    // It stands by the button, and is read before it.
                    page.add(Id::Region(Region::Chosen), self.region(Region::Chosen));
                }
            }
            if let Some(control) = self.control(&at) {
                let heading = match &id {
                    Id::Dialog(InDialog::Palette) => Some(Region::Theme),
                    Id::Dialog(InDialog::Shortcuts) => Some(Region::Keyboard),
                    _ => None,
                };
                if let Some(heading) = heading {
                    page.add(Id::Region(heading), self.region(heading));
                }
                let leave = state
                    .place(&at)
                    .leave
                    .filter(|leave| Some(leave) != left.as_ref());
                if let Some(leave) = leave {
                    // Escape leaves this control otherwise than the page, as the search field does.
                    page.open(id, control, vec![(Key::Escape.into(), offered(leave))]);
                    page.close();
                    continue;
                }
                let is_head = id == Id::Dialog(InDialog::Close);
                let is_top = id == Id::View(InView::Top);
                let is_first = id == Id::Pane(InPane::Begin(Task::CreateContext));
                if is_first && state.path_said().is_some() {
                    page.add(Id::Region(Region::Selected), self.region(Region::Selected));
                }
                page.add(id, control);
                if is_top && self.is_nowhere() {
                    page.add(Id::Region(Region::Empty), self.region(Region::Empty));
                }
                if is_top
                    && (self.has_conversation() || self.has_list() || self.item().is_some())
                    && state.path_said().is_some()
                {
                    page.add(Id::Region(Region::Path), self.region(Region::Path));
                }
                if is_head {
                    // What follows, up to the button that goes ahead, scrolls between them.
                    has_body = true;
                    page.open(
                        Id::Region(Region::Body),
                        self.region(Region::Body),
                        Vec::new(),
                    );
                    page.scrolls(BODY);
                    if state.dialog() == Some(&Dialog::Help) {
                        self.declare_help(&mut page);
                    }
                    for (said, there) in [
                        (Region::Subject, self.subject().is_some()),
                        (Region::Costs, self.costs().is_some()),
                        (Region::Trouble, state.trouble().is_some()),
                    ] {
                        if there {
                            page.add(Id::Region(said), self.region(said));
                        }
                    }
                }
            }
        }
        if open == Some(Region::View) && has_talk {
            self.talk(&mut page);
        }
        if open == Some(Region::View) && has_list {
            self.sessions_head(&mut page);
        }
        if open == Some(Region::View) && has_items {
            self.declare_entries(&mut page);
        }
        if open == Some(Region::View) && has_facts {
            self.facts_said(&mut page);
        }
        if open == Some(Region::View) && has_content {
            self.content_said(&mut page);
        }
        if open == Some(Region::View) && has_text {
            self.text_said(&mut page);
        }
        if has_body {
            page.close();
        }
        if has_rows {
            page.close();
        }
        page.close();
        let control = Modifiers {
            control: true,
            ..Modifiers::NONE
        };
        let quit = Press {
            modifiers: control,
            ..Key::Char('q').into()
        };
        page.cover(None);
        page.title = TITLE.to_owned();
        page.hear(quit, Command::Quit);
        page.back = self.travel(Asked::Back);
        page.forward = self.travel(Asked::Forward);
        page.write = Some(|id, text| Some(asked(Asked::Write(field_of(id)?, text))));
        if let Some((count, why)) = self.refusal.paged() {
            page.add(Id::Refused(count), Control::inert(why, Role::Alert));
        }
        if let Some((count, said)) = self.said.paged() {
            page.add(Id::Said(count), Control::inert(said, Role::Status));
        }
        let place = state.place(&Focus::Elsewhere);
        page.leave = place.leave.map(offered);
        self.declare_focus(&mut page);
        if place.hears_shortcuts {
            let shortcuts = state.shortcuts().into_iter();
            let shortcuts = shortcuts.map(|it| {
                let opens = matches!(it.command, Ok(Asked::Begin(Task::Upload)));
                Shortcut {
                    character: it.character,
                    command: if opens {
                        Command::Missing
                    } else {
                        offered(it.command)
                    },
                }
            });
            page.shortcuts = shortcuts.collect();
        }
        page
    }

    /// What a session's row says beside its link, drawn and told alike: when it was last used, and that it is saved.
    pub(super) fn said_beside(&self, id: SessionId) -> Option<(String, Option<String>)> {
        let (session, used) = self.feed.state().listed(id)?;
        let kept = session.is_saved.then(|| "Saved".to_owned());
        Some((format!("active {used}"), kept))
    }

    /// One of the state's controls as the toolkit has it.
    fn control(&self, at: &Focus) -> Option<Control<Command>> {
        let own = self.feed.state().control(at)?;
        let problem = match at {
            Focus::Dialog(InDialog::Filter(
                InFilter::Field(index)
                | InFilter::Op(index)
                | InFilter::Value(index)
                | InFilter::Word(index, _),
            )) => self.condition_problem(*index),
            Focus::Dialog(InDialog::Name) => self.feed.state().problem(Field::Name),
            _ => None,
        };
        let is_invalid = problem.is_some();
        // Each Dismiss says which notice it takes away.
        let about = match at {
            Focus::Notices(InNotices::Dismiss(key)) => self
                .feed
                .state()
                .notices()
                .get(key)
                .map(|it| it.text.clone()),
            // Its key isn't drawn beside it: the hint has it.
            Focus::Header(way @ (InHeader::Back | InHeader::Forward)) => {
                let binding = BINDINGS.iter().find(|it| it.control == *way);
                binding.map(|it| it.key())
            }
            Focus::View(InView::Filters) => match self.filters_applied() {
                0 => None,
                count => Some(format!("{count} applied")),
            },
            // The warnings are read as what the stop is about, and drawn as running text.
            Focus::Dialog(InDialog::Warnings) => Some(self.warned()?.to_owned()),
            Focus::Dialog(InDialog::Occurrence(cited)) => {
                Some(format!("{}, {}", cited.handle, place_of(&cited.at)))
            }
            Focus::View(InView::Session(id)) => {
                let (used, kept) = self.said_beside(*id)?;
                let said: Vec<_> = [Some(used), kept].into_iter().flatten().collect();
                Some(said.join(", "))
            }
            // The heading has the focus as a delete asks again, and what it asks is told with it.
            Focus::Dialog(InDialog::Top) => self.feed.state().removal().map(ToString::to_string),
            Focus::Dialog(InDialog::Filter(_) | InDialog::Name) => problem,
            _ => None,
        };
        // A button's label is one line: a reason given with Try again is said beside it, and is its description.
        let (label, about) = match own.label.split_once(": ") {
            Some((again, why)) if again == TRY_AGAIN => {
                (TRY_AGAIN.to_owned(), Some(why.to_owned()))
            }
            _ => (own.label, about),
        };
        let state = self.feed.state();
        let field = name(state, at).as_ref().and_then(field_of);
        let refused = if is_missing(at) {
            Some(MISSING.to_owned())
        } else if let Some(field) = field {
            state.check_typing(field).err().map(|it| it.to_string())
        } else {
            refusal(&own.kind).map(ToString::to_string)
        };
        // What is wrong with a field may be why it can't be sent as well, which is told once.
        let is_told = |it: &String| refused.as_ref().is_some_and(|why| why.ends_with(it));
        let about = about.filter(|it| !is_told(it));
        // How its value is typed is drawn over what is wrong with it, and told before that. What stands in an empty field is
        // told of it, as a placeholder is.
        let hint = match (at, field) {
            (Focus::Dialog(InDialog::Filter(InFilter::Value(index))), _) => {
                self.condition_hint(*index)
            }
            (_, Some(field)) => self.prompt(field),
            _ => None,
        };
        let said: Vec<String> = hint.into_iter().chain(about).collect();
        let about = (!said.is_empty()).then(|| said.join(" "));
        let is_stop = matches!(own.kind.click(), Some(Ok(command)) if command.stops());
        let is_heading = self.feed.state().is_heading(at);
        let stop = if is_heading { Stop::Program } else { Stop::Tab };
        Some(Control {
            refused,
            stop,
            role: is_heading.then_some(Role::Heading),
            about,
            is_invalid,
            is_current: name(self.feed.state(), at) == self.current_tab()
                && self.current_tab().is_some(),
            is_stop,
            ..Control::new(label, own.kind.map(offered))
        })
    }

    pub(super) fn region(&self, region: Region) -> Control<Command> {
        let (label, access) = match region {
            Region::Header => ("Header".to_owned(), Role::Banner),
            Region::Pane => {
                // As a drawer it covers the rest, as a dialog does.
                let access = if self.feed.state().has_drawer() {
                    Role::Dialog
                } else {
                    Role::Navigation
                };
                ("Contexts".to_owned(), access)
            }
            Region::Contexts => ("Context tree".to_owned(), Role::Tree),
            Region::View => (self.main_name().to_owned(), Role::Main),
            Region::Conversation => ("Conversation".to_owned(), Role::Log),
            Region::Selected => {
                let path = self.feed.state().path_said().unwrap_or_default();
                (format!("Selected: {path}"), Role::Text)
            }
            Region::Path => (
                self.feed.state().path_said().unwrap_or_default(),
                Role::Text,
            ),
            Region::Empty if self.is_nowhere() => (NOWHERE.to_owned(), Role::Text),
            Region::Empty => (EMPTY.to_owned(), Role::Text),
            Region::Sessions => (SESSIONS.to_owned(), Role::Heading),
            Region::Summary => (self.filters_said(), Role::Text),
            Region::Lexical => (self.lexical_only().unwrap_or_default(), Role::Status),
            Region::Listed => {
                let name = match self.feed.state().view() {
                    View::Context(_) => ITEMS,
                    View::Search(_) => MATCHES,
                    View::Item(_) => ITEM,
                    _ => SESSIONS,
                };
                (name.to_owned(), Role::Group)
            }
            Region::Sending => (Standing::Sending.to_string(), Role::Status),
            Region::Unlisted => (self.unlisted().unwrap_or_default(), Role::Alert),
            Region::Fact(at) => self.fact(at),
            // It is told as it ends, wherever the person is then, so this is no status.
            Region::Saved => {
                let saved = self.saving_said().map(|(said, _)| said);
                (saved.unwrap_or_default(), Role::Text)
            }
            Region::Picture => (self.item_name(), Role::Image),
            // It says what is told over the text already, so this is no status.
            Region::Below => (self.below_told().unwrap_or_default(), Role::Text),
            Region::Failure => (self.failure().unwrap_or_default(), Role::Alert),
            Region::Standing => {
                // It is told when it changes, as the web client's status line is.
                let said = self.standing();
                (self.found_told(said), Role::Status)
            }
            Region::Notices => {
                let name = if self.feed.state().notices().is_empty() {
                    "No notices"
                } else {
                    "Notices"
                };
                (name.to_owned(), Role::Region)
            }
            Region::Dialog => {
                let title = self
                    .feed
                    .state()
                    .dialog()
                    .map_or("", |dialog| dialog.title());
                (title.to_owned(), Role::Dialog)
            }
            Region::Body => (CONTENT.to_owned(), Role::Group),
            Region::Costs => (self.costs().unwrap_or_default(), Role::Text),
            Region::Targets => (PARENT.to_owned(), Role::Tree),
            Region::Chosen => {
                let chosen = self.chosen_parent().unwrap_or_default();
                (format!("{PARENT}: {chosen}"), Role::Text)
            }
            Region::Subject => (self.subject().unwrap_or_default(), Role::Text),
            Region::Trouble => {
                let state = self.feed.state();
                let kept = state.dialog_is_kept().then(|| KEPT.to_owned());
                let said: Vec<String> = state.trouble().into_iter().chain(kept).collect();
                (said.join(" "), Role::Alert)
            }
            Region::Unreachable => {
                let why = self.feed.state().unreachable().map(ToString::to_string);
                return Control {
                    about: why.map(|why| format!("Why: {why}")),
                    ..Control::inert(UNREACHABLE, Role::Alert)
                };
            }
            Region::ReadOnly => (READ_ONLY.to_owned(), Role::Status),
            Region::Theme => (THEME.to_owned(), Role::Heading),
            Region::Keyboard => (KEYBOARD.to_owned(), Role::Heading),
            // The help and the items declare their own, with what is in them.
            Region::Keys | Region::Note | Region::Damaged(_) => (String::new(), Role::Text),
        };
        Control::inert(label, access)
    }

    /// What is said where the conversation or the sessions would be, or beside them.
    fn standing(&self) -> String {
        match self.feed.state().view() {
            View::Session(view) => match self.feed.state().shown_chat().map(|chat| chat.thread()) {
                Some(thread) if thread.shown().is_some() => {
                    self.feed.state().standing(view.session).to_string()
                }
                // Why it can't be read is told as what failed.
                Some(thread) if thread.error().is_some() => String::new(),
                Some(_) | None => READING.to_owned(),
            },
            View::Sessions(view) => match view.sessions().rest() {
                // Why is told as what failed.
                Rest::Failed(..) => String::new(),
                Rest::Reading(_) => READING_SESSIONS.to_owned(),
                Rest::More(_) | Rest::End if view.sessions().entries().is_empty() => {
                    NO_SESSIONS.to_owned()
                }
                Rest::More(_) | Rest::End => String::new(),
            },
            View::Context(view) => counted(view),
            View::Search(view) => Self::found_said(view),
            View::Item(_) => self.content_told(false).unwrap_or_default(),
            // Each other view says what it is by what it shows.
            _ => String::new(),
        }
    }

    /// Why the items, or the sessions, or more of these, can't be read.
    fn unlisted(&self) -> Option<String> {
        match self.feed.state().view() {
            View::Context(view) => {
                let error = view.covered().error()?;
                Some(format!("{UNREAD} {error}"))
            }
            View::Search(view) => Self::unfound(view),
            View::Sessions(view) => match view.sessions().rest() {
                Rest::Failed(_, error) => Some(error.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    /// What the main region is called, by the view it shows.
    fn main_name(&self) -> &'static str {
        match self.feed.state().view() {
            View::Context(_) => "Context",
            View::Item(_) => "Item",
            View::Search(_) => "Search",
            View::Sessions(_) => "Sessions",
            View::Session(_) => "Session",
            View::Signals => "Signals",
            View::Unknown(_) => "Not found",
        }
    }

    /// The region that says how the session stands. While its message is on its way that is the one which says so of a first
    /// message, wherever that stood: the session it makes takes the list's place meanwhile, and a tool that has told it
    /// isn't told the same again by another.
    pub(super) fn standing_region(&self) -> Region {
        if self.standing() == Standing::Sending.to_string() {
            Region::Sending
        } else {
            Region::Standing
        }
    }

    /// Declares the conversation, and how it stands.
    fn talk<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        self.here.transcript.declare(page, Command::Conversation);
        let chat = self.feed.state().shown_chat();
        let is_read = chat.is_some_and(|chat| chat.thread().shown().is_some());
        let is_empty = is_read && self.here.transcript.conversation().messages().is_empty();
        for (said, there) in [
            (Region::Empty, is_empty),
            (self.standing_region(), !self.standing().is_empty()),
            (Region::Failure, self.failure().is_some()),
        ] {
            if there {
                page.add(Id::Region(said), self.region(said));
            }
        }
    }

    /// Declares the entries of the view, as the rows of their list.
    fn declare_entries<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        if self.has_search() {
            self.declare_matches(page);
        } else {
            self.declare_items(page);
        }
    }

    /// Declares what stands above the list: what there is to say of it, and over the sessions also why the last message
    /// wasn't sent, and their heading.
    fn sessions_head(&self, page: &mut Page<'_, Id, Command>) {
        let address = Address::New(self.feed.state().selected());
        if self.has_items() || self.has_search() {
            for (said, there) in [
                (Region::Summary, self.filters_applied() > 0),
                (Region::Lexical, self.lexical_only().is_some()),
                (Region::Standing, !self.standing().is_empty()),
                (Region::Unlisted, self.unlisted().is_some()),
            ] {
                if there {
                    page.add(Id::Region(said), self.region(said));
                }
            }
            return;
        }
        for (said, there) in [
            (
                Region::Sending,
                self.feed.state().sent_to(address).is_some(),
            ),
            (Region::Failure, self.failure().is_some()),
            (Region::Sessions, true),
            (Region::Standing, !self.standing().is_empty()),
            (Region::Unlisted, self.unlisted().is_some()),
        ] {
            if there {
                page.add(Id::Region(said), self.region(said));
            }
        }
    }

    /// Why the session can't be read, the last message wasn't sent, or the last answer ended before its time, in the
    /// service's words.
    fn failure(&self) -> Option<String> {
        if self.item().is_some() {
            return self.content_told(true);
        }
        if let Some(trouble) = self.feed.state().returned() {
            return Some(trouble.of_message().to_string());
        }
        if self.feed.state().is_cut_off() {
            let gone = Refusal::CutOff.to_string();
            let is_empty = self.feed.state().draft().is_empty();
            return Some(if is_empty {
                gone
            } else {
                format!("{gone} {KEPT}")
            });
        }
        let chat = self.feed.state().shown_chat()?;
        if let Some(trouble) = chat.trouble() {
            return Some(trouble.to_string());
        }
        let side = chat.side().and_then(|side| side.error());
        if let Some(error) = chat.thread().error().or(chat.stale()).or(side) {
            return Some(error.to_string());
        }
        match chat.ending()? {
            Ending::Failed { message, .. } => Some(message.clone()),
            Ending::Cut(Some(error)) => Some(error.to_string()),
            Ending::Cut(None) | Ending::Done | Ending::Asks(_) => None,
        }
    }

    /// Whether nothing lives at the address that shows.
    pub(super) fn is_nowhere(&self) -> bool {
        matches!(self.feed.state().view(), View::Unknown(_))
    }

    /// Whether the items of a context show.
    pub(super) fn has_items(&self) -> bool {
        matches!(self.feed.state().view(), View::Context(_))
    }

    /// Whether what shows is a list, under a head that stays: a context's items or sessions, or what a search found.
    pub(super) fn has_list(&self) -> bool {
        self.has_items() || self.has_sessions() || self.has_search()
    }

    /// Whether the sessions of a context show.
    pub(super) fn has_sessions(&self) -> bool {
        matches!(self.feed.state().view(), View::Sessions(_))
    }

    /// Whether a session shows, which has the same places while it is read, and where it can't be, as afterwards.
    pub(super) fn has_conversation(&self) -> bool {
        matches!(self.feed.state().view(), View::Session(_))
    }
}
