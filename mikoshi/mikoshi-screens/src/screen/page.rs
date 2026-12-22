//! The page the toolkit asks for before each frame and key: every control in order, by region, with what covers it.

use super::body::{BODY, VIEW};
use super::dialog::{KEYBOARD, THEME};
use super::names::{asked, field_of, is_below, name, offered, rows};
use super::{Command, Id, Region, Screen, TITLE};
use crate::Feed;
use mikoshi_state::command::{Command as Asked, Refusal, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InHeader, InNotices, InPane, Offer};
use mikoshi_state::view::View;
use native_markdown as markdown;
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{Key, Kind, Modifiers, Press, Shortcut};
use native_toolkit::{Control, Page, Stop};

/// What a banner says while the service can't be reached. It stays the same while that holds, so that it is told
/// once; why is its description.
const UNREACHABLE: &str =
    "Can't reach the service. The client tries again by itself; what shows may be out of date.";
/// What a banner says while the client only reads.
const READ_ONLY: &str = "Read only: this client looks at this service, and changes nothing there.";
/// What reads again what failed.
const TRY_AGAIN: &str = "Try again";
/// What the part of a dialog that scrolls is called, where a person stops there to scroll it.
const CONTENT: &str = "Content";
/// What is said of something that the client will have, and this screen hasn't.
const MISSING: &str = "This screen doesn't have that yet.";

/// Why none of what a control offers can be done.
fn refusal(kind: &Kind<Offer>) -> Option<&Refusal> {
    let offer = match kind {
        Kind::Inert => return None,
        Kind::Button(offer) | Kind::Link(offer) => offer,
        Kind::Check { toggle, .. } => toggle,
        Kind::Field { submit } | Kind::Area { submit, .. } => submit,
        Kind::Choice { options, .. } => options
            .iter()
            .map(|(_, offer)| offer)
            .find(|it| it.is_err())?,
        Kind::Row { activate, .. } => activate.as_ref()?,
    };
    offer.as_ref().err()
}

/// Whether a control opens something that has a tree of its own, which isn't drawn here.
fn is_missing(at: &Focus) -> bool {
    matches!(
        at,
        Focus::Header(InHeader::Upload)
            | Focus::Pane(InPane::Begin(Task::MoveContext | Task::EditRules))
    )
}

/// The keys of a region that scrolls, and what each does.
fn scroll_keys() -> Vec<(Press, Command)> {
    use markdown::Scroll;
    [
        (Key::Up, Scroll::Up),
        (Key::Down, Scroll::Down),
        (Key::PageUp, Scroll::PageUp),
        (Key::PageDown, Scroll::PageDown),
        (Key::Home, Scroll::Start),
        (Key::End, Scroll::End),
    ]
    .map(|(key, scroll)| (Press::from(key), Command::Scroll(scroll)))
    .to_vec()
}

impl<F: Feed> Screen<F> {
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
                if std::mem::take(&mut has_body) {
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
                if around == Region::View && !self.has_conversation() {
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
                if around == Region::View && !self.has_conversation() && !self.standing().is_empty()
                {
                    page.add(Id::Region(Region::Standing), self.region(Region::Standing));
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
                id if is_below(id) && std::mem::take(&mut has_talk) => self.talk(&mut page),
                _ => {}
            }
            if id == Id::Dialog(InDialog::Confirm) && std::mem::take(&mut has_body) {
                page.close();
            }
            if let Some(control) = self.control(&at) {
                if id == Id::Dialog(InDialog::Warnings) {
                    // A region that scrolls, as the idiom has it: a stop whose arrows, Page keys, Home and End move it.
                    page.open(id, control, scroll_keys());
                    page.close();
                    continue;
                }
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
                page.add(id, control);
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
        if has_body {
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
                let missing = Err(Refusal::Unfinished(MISSING.to_owned()));
                Shortcut {
                    character: it.character,
                    command: offered(if opens { missing } else { it.command }),
                }
            });
            page.shortcuts = shortcuts.collect();
        }
        page
    }

    /// One of the state's controls as the toolkit has it.
    fn control(&self, at: &Focus) -> Option<Control<Command>> {
        let own = self.feed.state().control(at)?;
        // Each Dismiss says which notice it takes away.
        let about = match at {
            Focus::Notices(InNotices::Dismiss(key)) => self
                .feed
                .state()
                .notices()
                .get(key)
                .map(|it| it.text.clone()),
            // The warnings are read as what the stop is about, and drawn as running text.
            Focus::Dialog(InDialog::Warnings) => Some(self.warned()?.to_owned()),
            _ => None,
        };
        // A button's label is one line: a reason given with Try again is said beside it, and is its description.
        let (label, about) = match own.label.split_once(": ") {
            Some((again, why)) if again == TRY_AGAIN => {
                (TRY_AGAIN.to_owned(), Some(why.to_owned()))
            }
            _ => (own.label, about),
        };
        let refused = if is_missing(at) {
            Some(MISSING.to_owned())
        } else {
            refusal(&own.kind).map(ToString::to_string)
        };
        let is_heading = self.feed.state().is_heading(at);
        let stop = if is_heading { Stop::Program } else { Stop::Tab };
        Some(Control {
            refused,
            stop,
            role: is_heading.then_some(Role::Heading),
            about,
            ..Control::new(label, own.kind.map(offered))
        })
    }

    fn region(&self, region: Region) -> Control<Command> {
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
            Region::Standing => (self.standing(), Role::Text),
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
            Region::Subject => (self.subject().unwrap_or_default(), Role::Text),
            Region::Trouble => (self.feed.state().trouble().unwrap_or_default(), Role::Alert),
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
            // The help declares its own, with what is in them.
            Region::Keys | Region::Note => (String::new(), Role::Text),
        };
        Control::inert(label, access)
    }

    /// What is said where the conversation would be, or below it.
    fn standing(&self) -> String {
        match self.feed.state().view() {
            View::Session(view) => match self.feed.state().shown_chat().map(|chat| chat.thread()) {
                Some(thread) if thread.shown().is_some() => {
                    self.feed.state().standing(view.session).to_string()
                }
                Some(thread) => match thread.error() {
                    Some(error) => error.to_string(),
                    None => "Loading".to_owned(),
                },
                None => "Loading".to_owned(),
            },
            // Each other view says what it is by what it shows.
            _ => String::new(),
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

    /// Declares the conversation, and how it stands.
    fn talk<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        self.transcript.declare(page, Command::Conversation);
        page.add(Id::Region(Region::Standing), self.region(Region::Standing));
    }

    fn subject(&self) -> Option<String> {
        match self.feed.state().dialog()? {
            Dialog::CreateContext { parent, .. } => Some(format!("Under {parent}")),
            _ => None,
        }
    }

    pub(super) fn has_conversation(&self) -> bool {
        let chat = self.feed.state().shown_chat();
        chat.is_some_and(|chat| chat.thread().shown().is_some())
    }
}
