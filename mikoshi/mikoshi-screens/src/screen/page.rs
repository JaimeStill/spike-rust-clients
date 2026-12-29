//! The page the toolkit asks for before each frame and key: each part of it a region, in the state's order, with what
//! covers it. What is in a part is declared by the module that draws it: `pane`, `view` and what that shows, `dialog`.

use super::answers::SAVED_AS;
use super::dialog::{KEYBOARD, THEME};
use super::events::NONE;
use super::names::{asked, field_of, name, offered};
use super::origin::ORIGIN;
use super::search::MATCHES;
use super::uploads::{DROP, take};
use super::{Command, Id, Leaf, Region, Screen, TITLE};
use crate::Feed;
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::id::SessionId;
use mikoshi_domain::occurrence::Occurrence;
use mikoshi_domain::time::Timestamp;
use mikoshi_state::always::Allows;
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Command as Asked, Field, Refusal};
use mikoshi_state::focus::{
    AGAIN, BEING_READ, Bound, DETAILS, Focus, InDetails, InDialog, InFilter, InHeader, InNotices,
    InView, Offer, Part, TRYING,
};
use mikoshi_state::kit::list::Rest;
use mikoshi_state::location::Location;
use mikoshi_state::request::Covered;
use mikoshi_state::state::State;
use mikoshi_state::view::{ContextView, View};
use native_interface::aria::Role;
use native_interface::{Control, Key, Kind, Modifiers, Press, Shortcut, Stop};
use native_view::Page;
use std::num::NonZeroU64;

/// What Escape does wherever the focus is. A control says it for itself only where it does something else.
pub(super) type Leave<'l> = Option<&'l Command>;

/// What a banner says while nothing tells of what others change, whether or not the service answers a read. It stays the same
/// while that holds, so that it is told once; why is its description.
/// What a tool is told of the button that says "See why", which names nothing.
const OF_READING: &str = "Why not all of this file was read";
const STOPPED: &str =
    "Live updates have stopped. The client tries again by itself; what shows may be out of date.";
/// The same in the header, and what pressing that does, as a tool is told it: the alert says the rest once.
pub(super) const NOT_UPDATING: &str = "Not updating";
const SHOW_WHY: &str = "Shows why.";
/// What a banner says while the client only reads.
const READ_ONLY: &str = "Read only: this client looks at this service, and changes nothing there.";
/// What reads again what failed.
/// What a session says in which nothing was said, as the web client has it.
const EMPTY: &str = "No messages yet.";
/// What it says while it is read.
const READING: &str = "Reading the session\u{2026}";
/// What it says while the calls that wait are read again. The button that sends says all of why nothing goes yet: this is
/// shorter than what [stood there](Standing::Waits), so that nothing moves under a person.
const READING_CALLS: &str = "Reading the calls again\u{2026}";
/// What a sub-agent's side says while it is read, and while an answer goes on that keeps it from being read.
const READING_SIDE: &str = "Reading the sub-agent\u{2026}";
const LATER: &str = "What this sub-agent did before is read once the answer has ended.";
/// What the list of sessions says in which there is none, as the web client has it, and what while it is read.
const NO_SESSIONS: &str = "No sessions yet: send a message to start one.";
const READING_SESSIONS: &str = "Reading the sessions\u{2026}";
/// What is said where nothing lives at the address, as the web client says it.
const NOWHERE: &str = "Nothing in the app lives at this address.";
/// What is said of a message that can't be sent any more, since its context is gone, after why.
const KEPT: &str = "What you wrote stays, to copy.";
/// What is said of a session that is gone, and of one that may not be read before why; and where to go from there.
const SESSION_GONE: &str = "This session is gone.";
const SESSION_REFUSED: &str = "This session can't be shown.";
const OTHER_SESSIONS: &str = "The others of this context are under Chat.";
const OTHER_CHATS: &str = "The other chats are under Chats.";
/// What there is to know before a copy of a file is opened.
const OPENS_COPY: &str = "It opens in another program. Changes there don't come back to Mikoshi.";
/// What a tool is told the calls that wait for a person are.
const DECISIONS: &str = "Decisions";
/// What a tool is told the items are called, as the web client has it, and what is said while they are read, where there
/// are none, and where they can't be read.
const ITEMS: &str = "Documents";
const READING_ITEMS: &str = "Loading documents\u{2026}";
/// What a tool is told the part of an item's view is called that scrolls.
const ITEM: &str = "All of the item";
/// What all of a session is called, where it scrolls as one.
const SESSION: &str = "All of the session";
const NO_ITEMS: &str = "No documents.";
/// What is said of a page that has none, where it isn't known that there are none at all.
const NO_ITEMS_HERE: &str = "No documents on this page.";
pub(super) const UNREAD: &str = "Couldn't load the documents.";
/// What the heading over the sessions says.
const SESSIONS: &str = "Sessions";
/// What the part of a dialog that scrolls is called, where a person stops there to scroll it.
const CONTENT: &str = "Content";

/// Why none of what a control offers can be done. What Enter does in a field isn't why that can't be used:
/// [`State::check_typing`](mikoshi_state::state::State::check_typing) says it.
pub(super) fn refusal(kind: &Kind<Offer>) -> Option<&Refusal> {
    let offer = match kind {
        // Where a slider goes is a number, and why it can't go anywhere is the control's to say.
        // Each action of a menu says so for itself.
        Kind::Menu { .. } => return None,
        Kind::Inert | Kind::Field { .. } | Kind::Area { .. } | Kind::Lines | Kind::Slider(_) => {
            return None;
        }
        Kind::Button(offer) | Kind::Link(offer) => offer,
        Kind::Check { toggle, .. } => toggle,
        Kind::Choice { options, .. } => options
            .iter()
            .map(|(_, offer)| offer)
            .find(|it| it.is_err())?,
        Kind::Select { options, .. } => {
            options.iter().map(|it| &it.sends).find(|it| it.is_err())?
        }
        Kind::Row { activate, .. } => activate.as_ref()?,
    };
    offer.as_ref().err()
}

/// Whether a control is one of the items, the sessions or the matches, or reads more of those.
pub(super) fn is_row(id: &Id) -> bool {
    matches!(
        id,
        Id::View(InView::Session(_) | InView::Older | InView::Item(_) | InView::Match(..))
    )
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
    if covered.error().is_some() {
        // Why they can't be read stands here.
        return String::new();
    }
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

/// The system's own key for what a key of the page does.
fn own_key(does: Bound) -> Option<Press> {
    does.binding()?.own
}

/// When a chat was last used, as its row in every list says it.
pub(super) fn last_used(state: &State, at: Timestamp, now: Timestamp) -> String {
    let local = |time: Timestamp| time.local(state.zone());
    format!("active {}", local(at).shortly_in_words(local(now)))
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

    /// The keys that do this now, as a hint has them.
    fn keys_of(&self, does: Bound) -> Option<String> {
        let has_shortcuts = self.feed.state().settings().has_shortcuts;
        does.binding()?.working(has_shortcuts)
    }

    /// Declares the page: each part of it in the state's order, and what is heard and told wherever the focus is.
    pub(super) fn declare(&self) -> Page<'_, Id, Command> {
        let state = self.feed.state();
        let place = state.place(&Focus::Elsewhere);
        let mut page = Page::default();
        let leave = self.leaves(place.leave);
        for part in Part::ALL {
            self.declare_part(&mut page, part, leave.as_ref());
        }
        let quit = Press {
            modifiers: Modifiers {
                control: true,
                ..Modifiers::NONE
            },
            ..Key::Char('q').into()
        };
        page.leave = leave;
        page.cover(None);
        page.title = TITLE.to_owned();
        page.hear(quit, Command::Quit);
        page.steers = state.settings().has_shortcuts;
        // Only while there is its line, which says what it takes back. Where that is scrolled out of view the key leads to it, and
        // does no more: nobody takes back what they weren't told.
        if let Some(edition) = state.altered_edition() {
            let takes = match state.check(&Asked::Undo) {
                Ok(()) if self.altered_seen.get() != Some(edition) => Command::ShowAltered,
                checked => offered(checked.map(|()| Asked::Undo)),
            };
            if let Some(undo) = own_key(Bound::Undo) {
                page.hear(undo, takes);
            }
        }
        if let Some(home) = own_key(Bound::Header(InHeader::Home)) {
            let to = Asked::Open(Location::HOME);
            page.hear(home, offered(state.check(&to).map(|()| to)));
        }
        page.back = self.travel(Asked::Back);
        page.forward = self.travel(Asked::Forward);
        page.files = Some(take);
        page.write = Some(|id, text| match id {
            Id::PageNumber => Some(Command::Pages(Leaf::Write(text))),
            _ => Some(asked(Asked::Write(field_of(id)?, text))),
        });
        page.slide = Some(super::recording::slid);
        if let Some((count, why)) = self.refusal.paged() {
            page.add(Id::Refused(count), Control::inert(why, Role::Alert));
        }
        if let Some((count, said)) = self.said.paged() {
            let said = Control {
                is_only_told: true,
                ..Control::inert(said, Role::Status)
            };
            page.add(Id::Said(count), said);
        }
        self.declare_said(&mut page, [(Region::Over, self.is_over)]);
        self.declare_focus(&mut page);
        if place.hears_shortcuts {
            // A key that has nowhere to go says nothing, as in a browser.
            let shortcuts = state.shortcuts().into_iter();
            let shortcuts = shortcuts.filter(|it| it.command != Err(Refusal::NowhereToGo));
            let shortcuts = shortcuts.map(|it| Shortcut {
                character: it.character,
                command: offered(it.command),
            });
            page.shortcuts = shortcuts.collect();
        }
        page
    }

    /// Declares one part of the page as a region, with what covers it, where the part has a control now. What is in it,
    /// and in which order, the part says itself.
    fn declare_part<'a>(&'a self, page: &mut Page<'a, Id, Command>, part: Part, leave: Leave<'_>) {
        let state = self.feed.state();
        let controls = state.order_in(part);
        let is_covered = controls.first().is_some_and(|at| state.covers(at));
        page.cover(is_covered.then(|| Refusal::Covered.to_string()));
        if controls.is_empty() {
            if part == Part::Notices && state.shows_notices() {
                // It is open, and says that there are none.
                page.add(Id::Region(Region::Notices), self.region(Region::Notices));
            }
            return;
        }
        let region = match part {
            Part::Header => Region::Header,
            Part::Notices => Region::Notices,
            Part::Areas => Region::Areas,
            Part::Pane => Region::Pane,
            Part::View => Region::View,
            Part::Details => Region::Details,
            // No layout says yet that it shows both areas.
            Part::Chat => return,
            Part::Dialog => Region::Dialog,
        };
        page.open(Id::Region(region), self.region(region), Vec::new());
        match part {
            Part::Header => self.declare_header(page, &controls, leave),
            Part::Areas | Part::Notices => self.declare_controls(page, &controls, leave),
            Part::Pane => self.declare_pane(page, &controls, leave),
            Part::View => self.declare_view(page, &controls, leave),
            Part::Details => self.declare_details(page, &controls, leave),
            Part::Chat => {}
            Part::Dialog => self.declare_dialog(page, &controls, leave),
        }
        page.close();
        if part == Part::Details {
            self.declare_ground(page);
        }
    }

    /// Declares these controls of the state's, in the order they are given.
    pub(super) fn declare_controls(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        for at in controls {
            self.declare_control(page, at, leave);
        }
    }

    /// Declares one control of the state's.
    pub(super) fn declare_control(
        &self,
        page: &mut Page<'_, Id, Command>,
        at: &Focus,
        leave: Leave<'_>,
    ) {
        let state = self.feed.state();
        let Some((id, control)) = name(at).zip(self.control(at)) else {
            return;
        };
        let own = self.leaves(state.left_by(at));
        match own.filter(|own| Some(own) != leave) {
            Some(own) => {
                // Escape leaves this control otherwise than the page, as the search field does.
                page.open(id, control, vec![(Key::Escape.into(), own)]);
                page.close();
            }
            None => page.add(id, control),
        }
    }

    /// Declares of what may be said each that holds now, in this order.
    pub(super) fn declare_said(
        &self,
        page: &mut Page<'_, Id, Command>,
        said: impl IntoIterator<Item = (Region, bool)>,
    ) {
        for (region, holds) in said {
            if holds {
                page.add(Id::Region(region), self.region(region));
            }
        }
    }

    /// These controls in two: those before the first that `is_it`, and that one with all after it.
    pub(super) fn before<'c>(
        &self,
        controls: &'c [Focus],
        is_it: impl Fn(&Id) -> bool,
    ) -> (&'c [Focus], &'c [Focus]) {
        let first = controls
            .iter()
            .position(|at| name(at).is_some_and(|id| is_it(&id)));
        controls.split_at(first.unwrap_or(controls.len()))
    }

    /// What a session's row says beside its link, drawn and told alike: when it was last used, in as few words
    /// as say it today. Nothing else says that of a session.
    pub(super) fn said_beside(&self, id: SessionId) -> Option<String> {
        let state = self.feed.state();
        Some(last_used(state, state.listed(id)?.active, self.now))
    }

    /// One of the state's controls as the toolkit has it.
    pub(super) fn control(&self, at: &Focus) -> Option<Control<Command>> {
        let mut own = self.feed.state().control(at)?;
        // It can be pressed all the same, and says why it doesn't go ahead yet.
        let goes = self.goes_to_missing(at);
        let lacks = refusal(&own.kind).filter(|_| goes).map(ToString::to_string);
        if goes {
            own.kind = Kind::Button(Ok(Asked::GoToMissing));
        }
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
            // Whoever comes to the buttons by the keyboard has passed what the card says over them.
            Focus::View(InView::Approve(call) | InView::Deny(call)) => {
                let line = self.line_of(*call).map(str::to_owned);
                let said: Vec<_> = self.target_of(*call).into_iter().chain(line).collect();
                (!said.is_empty()).then(|| said.join(" "))
            }
            // What is refused says why itself.
            Focus::View(InView::Always(id)) => match self.feed.state().allows(*id)? {
                adds @ Allows::Rule { .. } => Some(adds.to_string()),
                _ => None,
            },
            // Each says which message it is about.
            Focus::View(InView::Unsent(id, _)) => Some(self.unsent_text(*id)?),
            // Where its keys aren't drawn beside it, the hint has them.
            Focus::Header(own) if !self.has_key_beside(*own) => self.keys_of(Bound::Header(*own)),
            // The line says what it takes back, which whoever comes to the button alone has not heard.
            Focus::View(InView::Undo) => {
                let key = self.keys_of(Bound::Undo);
                let said = self.feed.state().altered().map(str::to_owned);
                Some(
                    [said, key]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" "),
                )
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
            Focus::View(InView::Session(id)) => Some(self.said_beside(*id)?),
            Focus::View(InView::OpenCopy) => Some(OPENS_COPY.to_owned()),
            // The heading has the focus as a delete asks again, and what it asks is told with it.
            Focus::Dialog(InDialog::Top) => self.feed.state().removal().map(ToString::to_string),
            Focus::Dialog(InDialog::Filter(_) | InDialog::Name) => problem,
            Focus::Dialog(InDialog::Tool) => self.tool_default(),
            Focus::Dialog(InDialog::Confirm) => lacks,
            _ => None,
        };
        let click = own.kind.click();
        let meaning = click.and_then(|it| self.feed.state().meaning(at, it.as_ref().ok()?));
        let starts = matches!(click, Some(Ok(command)) if command.starts());
        let is_stop = matches!(click, Some(Ok(command)) if command.stops());
        // Of a choice the first option says it for them all.
        let first = click.or_else(|| own.kind.pick(0));
        let is_final = first.is_some_and(|it| it.as_ref().is_ok_and(Asked::is_final));
        // A button's label is one line: a reason given with Try again is said beside it, and is its description.
        let (label, about) = match own.label.split_once(". ") {
            Some((again, why)) if again == AGAIN || again == TRYING => {
                (again.to_owned(), Some(why.to_owned()))
            }
            _ => (own.label, about),
        };
        let state = self.feed.state();
        let field = name(at).as_ref().and_then(field_of);
        let refused = if let Some(field) = field {
            state.check_typing(field).err().map(|it| it.to_string())
        } else {
            refusal(&own.kind).map(ToString::to_string)
        };
        // What is wrong with a field may be why it can't be sent as well, which is told once.
        let is_told = |it: &String| refused.as_ref().is_some_and(|why| why.ends_with(it));
        let about = about.filter(|it| !is_told(it));
        // How its value is typed is drawn over what is wrong with it, and told before that. What stands in an empty field is
        // told of it, as a placeholder is.
        let tries = label == TRYING;
        let hint = match (at, field) {
            _ if tries => Some(BEING_READ.to_owned()),
            (Focus::View(InView::Why), _) => Some(OF_READING.to_owned()),
            (Focus::Dialog(InDialog::Filter(InFilter::Value(index))), _) => {
                self.condition_hint(*index)
            }
            (_, Some(field)) => self.prompt(field),
            _ => None,
        };
        let said: Vec<String> = hint.into_iter().chain(about).collect();
        let about = (!said.is_empty()).then(|| said.join(" "));
        let is_heading = self.feed.state().is_heading(at);
        let stop = if is_heading { Stop::Program } else { Stop::Tab };
        let role = match at {
            Focus::Details(InDetails::Tabs) => Some(Role::TabList),
            _ => is_heading.then_some(Role::Heading),
        };
        Some(Control {
            refused,
            stop,
            role,
            about,
            is_invalid,
            is_current: self.is_current(at),
            starts,
            is_stop,
            is_final,
            is_pressed: self.is_pressed(at),
            meaning,
            ..Control::new(label, own.kind.map(offered))
        })
    }

    /// Whether it stays pressed, of a button that does so.
    fn is_pressed(&self, at: &Focus) -> Option<bool> {
        match at {
            Focus::View(InView::Details) => Some(self.feed.state().shows_details()),
            _ => self.is_chosen(at),
        }
    }

    /// Whether it leads to what shows.
    fn is_current(&self, at: &Focus) -> bool {
        match at {
            Focus::Area(area) => self.feed.state().area() == Some(*area),
            _ => self.current_tab().is_some_and(|tab| name(at) == Some(tab)),
        }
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
                let has_chats = self.feed.state().pane_has_chats();
                let name = if has_chats { "Chats" } else { "Contexts" };
                (name.to_owned(), access)
            }
            Region::Areas => ("Files and chats".to_owned(), Role::Navigation),
            Region::Chats => ("Chats".to_owned(), Role::Group),
            Region::NoChats => {
                // What was found is told by itself, and this would say it again.
                let is_told = self.feed.state().finds_no_chat();
                let role = if is_told { Role::Text } else { Role::Status };
                (self.chats_said().into_owned(), role)
            }
            Region::Unsought => {
                let why = self.feed.state().chats_trouble();
                (why.unwrap_or_default(), Role::Text)
            }
            Region::ChooseChat => (self.chats_ask().to_owned(), Role::Text),
            Region::Contexts => ("Context tree".to_owned(), Role::Tree),
            Region::Details => {
                let access = if self.feed.state().has_details_over() {
                    Role::Dialog
                } else {
                    Role::Region
                };
                (DETAILS.to_owned(), access)
            }
            Region::DetailsOf => (self.item_name(), Role::Text),
            Region::Panel => {
                let tab = self.feed.state().details_tab();
                (tab.name().to_owned(), Role::TabPanel)
            }
            Region::Took => (self.took().unwrap_or_default(), Role::Text),
            Region::View => (self.main_name().to_owned(), Role::Main),
            Region::Conversation => ("Conversation".to_owned(), Role::Log),
            Region::Path => (
                self.feed.state().path_said().unwrap_or_default(),
                Role::Text,
            ),
            Region::Empty if self.is_nowhere() => (NOWHERE.to_owned(), Role::Text),
            Region::Empty => {
                let none = self.feed.state().takes_none();
                let none = none.filter(|it| !matches!(it, Refusal::Ended));
                let said = none.map_or(EMPTY.to_owned(), |it| it.to_string());
                (said, Role::Text)
            }
            Region::Sessions => (SESSIONS.to_owned(), Role::Heading),
            Region::Summary => (self.filters_said(), Role::Text),
            Region::Lexical => (self.lexical_only().unwrap_or_default(), Role::Status),
            Region::Listed => {
                let name = match self.feed.state().view() {
                    View::Context(_) => ITEMS,
                    View::Search(_) => MATCHES,
                    View::Item(_) => ITEM,
                    View::Session(_) => SESSION,
                    _ => SESSIONS,
                };
                (name.to_owned(), Role::Group)
            }
            Region::Sending => (Standing::Sending.to_string(), Role::Status),
            Region::Unlisted => (self.unlisted().unwrap_or_default(), Role::Alert),
            Region::Fact(at) => (self.fact(at), Role::Text),
            Region::Reading | Region::Counted | Region::File | Region::Queue | Region::Retries => {
                self.signals_said(region)
            }
            Region::NoEvents => (NONE.to_owned(), Role::Text),
            Region::EventsRead => (self.events_read().unwrap_or_default(), Role::Text),
            Region::Unheard => (self.stages_said().unwrap_or_default(), Role::Text),
            Region::Origin => (ORIGIN.to_owned(), Role::Heading),
            Region::OriginRow(row, at) => (self.origin_told(row, at), Role::Text),
            Region::Answer(seq) => (self.answer_told(seq), Role::Text),
            Region::SavedAs(_) => (SAVED_AS.to_owned(), Role::Text),
            // It is told as it ends, wherever the person is then, so this is no status.
            Region::Saved => {
                let saved = self.saving_said().map(|(said, _)| said);
                (saved.unwrap_or_default(), Role::Text)
            }
            Region::Copied => {
                let said = self.copying_said(super::item::Far::Quarters);
                (said.map(|it| it.0).unwrap_or_default(), Role::Text)
            }
            Region::Pages => {
                let (said, about) = self.pages_told();
                return Control {
                    about: Some(about.to_owned()),
                    ..Control::inert(said, Role::Region)
                };
            }
            Region::PageRead => (self.page_told(), Role::Status),
            Region::NoPage => (self.no_page().unwrap_or_default(), Role::Alert),
            Region::Damage => (super::pdf::DAMAGED.to_owned(), Role::Status),
            Region::PageNote => {
                let said = self.page_note().map(|it| it.0);
                (said.unwrap_or_default(), Role::Status)
            }
            Region::Card => (self.file_said(&region).unwrap_or_default(), Role::Group),
            Region::CardHead | Region::FoundBy => {
                (self.file_said(&region).unwrap_or_default(), Role::Heading)
            }
            Region::Passage => (
                self.file_said(&region).unwrap_or_default(),
                Role::Blockquote,
            ),
            Region::CardMore => (
                self.file_said(&region).unwrap_or_default(),
                self.recording_role(),
            ),
            Region::CardNote => (self.file_said(&region).unwrap_or_default(), Role::Status),
            Region::AsRead => (self.file_said(&region).unwrap_or_default(), Role::Text),
            Region::Unwhole => {
                let is_drawn = self.unwhole().is_some();
                return Control {
                    // The focus goes there from Retry.
                    stop: if is_drawn { Stop::Program } else { Stop::Never },
                    is_only_told: !is_drawn,
                    ..Control::inert(self.unwhole_told().unwrap_or_default(), Role::Status)
                };
            }
            Region::Picture => (self.item_name(), Role::Image),
            // It says what is told over the text already, so this is no status.
            Region::Below => (self.below_told().unwrap_or_default(), Role::Text),
            Region::Beside => (self.beside_name().to_owned(), Role::Group),
            Region::Queued(_) | Region::UnreadQueued(_) | Region::Queueing => {
                (self.queued_said(region), Role::Text)
            }
            Region::Decisions => (DECISIONS.to_owned(), Role::Group),
            Region::Count => (self.count_said().unwrap_or_default().to_owned(), Role::Text),
            // What takes the focus has a name, which a plain text has not.
            Region::Unsent(id) => (self.unsent_said(id), Role::Group),
            Region::Failure => (self.failure().unwrap_or_default(), Role::Alert),
            Region::Standing => {
                // It is told when it changes, as the web client's status line is.
                let said = self.standing();
                (self.found_told(said), Role::Status)
            }
            Region::ReadingSide => (self.reading_side().to_owned(), Role::Status),
            Region::EndedSide => (self.ended_side(), Role::Status),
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
            Region::Targets => (self.tree_said().0.to_owned(), Role::Tree),
            Region::Chosen if self.has_rules() => {
                (self.foot_of_rules().adds().unwrap_or_default(), Role::Text)
            }
            Region::Chosen => {
                let chosen = self.chosen_in_tree().unwrap_or_default();
                let left = self
                    .names_left()
                    .map_or(String::new(), |it| format!(". {it}."));
                (format!("{}{chosen}{left}", self.tree_said().1), Role::Text)
            }
            Region::Drop => (DROP.to_owned(), Role::Text),
            Region::NoFiles => (self.no_files().unwrap_or_default().to_owned(), Role::Alert),
            Region::Listing => {
                let said = self.feed.state().listing_said();
                (said.unwrap_or_default(), Role::Status)
            }
            Region::NotTaken => (self.not_taken().unwrap_or_default(), Role::Text),
            Region::Waiting(id) => (self.waiting_said(id), Role::Text),
            Region::Over => (self.said_of_over().unwrap_or_default(), Role::Status),
            Region::Tally => (self.tally().unwrap_or_default(), Role::Text),
            Region::Upload(id) => (self.upload_said(id), Role::Text),
            Region::Subject => (self.subject().unwrap_or_default(), Role::Text),
            Region::Trouble => {
                let state = self.feed.state();
                let kept = state.dialog_is_kept().then(|| KEPT.to_owned());
                let said: Vec<String> = state.trouble().into_iter().chain(kept).collect();
                (said.join(" "), Role::Alert)
            }
            Region::OwnRules
            | Region::NoOwnRules
            | Region::InheritedRules
            | Region::NoInheritedRules
            | Region::RulesFrom(_)
            | Region::Rule(_)
            | Region::UnreadRule(_)
            | Region::Decides
            | Region::LastRule
            | Region::NewRule
            | Region::ReadingRules
            | Region::Unruled => return self.region_of_rules(region),
            Region::Unreachable => {
                // The one place that shows what the library said of it, after what that means. A tool finds it here, and isn't
                // told it by itself.
                let why = self.feed.state().unreachable();
                // Nothing that this client tries by itself helps with a certificate, so what does is said instead, and once.
                let said = why.filter(|it| it.is_untrusted()).map(ToString::to_string);
                let is_said = said.is_some();
                return Control {
                    // The header's sign of it leads here.
                    stop: Stop::Program,
                    about: why.map(|error| match error.technical() {
                        Some(detail) if is_said => super::pdf::why(&detail),
                        Some(detail) => super::pdf::why(&format!("{error} {detail}")),
                        None => super::pdf::why(&error.to_string()),
                    }),
                    ..Control::inert(said.unwrap_or_else(|| STOPPED.to_owned()), Role::Alert)
                };
            }
            Region::NotUpdating => {
                return Control {
                    about: Some(SHOW_WHY.to_owned()),
                    ..Control::button(NOT_UPDATING, Command::ShowUnreachable)
                };
            }
            Region::ReadOnly => (READ_ONLY.to_owned(), Role::Status),
            // What happened is told as it does, wherever the person is, so this is no status.
            Region::Altered => {
                let said = self.feed.state().altered().unwrap_or_default();
                return Control {
                    // Undo's key leads here. Text that takes the focus has no name of its own, and a tool would say nothing.
                    stop: Stop::Program,
                    ..Control::inert(said.to_owned(), Role::Group)
                };
            }
            Region::Theme => (THEME.to_owned(), Role::Heading),
            Region::Keyboard => (KEYBOARD.to_owned(), Role::Heading),
            // The help, the items, the stages, the lanes and the calls that wait declare their own, with what is in them.
            Region::Keys
            | Region::Note
            | Region::Damaged(_)
            | Region::Stage(_)
            | Region::StagePart(..)
            | Region::Lanes
            | Region::Axis
            | Region::Lane(_)
            | Region::LanePart(..)
            | Region::NextCall
            | Region::Ground
            | Region::Ask(..)
            | Region::Asked(..)
            | Region::AskedPart(..) => (String::new(), Role::Text),
        };
        // The focus goes there from a button that took a message away, changed its own row, or sent decisions.
        let takes_focus = matches!(
            region,
            Region::Beside | Region::Unsent(_) | Region::Decisions
        );
        let stop = if takes_focus {
            Stop::Program
        } else {
            Stop::Never
        };
        let about = match region {
            Region::File => self.signals_which(),
            Region::PageNote => self.page_why(),
            Region::Failure => self.content_why(),
            _ => None,
        };
        Control {
            stop,
            about,
            ..Control::inert(label, access)
        }
    }

    /// What is said where the conversation or the sessions would be, or beside them.
    pub(super) fn stands_now(&self) -> String {
        match self.feed.state().view() {
            View::Session(view) => match self.feed.state().shown_chat().map(|chat| chat.thread()) {
                Some(thread) if thread.shown().is_some() => match self.checks_long() {
                    true => READING_CALLS.to_owned(),
                    false => self.feed.state().standing(view.session).to_string(),
                },
                // Why it can't be read is told as what failed.
                Some(thread) if thread.error().is_some() => String::new(),
                Some(_) | None => READING.to_owned(),
            },
            // Those of every context are listed instead.
            View::Sessions(_) if self.feed.state().has_areas() => String::new(),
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

    /// Whether the side of a sub-agent shows of which not everything was read.
    pub(super) fn has_unread_side(&self) -> bool {
        let (View::Session(view), Some(chat)) =
            (self.feed.state().view(), self.feed.state().shown_chat())
        else {
            return false;
        };
        let thread = chat.thread().shown();
        let lane = thread.and_then(|it| it.lane(view.agent));
        lane.is_some_and(|it| !it.is_whole())
    }

    /// Whether there is a conversation to show, or calls in its place. Until one is read, or where it can't be, a box for it
    /// would say nothing.
    pub(super) fn has_talk(&self) -> bool {
        let chat = self.feed.state().shown_chat();
        let is_read = chat.is_some_and(|chat| chat.thread().shown().is_some());
        let has_said = !self.here.transcript.conversation().messages().is_empty();
        has_said || self.has_decisions() || is_read && !self.has_unread_side()
    }

    /// That the sub-agent whose side shows is read, or that some of it comes later.
    pub(super) fn reading_side(&self) -> &'static str {
        let state = self.feed.state();
        let (View::Session(view), Some(chat)) = (state.view(), state.shown_chat()) else {
            return "";
        };
        let is_reading = chat.side().is_some_and(|it| it.error().is_none());
        let is_busy = state.standing(view.session) == Standing::Answering;
        match (
            self.has_unread_side() && is_reading,
            is_busy && self.ended_side().is_empty(),
        ) {
            (true, true) => LATER,
            (true, false) => READING_SIDE,
            (false, _) => "",
        }
    }

    /// That the sub-agent whose side shows has ended and takes no message.
    pub(super) fn ended_side(&self) -> String {
        let state = self.feed.state();
        let is_read = state
            .shown_chat()
            .is_some_and(|it| it.thread().shown().is_some());
        let ended = state.takes_none();
        let ended = ended.filter(|it| is_read && *it == Refusal::Ended);
        ended.map(|it| it.to_string()).unwrap_or_default()
    }

    /// Why the items, or the sessions, or more of these, can't be read.
    pub(super) fn unlisted(&self) -> Option<String> {
        match self.feed.state().view() {
            View::Context(view) => {
                let error = view.covered().error()?;
                Some(format!("{UNREAD} {error}"))
            }
            View::Search(view) => Self::unfound(view),
            View::Sessions(_) if self.feed.state().has_areas() => None,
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
            View::Chats => "Chats",
            View::Sessions(_) if self.feed.state().has_areas() => "New chat",
            View::Sessions(_) => "Sessions",
            View::Session(_) => "Session",
            View::Signals(_) => "Signals",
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

    /// Why the session can't be read, the last message wasn't sent, or the last answer ended before its time, in the
    /// service's words.
    pub(super) fn fails_now(&self) -> Option<String> {
        if self.item().is_some() {
            return self.content_told(true);
        }
        if let Some(trouble) = self.feed.state().returned() {
            return Some(trouble.of_message());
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
        if let Some(trouble) = self.feed.state().trouble_of_decisions(chat.id()) {
            return Some(trouble.of_decisions());
        }
        let refused = chat.thread().error().filter(|it| !it.is_transient());
        if let Some(error) = refused {
            let others = if self.feed.state().has_areas() {
                OTHER_CHATS
            } else {
                OTHER_SESSIONS
            };
            return Some(if error.is_gone() {
                format!("{SESSION_GONE} {others}")
            } else {
                format!("{SESSION_REFUSED} {error} {others}")
            });
        }
        let side = chat.side().and_then(|side| side.error());
        if let Some(error) = chat.thread().error().or(side) {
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
        self.has_items() || self.has_sessions() || self.has_search() || self.has_chats()
    }

    /// Whether the chats of every context show, in a view of their own.
    pub(super) fn has_chats(&self) -> bool {
        matches!(self.feed.state().view(), View::Chats)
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
