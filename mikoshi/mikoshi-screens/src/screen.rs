//! A whole screen of the client, filled from `mikoshi-state`: the header, the contexts, a conversation, the
//! message to send, and what opens over them.
//!
//! Everything a person can use comes from the state: what there is and in which order, what each control says
//! and sends, what covers what, and where the focus goes. Here is only where it all stands.

use crate::Feed;
use crate::follow::{self, Shown};
use crate::tree::Contexts;
use mikoshi_state::command::{Command as Asked, Field, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog, InFilter, InHeader, InNotices, InPane, InView, Offer};
use mikoshi_state::settings::{Offered, Scheme as Chosen, SetName, Settings};
use mikoshi_state::state::{Event as Happened, State};
use mikoshi_state::tree::TreeId;
use mikoshi_state::view::View;
use native_catalog::{Catalog, Event, Source as Whose, Themes, Wanted};
use native_components::tokens::{
    DEFAULT, DEFAULT_PALETTE, Families, Finding, Hue, Role as PaletteRole, Scheme,
};
use native_components::{
    Grip, Kind, LinkKey, Names, Theme, Transcript, Tree, button_size, button_size_within,
    button_within, check, check_size, choice, choice_height, chosen_place, field, field_height,
    flow, label_size,
};
use native_markdown as markdown;
use native_toolkit::accesskit::Role as Access;
use native_toolkit::router::{Key, Modifiers, Press, Role, Shortcut};
use native_toolkit::{
    Backend, Control, Effect, Input, Job, List, Page, Point, Rect, Stop, Style, Ui,
};

/// What the client is called: the window's title, its frame's name for a tool, and the header's name.
pub const TITLE: &str = "Mikoshi";
/// The roles the client states over every palette: its accent is the palette's cyan, as the web client's app layer
/// sets `--color-accent: var(--cyan)` over web-foundation's magenta.
const ROLES: &[(PaletteRole, Hue)] = &[(PaletteRole::Accent, Hue::Cyan)];
/// How wide a window is at least that has room for the contexts beside the conversation.
const WIDE: f32 = 768.0;
/// How wide the contexts are, and a dialog at most, in em: layout, not tokens.
const PANE: f32 = 320.0 / 15.0;
const DIALOG: f32 = 560.0 / 15.0;
/// What a banner says while the service can't be reached. It stays the same while that holds, so that it is told
/// once; why is its description.
const UNREACHABLE: &str =
    "Can't reach the service. The client tries again by itself; what shows may be out of date.";
/// What a banner says while the client only reads.
const READ_ONLY: &str = "Read only: this client looks at this service, and changes nothing there.";
/// What reads again what failed.
const TRY_AGAIN: &str = "Try again";
/// What is said of something that the client will have, and this screen hasn't.
const MISSING: &str = "This screen doesn't have that yet.";

/// What there is to use, and the regions it's in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    /// A control of the header.
    Header(InHeader),
    /// A control of the side pane.
    Pane(InPane),
    /// A control of the main view.
    View(InView),
    /// A control of the open dialog.
    Dialog(InDialog),
    /// A control of a notice, by the notice's place in the list.
    Notice(usize, InNotice),
    /// A region, or what says something.
    Region(Region),
    /// A link in the conversation.
    Link(LinkKey),
    /// What selects by touch.
    Grip(Grip),
    /// What happened last, told to an accessibility tool and drawn nowhere; each is another, so that the same
    /// told twice is heard twice.
    Said(u64),
    /// Why the last thing asked for couldn't be done, drawn at the bottom; each refusal is another, for the same
    /// reason.
    Refused(u64),
}

/// A control of a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InNotice {
    /// The link to what it is about, which says it.
    Follow,
    /// The button that takes it away.
    Dismiss,
}

/// What others are in, or that says something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    /// The header, across the top.
    Header,
    /// The side pane, docked or as a drawer.
    Pane,
    /// The tree of contexts in the side pane.
    Contexts,
    /// The main view.
    View,
    /// The messages of the session shown.
    Conversation,
    /// How the session stands, or why there is nothing to see.
    Standing,
    /// The list of notices, when it is open.
    Notices,
    /// That the service can't be reached now, atop the main view.
    Unreachable,
    /// That the client only reads at this service, atop the main view.
    ReadOnly,
    /// The open dialog.
    Dialog,
    /// What the open dialog is about, and why it couldn't go ahead.
    Subject,
    /// Why the open dialog's last attempt failed.
    Trouble,
}

/// What a person can do here.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// What the state offers, or why it doesn't.
    Mikoshi(Box<Offer>),
    /// Something in the conversation.
    Conversation(markdown::Command),
    /// Closes the window.
    Quit,
    /// Reads the sets again and offers what is there now, as when a file of them changed. Sending it twice is safe.
    ReadSets,
    /// Moves the open dialog's body, as the keys of a region that scrolls do: the warnings' arrows, Page keys, Home
    /// and End. Home goes to the warnings' first line.
    Scroll(markdown::Scroll),
    /// What a control does as the focus lands on it: a tree's row becomes the current one (selection follows focus),
    /// and a field leaves no text selected elsewhere.
    Focused(Id),
}

/// The whole client screen: the header, the contexts, a conversation, the message to send, and what opens over
/// them, over a [`Feed`] of the state.
pub struct Screen<F> {
    feed: F,
    /// What the last frame was drawn with, made from the settings at its start.
    theme: Theme,
    themes: Themes,
    /// The system's scheme, which the setting `System` follows.
    system: Scheme,
    tree: Tree<Id>,
    transcript: Transcript<Id>,
    /// What the transcript shows.
    shown: Option<Shown>,
    body: Body,
    /// What of the main view scrolls, where it shows no conversation.
    scrolled: Body,
    /// Why the last thing that was asked for couldn't be done, until something else is asked for.
    refusal: Told,
    /// What happened last that a person is to hear of.
    said: Told,
    /// Where the palette of this name fails the check, as the settings list it. Kept, since the check resolves the
    /// palette in each scheme, about 2 ms; out of date when the palette chosen or the sets read change.
    warnings: Option<(String, Option<String>)>,
}

/// The last of something told, and how many were told before it: each is another node, since a tool tells a
/// live node when it comes or its name changes, and the same told again would change nothing.
#[derive(Default)]
struct Told {
    last: Option<(u64, String)>,
    /// Whether a frame's tree has held the last: a frame begins once the one before was told. Until then, more is
    /// joined onto it, so that two told within one frame are both heard.
    is_told: bool,
}

impl Told {
    /// Tells `text` anew.
    fn tell(&mut self, text: String) {
        let count = self.last.as_ref().map_or(0, |(count, _)| count + 1);
        self.last = Some((count, text));
        self.is_told = false;
    }

    /// Tells `text` with what no frame's tree has held yet.
    fn add(&mut self, text: &str) {
        match &mut self.last {
            Some((_, last)) if !self.is_told => {
                last.push(' ');
                last.push_str(text);
            }
            _ => self.tell(text.to_owned()),
        }
    }

    /// Ends telling: nothing is said now.
    fn clear(&mut self) {
        self.last = None;
    }

    /// Notes that the frame before was told what is told now, as the next begins.
    fn was_told(&mut self) {
        self.is_told = true;
    }

    /// What is told now, by its id.
    fn paged(&self) -> Option<(u64, &str)> {
        self.last
            .as_ref()
            .map(|(count, text)| (*count, text.as_str()))
    }
}

/// What of the open dialog scrolls, as one row.
struct Body {
    list: List<u8, ()>,
    height: f32,
    /// Where the warnings begin, from the body's top, for Home.
    warnings: f32,
    /// Where what had the focus was in the last frame, from the body's top: what moves, by a choice or by the text
    /// growing, or what is in a body that changed its height, is brought into view as the focus going to it is.
    focus: Option<(f32, f32)>,
}

const BODY: &str = "dialog";
/// The main view's controls, which scroll as one where they are taller than the window.
const VIEW: &str = "view";

/// A conversation with nothing in it.
fn blank() -> Transcript<Id> {
    let names = Names {
        whole: Id::Region(Region::Conversation),
        link: Id::Link,
        touch: Id::Grip,
        read: |id| match id {
            Id::Link(link) => Some(*link),
            _ => None,
        },
    };
    Transcript::new("conversation", names)
}

fn name(state: &State, focus: &Focus) -> Option<Id> {
    Some(match focus {
        Focus::Header(control) => Id::Header(*control),
        Focus::Pane(control) => Id::Pane(*control),
        Focus::View(control) => Id::View(control.clone()),
        Focus::Dialog(control) => Id::Dialog(*control),
        Focus::Notices(control) => {
            let (InNotices::Follow(key) | InNotices::Dismiss(key)) = control;
            let at = state.notices().iter().position(|(it, _)| it == key)?;
            let part = match control {
                InNotices::Follow(_) => InNotice::Follow,
                InNotices::Dismiss(_) => InNotice::Dismiss,
            };
            Id::Notice(at, part)
        }
        Focus::Elsewhere => return None,
    })
}

/// Which of the state's texts a field holds.
fn field_of(id: &Id) -> Option<Field> {
    Some(match id {
        Id::Header(InHeader::Search) => Field::Search,
        Id::View(InView::Message) => Field::Message,
        Id::View(InView::Note(call)) => Field::Note(*call),
        Id::Dialog(InDialog::Name) => Field::Name,
        Id::Dialog(InDialog::Filter(InFilter::Value(index))) => Field::Condition(*index),
        _ => return None,
    })
}

/// Where the focus goes from a control once it is gone or covered, in order. A row goes to its tree's current
/// one; what acts on a call or an answer to the message being written, which comes next; a notice to the list,
/// else to the bell; and everything else to the heading of the dialog or the view it was in.
fn fallbacks(id: &Id) -> Vec<Id> {
    let mut hints = match id {
        Id::Pane(InPane::Row(_)) => vec![Id::Region(Region::Contexts)],
        Id::View(
            InView::Interrupt
            | InView::Stop
            | InView::Verdict(_)
            | InView::Always(_)
            | InView::Note(_)
            | InView::Decide,
        ) => vec![Id::View(InView::Message)],
        Id::Notice(..) => vec![Id::Region(Region::Notices), Id::Header(InHeader::Notices)],
        _ => Vec::new(),
    };
    hints.push(match id {
        Id::Dialog(_) => Id::Dialog(InDialog::Top),
        _ => Id::View(InView::Top),
    });
    hints
}

/// Why none of what a control offers can be done.
fn refusal(role: &Role<Offer>) -> Option<&Refusal> {
    let offer = match role {
        Role::Inert => return None,
        Role::Button(offer) | Role::Link(offer) => offer,
        Role::Check { toggle, .. } => toggle,
        Role::Field { submit } | Role::Area { submit, .. } => submit,
        Role::Choice { options, .. } => options
            .iter()
            .map(|(_, offer)| offer)
            .find(|it| it.is_err())?,
        Role::Row { activate, .. } => activate.as_ref()?,
    };
    offer.as_ref().err()
}

/// The contexts of `state` as the side pane's tree, named as this screen names its rows.
pub fn rows(state: &State) -> Option<Contexts<'_, Id, Command>> {
    let name = |key| Id::Pane(InPane::Row(key));
    let key = |id: &Id| match id {
        Id::Pane(InPane::Row(key)) => Some(*key),
        _ => None,
    };
    Contexts::new(state, (name, key), offered)
}

/// Whether a control of the view stands below the conversation.
fn is_below(id: &Id) -> bool {
    matches!(
        id,
        Id::View(InView::Message | InView::Send | InView::Interrupt | InView::Stop)
    )
}

/// Whether a control opens something that has a tree of its own, which isn't drawn here.
fn is_missing(at: &Focus) -> bool {
    matches!(
        at,
        Focus::Header(InHeader::Upload)
            | Focus::Pane(InPane::Begin(Task::MoveContext | Task::EditRules))
    )
}

fn offered(offer: Offer) -> Command {
    Command::Mikoshi(Box::new(offer))
}

fn asked(command: Asked) -> Command {
    offered(Ok(command))
}

/// The command that offers `offered`, which the catalog tells and no dialog covers.
fn offer(offered: Offered) -> Asked {
    Asked::Settings(mikoshi_state::settings::Command::Offer(offered))
}

/// The command that tells what is wrong with the look, which no dialog covers.
fn tell_of_look(told: Option<String>) -> Asked {
    Asked::Settings(mikoshi_state::settings::Command::TellOfLook(told))
}

impl<F: Feed> Screen<F> {
    /// The screen over `feed`, with the sets of `themes`; `dark` is the system's scheme.
    pub fn new(feed: F, themes: Themes, dark: bool) -> Self {
        let system = if dark { Scheme::Dark } else { Scheme::Light };
        Self::with(feed, themes, system)
    }

    fn with(feed: F, themes: Themes, system: Scheme) -> Self {
        let (mut feed, mut themes) = (feed, themes);
        themes.state(ROLES);
        let _ = feed.run(offer(offered_sets(themes.catalog())));
        let wanted_now = wanted(feed.state().settings(), system);
        themes.choose(&wanted_now);
        let theme = Theme::new(&themes.resolved(&wanted_now), wanted_now.text, 1280.0);
        for Event::Told(told) in themes.events() {
            let _ = feed.run(tell_of_look(told));
        }
        let mut client = Self {
            feed,
            theme,
            themes,
            system,
            tree: Tree::new("contexts"),
            transcript: blank(),
            shown: None,
            body: Body {
                list: List::new(BODY, false),
                height: 0.0,
                warnings: 0.0,
                focus: None,
            },
            scrolled: Body {
                list: List::new(VIEW, false),
                height: 0.0,
                warnings: 0.0,
                focus: None,
            },
            refusal: Told::default(),
            said: Told::default(),
            warnings: None,
        };
        client.settle();
        client
    }

    /// Everything the screen shows.
    pub fn state(&self) -> &State {
        self.feed.state()
    }

    /// Gives back the feed, for its owner to shut down.
    pub fn into_feed(self) -> F {
        self.feed
    }

    /// The feed, for its owner to set what it answers, as a stand-in service or a measurement does. A person's
    /// command goes through [`Self::ask`], which says why it was refused and takes in what follows.
    pub fn feed_mut(&mut self) -> &mut F {
        &mut self.feed
    }

    /// What the last frame was drawn with, for tests.
    #[cfg(feature = "testing")]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The conversation as it is shown, for tests.
    #[cfg(feature = "testing")]
    pub fn transcript(&self) -> &Transcript<Id> {
        &self.transcript
    }

    /// Reads the sets again, as when a file is added to a folder of them, and offers what is there now.
    fn read_sets(&mut self) {
        self.themes.read_again();
        self.warnings = None;
        let _ = self.feed.run(offer(offered_sets(self.themes.catalog())));
    }

    /// Runs `command` as a control asks for it, with what the client does around it.
    pub fn ask(&mut self, command: Asked) {
        if command == Asked::ShowSettings {
            // A set a person added since shows in the list.
            self.read_sets();
        }
        match self.feed.run(command) {
            Ok(()) => self.refusal.clear(),
            Err(refusal) => self.refusal.tell(refusal.to_string()),
        }
        self.settle();
    }

    /// Brings the conversation shown to what the state has, as each frame does.
    fn follow(&mut self) {
        follow::follow(
            self.feed.state(),
            &mut self.shown,
            &mut self.transcript,
            blank,
        );
    }

    fn settle(&mut self) {
        self.feed.settle();
        self.follow();
    }

    /// Takes the state's outbox: what a person is told is told, and where the state asks the focus to go is the
    /// toolkit's, which owns it.
    fn take_events(&mut self) -> Vec<Effect<Id>> {
        let mut told = Vec::new();
        let mut asked = Vec::new();
        for event in self.feed.events() {
            match event {
                Happened::FocusRequested(at) => asked.extend(name(self.feed.state(), &at)),
                Happened::Reported(_) | Happened::Told(_) => told.extend(event.told()),
                // Not yet wired: the screen asks no system dialog for files yet.
                Happened::PickWanted(_) => {}
            }
        }
        if !told.is_empty() {
            self.said.add(&told.join(" "));
        }
        asked.into_iter().map(Effect::Focus).collect()
    }

    /// What happened last that a person is to hear of, for tests.
    #[cfg(feature = "testing")]
    pub fn said(&self) -> Option<&str> {
        self.said.last.as_ref().map(|(_, said)| said.as_str())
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
            refusal(&own.role).map(ToString::to_string)
        };
        let is_heading = self.feed.state().is_heading(at);
        let stop = if is_heading { Stop::Program } else { Stop::Tab };
        Some(Control {
            refused,
            stop,
            access: is_heading.then_some(Access::Heading),
            about,
            ..Control::new(label, own.role.map(offered))
        })
    }

    fn region(&self, region: Region) -> Control<Command> {
        let (label, access) = match region {
            Region::Header => ("Header".to_owned(), Access::Header),
            Region::Pane => {
                // As a drawer it covers the rest, as a dialog does.
                let access = if self.feed.state().has_drawer() {
                    Access::Dialog
                } else {
                    Access::Navigation
                };
                ("Contexts".to_owned(), access)
            }
            Region::Contexts => ("Context tree".to_owned(), Access::Tree),
            Region::View => (self.main_name().to_owned(), Access::Main),
            Region::Conversation => ("Conversation".to_owned(), Access::Log),
            Region::Standing => (self.standing(), Access::Label),
            Region::Notices => {
                let name = if self.feed.state().notices().is_empty() {
                    "No notices"
                } else {
                    "Notices"
                };
                (name.to_owned(), Access::Region)
            }
            Region::Dialog => {
                let title = self
                    .feed
                    .state()
                    .dialog()
                    .map_or("", |dialog| dialog.title());
                (title.to_owned(), Access::Dialog)
            }
            Region::Subject => (self.subject().unwrap_or_default(), Access::Label),
            Region::Trouble => (
                self.feed.state().trouble().unwrap_or_default(),
                Access::Alert,
            ),
            Region::Unreachable => {
                let why = self.feed.state().unreachable().map(ToString::to_string);
                return Control {
                    about: why.map(|why| format!("Why: {why}")),
                    ..Control::inert(UNREACHABLE, Access::Alert)
                };
            }
            Region::ReadOnly => (READ_ONLY.to_owned(), Access::Status),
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

    /// Where the chosen palette fails the check, while the settings are open and the warnings are worked out.
    fn warned(&self) -> Option<&str> {
        let palette = self.feed.state().settings().palette.as_str();
        let is_open = self.feed.state().dialog() == Some(&mikoshi_state::dialog::Dialog::Settings);
        match &self.warnings {
            Some((name, text)) if is_open && name == palette => text.as_deref(),
            _ => None,
        }
    }

    fn subject(&self) -> Option<String> {
        use mikoshi_state::dialog::Dialog;
        match self.feed.state().dialog()? {
            Dialog::CreateContext { parent, .. } => Some(format!("Under {parent}")),
            _ => None,
        }
    }

    fn has_conversation(&self) -> bool {
        let chat = self.feed.state().shown_chat();
        chat.is_some_and(|chat| chat.thread().shown().is_some())
    }

    /// Declares what the toolkit, which owns the focus, needs to keep it: the layers that open over the page and
    /// what each focuses first; that the view's controls are new ones at each visit, a dialog's in each dialog, and
    /// the notices' whenever they change, as the web makes them anew; where the focus goes from a control that is
    /// gone; and what a control does as the focus lands on it.
    fn declare_focus<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let state = self.feed.state();
        page.generation(Id::Region(Region::View), state.visits());
        page.generation(Id::Region(Region::Dialog), state.dialogs());
        page.generation(Id::Region(Region::Notices), state.notices().version());
        if state.has_drawer() && state.shows_contexts() {
            let tree = Id::Region(Region::Contexts);
            page.layer(Id::Region(Region::Pane), 0, Some(tree));
        }
        let first = state.first_control().and_then(|first| name(state, &first));
        if state.dialog().is_some() {
            // Each dialog is a layer of its own, even where it takes another's place.
            page.layer(Id::Region(Region::Dialog), state.dialogs(), first);
        } else if state.shows_notices() {
            // The list stays the same layer while notices come and go, though its controls are new ones then.
            page.layer(Id::Region(Region::Notices), 0, first);
        }
        page.fallback = Some(fallbacks);
        page.on_focus = Some(|id| {
            let is_row = matches!(id, Id::Pane(InPane::Row(_)) | Id::Dialog(InDialog::Row(_)));
            (is_row || field_of(id).is_some()).then(|| Command::Focused(id.clone()))
        });
    }

    /// What a control does as the focus lands on it.
    fn focused(&mut self, id: &Id) {
        let row = match id {
            Id::Pane(InPane::Row(key)) => Some((TreeId::Side, *key)),
            Id::Dialog(InDialog::Row(key)) => Some((TreeId::Target, *key)),
            _ => None,
        };
        if let Some((tree, key)) = row {
            // It is the tree's current row now; nothing is refused, so nothing is told.
            let _ = self.feed.run(Asked::GoToRow(tree, key));
            self.settle();
        }
        if field_of(id).is_some() {
            // Text is selected there now, and nowhere else.
            self.transcript.deselect();
        }
    }

    /// The controls of a region that stand there now, in order, but for rows.
    fn ids(&self, is_it: impl Fn(&Id) -> bool) -> Vec<Id> {
        let order = self.feed.state().order().into_iter();
        let ids = order.filter_map(|focus| name(self.feed.state(), &focus));
        ids.filter(|id| !matches!(id, Id::Pane(InPane::Row(_))) && is_it(id))
            .collect()
    }
}

impl<F: Feed> native_toolkit::App for Screen<F> {
    type Id = Id;
    type Command = Command;

    fn begin(&mut self, input: &Input, _backend: &mut dyn Backend) {
        // The frame before told its tree; what comes from here on is this frame's.
        self.said.was_told();
        let is_wide = input.size.0 >= WIDE;
        if self.feed.state().is_wide() != is_wide {
            let _ = self.feed.run(Asked::SetWide(is_wide));
        }
        self.settle();
    }

    fn page(&self) -> Page<'_, Id, Command> {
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
        for at in state.order() {
            let Some(id) = name(state, &at) else {
                continue;
            };
            let around = region(&id);
            if open != Some(around) {
                if open == Some(Region::View) && std::mem::take(&mut has_talk) {
                    self.talk(&mut page);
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
                if around == Region::Dialog {
                    page.scrolls(BODY);
                }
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
            if let Some(control) = self.control(&at) {
                let is_title = id == Id::Dialog(InDialog::Top);
                if id == Id::Dialog(InDialog::Warnings) {
                    // A region that scrolls, as the idiom has it: a stop whose arrows, Page keys, Home and End move it.
                    page.open(id, control, scroll_keys());
                    page.close();
                    continue;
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
                page.add(id, control);
                if is_title {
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
            page.add(Id::Refused(count), Control::inert(why, Access::Alert));
        }
        if let Some((count, said)) = self.said.paged() {
            page.add(Id::Said(count), Control::inert(said, Access::Status));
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

    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        match command {
            Command::Mikoshi(offer) => match *offer {
                // One that can't be done is shown as such, and some keys have nowhere to show it.
                Ok(command) => self.ask(command),
                Err(refusal) => self.refusal.tell(refusal.to_string()),
            },
            Command::Conversation(command) => {
                let left = self.transcript.run(command, backend);
                if let Some(markdown::Command::Open(target)) = left {
                    println!("opened {target}");
                }
            }
            Command::Quit => backend.close(),
            Command::ReadSets => self.read_sets(),
            Command::Scroll(scroll) => self.body.scroll(scroll),
            Command::Focused(id) => self.focused(&id),
        }
        backend.wake();
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        self.take_events()
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let window = ui.window();
        self.restyle(window.width());
        let theme = self.theme.clone();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let header = self.header(ui, window);
        let mut view = Rect {
            top: header,
            ..window
        };
        let is_docked = self.feed.state().shows_contexts() && !self.feed.state().has_drawer();
        if is_docked {
            let wide = theme.em(PANE).min(window.width() * 0.45).round();
            view.left += wide;
            let pane = Rect {
                top: header,
                right: view.left,
                ..window
            };
            self.pane(ui, pane);
            let line = Rect::new(pane.right - 1.0, pane.top, pane.right, pane.bottom);
            ui.backend.fill(line, 0.0, theme.rule);
        }
        self.view(ui, view);
        if self.feed.state().shows_notices() {
            self.notices(ui, window, header);
        }
        if self.feed.state().has_drawer() && self.feed.state().shows_contexts() {
            let wide = theme.em(PANE).min(window.width() - 48.0).round();
            let pane = Rect {
                right: wide,
                ..window
            };
            ui.backend.fill(window, 0.0, theme.bg.scrim);
            ui.backend.fill(pane, 0.0, theme.bg.base);
            self.pane(ui, pane);
        }
        if self.feed.state().dialog().is_some() {
            self.dialog(ui, window);
        }
        self.refusal(ui, window);
    }
}

/// Where each part stands.
impl<F: Feed> Screen<F> {
    /// Shows the header, and returns its bottom.
    fn header(&mut self, ui: &mut Ui<'_, Id>, window: Rect) -> f32 {
        let theme = self.theme.clone();
        let inside = window.inset(theme.space.xs, theme.space.xs2);
        let gap = theme.space.xs2;
        let title = theme.heading(theme.size.l, theme.ink);
        let title = ui.words(TITLE, title);
        let of = |control| Id::Header(control);
        let mut all = vec![of(InHeader::Contexts)];
        let buttons = self.ids(|id| {
            matches!(id, Id::Header(control)
                if !matches!(control, InHeader::Contexts | InHeader::Search))
        });
        let contexts = button_size(ui, &theme, &all[0]);
        all.extend(buttons);
        let mut sizes = vec![contexts, (title.width, title.height)];
        for id in &all[1..] {
            sizes.push(button_size(ui, &theme, id));
        }
        let search = field_height(&theme, 1, false);
        let buttons = sizes[2..].iter().map(|it| it.0 + gap).sum::<f32>();
        let left = contexts.0 + title.width + 3.0 * gap;
        let room = inside.width() - left - buttons;
        let is_one_row = room > theme.em(160.0 / 15.0);
        let place = if is_one_row {
            sizes.insert(2, (room.min(theme.em(28.0)), search));
            2
        } else {
            sizes.push((inside.width(), search));
            sizes.len() - 1
        };
        let (mut places, bottom) = flow(inside, (gap, gap), sizes);
        if is_one_row {
            let shift = inside.right - places.last().map_or(inside.right, |last| last.right);
            for place in &mut places[3..] {
                *place = place.moved(shift, 0.0);
            }
        }
        let field = places.remove(place);
        let name = places.remove(1);
        ui.backend.text(name.corner(), &title, None);
        // Where Tab goes is the state's to say; this is only where things stand.
        for (id, place) in all.iter().zip(places) {
            self.put(ui, id, place);
        }
        self.put(ui, &of(InHeader::Search), field);
        let line = bottom + theme.space.xs2;
        let line = Rect::new(window.left, line - theme.width.thin, window.right, line);
        ui.backend.fill(line, 0.0, theme.rule);
        line.bottom
    }

    fn pane(&mut self, ui: &mut Ui<'_, Id>, pane: Rect) {
        let theme = self.theme.clone();
        ui.place(&Id::Region(Region::Pane), pane);
        let inside = pane.inset(theme.space.xs, theme.space.xs2);
        let ids = self.ids(|id| matches!(id, Id::Pane(_)));
        let bottom = self.put_all(ui, &ids, inside);
        // The head keeps the room for every action it may offer, so that choosing a context moves no row beneath it.
        let gap = theme.space.xs2;
        let all = self.feed.state().pane_labels().into_iter();
        let mut sizes: Vec<_> = all.map(|name| label_size(ui, &theme, name)).collect();
        if ids.contains(&Id::Pane(InPane::Close)) {
            sizes.insert(0, button_size(ui, &theme, &Id::Pane(InPane::Close)));
        }
        let bottom = bottom.max(flow(inside, (gap, gap), sizes).1);
        let rows = Rect {
            top: bottom + 10.0,
            right: pane.right - 1.0,
            ..pane
        };
        if let Some(contexts) = self::rows(self.feed.state()) {
            self.tree.show(ui, &theme, rows, &contexts);
        }
    }

    fn view(&mut self, ui: &mut Ui<'_, Id>, view: Rect) {
        let theme = self.theme.clone();
        let mut inside = view.inset(12.0, 10.0);
        inside.top = self.banners(ui, inside);
        let has_conversation = self.has_conversation();
        let tools = self.ids(|id| matches!(id, Id::View(_)) && !(has_conversation && is_below(id)));
        if !has_conversation {
            self.scroll_view(ui, view, inside, &tools);
            return;
        }
        let mut top = self.put_all(ui, &tools, inside) + 10.0;
        // Why the view's Try again is there, under the tools, as wide as the view.
        let again = ui.control(&Id::View(InView::Reload));
        if let Some(why) = again.and_then(|it| it.about) {
            let mut job = Job::new(&why, theme.words(theme.danger.ink));
            job.width = inside.width();
            let words = ui.backend.lay(job);
            ui.backend.text(Point::new(inside.left, top), &words, None);
            top += words.height + 10.0;
        }
        let standing = ui.control(&Id::Region(Region::Standing));
        let standing = standing.map(|it| it.name).unwrap_or_default();
        // Not every session takes a message.
        let message = Id::View(InView::Message);
        let (fields, buttons): (Vec<Id>, Vec<Id>) = self
            .ids(is_below)
            .into_iter()
            .partition(|id| *id == message);
        let sizes: Vec<_> = buttons.iter().map(|id| self.size(ui, id, 0.0)).collect();
        let wide = sizes.iter().map(|it| it.0).fold(0.0, f32::max);
        let gap = theme.space.xs2;
        let mut height = sizes.iter().map(|it| it.1 + gap).sum::<f32>();
        if !fields.is_empty() {
            let beside = height - gap + theme.notes().line + theme.space.xs3;
            height = field_height(&theme, 2, true).max(beside);
        }
        let composer = Rect {
            top: (inside.bottom - height).max(top),
            ..inside
        };
        let field = Rect {
            right: composer.right - wide - 10.0,
            ..composer
        };
        for id in &fields {
            self.put(ui, id, field);
        }
        let mut bottom = composer.bottom;
        for (id, (_, height)) in buttons.iter().zip(&sizes).rev() {
            let place = Rect::new(
                composer.right - wide,
                bottom - height,
                composer.right,
                bottom,
            );
            self.put(ui, id, place);
            bottom = place.top - gap;
        }
        let mut talk = Rect {
            top,
            bottom: composer.top - 8.0,
            ..inside
        };
        if !standing.is_empty() {
            let words = ui.words(&standing, theme.notes());
            talk.bottom -= words.height + 4.0;
            let at = Point::new(talk.left, talk.bottom + 4.0);
            ui.backend.text(at, &words, None);
        }
        self.transcript.show(ui, &theme, talk);
        ui.backend
            .edge(talk, theme.radius.m, theme.width.thin, theme.rule);
    }

    /// Shows a view with no conversation: its controls, why its Try again is there, and how it stands, in a region that
    /// scrolls as one where they are taller than the window, as a list's are at 390 px or at the largest text. The
    /// focus going to one brings it into view.
    fn scroll_view(&mut self, ui: &mut Ui<'_, Id>, view: Rect, inside: Rect, tools: &[Id]) {
        let theme = self.theme.clone();
        // The ring around what has the keyboard needs some room.
        let reach = 6.0;
        let gap = theme.space.xs2;
        let width = inside.width();
        let sizes: Vec<_> = tools.iter().map(|id| self.size(ui, id, width)).collect();
        let (places, mut end) = flow(Rect::new(0.0, 0.0, width, 0.0), (gap, gap), sizes);
        let mut said = Vec::new();
        // Why the view's Try again is there, under the tools, as wide as the view.
        let again = ui.control(&Id::View(InView::Reload));
        if let Some(why) = again.and_then(|it| it.about) {
            let mut job = Job::new(&why, theme.words(theme.danger.ink));
            job.width = width;
            let words = ui.backend.lay(job);
            said.push((0.0, end + 10.0, words.height, words));
            end += 10.0 + said[0].2;
        }
        let standing = ui.control(&Id::Region(Region::Standing));
        let standing = standing.map(|it| it.name).unwrap_or_default();
        let shown = Rect {
            top: inside.top - reach,
            ..view
        };
        if !standing.is_empty() {
            let words = ui.words(&standing, theme.words(theme.muted));
            // In the middle of what is left, where there is room.
            let room = shown.height() - 2.0 * reach - end - 10.0;
            let below = end + 10.0 + ((room - words.height) / 2.0).max(0.0);
            let left = ((width - words.width) / 2.0).max(0.0);
            said.push((left, below, words.height, words));
            end = below + said[said.len() - 1].2;
        }
        let height = end + 2.0 * reach;
        let focus = tools.iter().position(|id| ui.focus() == Some(id));
        let focus = focus.map(|index| (places[index].top, places[index].bottom + 2.0 * reach));
        let top = self.scrolled.settle(ui, &theme, shown, height, focus) + reach;
        let left = inside.left;
        ui.within(shown, |ui| {
            for (id, place) in tools.iter().zip(&places) {
                self.put(ui, id, place.moved(left, top));
            }
            for (from, below, _, words) in &said {
                ui.backend
                    .text(Point::new(left + from, top + below), words, None);
            }
        });
        let (_, track) = List::<u8, ()>::divide(shown);
        self.scrolled.list.paint_bar(ui, track);
    }

    /// Shows what holds atop the main view, each across it, and returns the bottom of the last.
    fn banners(&self, ui: &mut Ui<'_, Id>, inside: Rect) -> f32 {
        let theme = self.theme.clone();
        let (edge, gap) = (theme.space.xs, theme.space.xs2);
        let mut top = inside.top;
        for (banner, scale) in [
            (Region::Unreachable, theme.warning),
            (Region::ReadOnly, theme.accent),
        ] {
            let id = Id::Region(banner);
            let Some(control) = ui.control(&id) else {
                continue;
            };
            let inner = inside.width() - 2.0 * edge - theme.width.thick;
            let mut job = Job::new(&control.name, theme.words(theme.ink));
            job.width = inner;
            let words = ui.backend.lay(job);
            let about = control.about.map(|about| {
                let mut job = Job::new(&about, theme.notes());
                job.width = inner;
                ui.backend.lay(job)
            });
            let below = about.as_ref().map_or(0.0, |it| it.height + theme.space.xs3);
            let rect = Rect::new(
                inside.left,
                top,
                inside.right,
                top + words.height + below + 2.0 * edge,
            );
            ui.place(&id, rect);
            ui.backend.fill(rect, theme.radius.s, scale.tint);
            let mark = Rect {
                right: rect.left + theme.width.thick,
                ..rect
            };
            ui.backend.fill(mark, 0.0, scale.stroke);
            let left = mark.right + edge;
            ui.backend
                .text(Point::new(left, rect.top + edge), &words, None);
            if let Some(about) = &about {
                let at = Point::new(left, rect.top + edge + words.height + theme.space.xs3);
                ui.backend.text(at, about, None);
            }
            top = rect.bottom + gap;
        }
        top
    }

    /// The list of notices, under the bell: each says what it is about as a link to it, with a button that takes
    /// it away below.
    fn notices(&mut self, ui: &mut Ui<'_, Id>, window: Rect, top: f32) {
        let theme = self.theme.clone();
        let wide = theme.em(PANE).min(window.width() - 24.0);
        let (edge, gap) = (theme.space.s, theme.space.xs);
        let inner = wide - 2.0 * edge;
        let corner = Point::new(window.right - wide - theme.space.xs, top + theme.space.xs3);
        let count = self.feed.state().notices().len();
        if count == 0 {
            let mut job = Job::new("No notices", theme.words(theme.muted));
            job.width = inner;
            let words = ui.backend.lay(job);
            let sheet = Rect::sized(corner, wide, words.height + 2.0 * edge);
            self.sheet(ui, &Id::Region(Region::Notices), sheet);
            ui.backend.text(corner.moved(edge, edge), &words, None);
            return;
        }
        // Laid out first, to know how high the sheet is.
        let mut laid = Vec::new();
        let mut height = edge;
        for at in 0..count {
            let follow = Id::Notice(at, InNotice::Follow);
            let said = ui.control(&follow).map(|it| it.name).unwrap_or_default();
            let style = Style {
                underline: true,
                ..theme.words(theme.primary.ink)
            };
            let mut job = Job::new(&said, style);
            job.width = inner;
            let words = ui.backend.lay(job);
            let dismiss = Id::Notice(at, InNotice::Dismiss);
            let button = button_size(ui, &theme, &dismiss);
            let top = height;
            height += words.height + gap + button.1 + edge;
            laid.push((top, words, button));
        }
        let sheet = Rect::sized(corner, wide, height);
        self.sheet(ui, &Id::Region(Region::Notices), sheet);
        let left = corner.x + edge;
        for (at, (top, words, button)) in laid.into_iter().enumerate() {
            if at > 0 {
                let rule = corner.y + top - edge / 2.0;
                let line = Rect::new(left, rule - theme.width.thin, left + inner, rule);
                ui.backend.fill(line, 0.0, theme.rule);
            }
            let follow = Id::Notice(at, InNotice::Follow);
            let place = Rect::sized(Point::new(left, corner.y + top), inner, words.height);
            ui.place(&follow, place);
            ui.backend.text(place.corner(), &words, None);
            if ui.is_marked(&follow) {
                native_components::ring(ui, &theme, place);
            }
            let dismiss = Id::Notice(at, InNotice::Dismiss);
            let corner = Point::new(left + inner - button.0, place.bottom + gap);
            self.put(ui, &dismiss, Rect::sized(corner, button.0, button.1));
        }
    }

    /// Says at the bottom, over everything, why the last thing couldn't be done.
    fn refusal(&self, ui: &mut Ui<'_, Id>, window: Rect) {
        let Some((count, _)) = &self.refusal.last else {
            return;
        };
        let id = Id::Refused(*count);
        let Some(why) = ui.control(&id) else {
            return;
        };
        let theme = self.theme.clone();
        let (edge, most) = (theme.space.xs, window.width() - 24.0);
        let mut job = Job::new(why.name, theme.words(theme.danger.ink));
        job.width = most - 2.0 * edge;
        let words = ui.backend.lay(job);
        let (wide, high) = (words.width + 2.0 * edge, words.height + 2.0 * edge);
        let corner = Point::new(window.center().x - wide / 2.0, window.bottom - high - 12.0);
        let sheet = Rect::sized(corner, wide, high);
        self.sheet(ui, &id, sheet);
        ui.backend.text(corner.moved(edge, edge), &words, None);
    }

    /// The ground of something that lies over the rest. A press on it is a press on nothing.
    fn sheet(&self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        ui.place(id, rect);
        let theme = &self.theme;
        ui.backend.fill(rect, theme.radius.m, theme.bg.raised);
        ui.backend
            .edge(rect, theme.radius.m, theme.width.thin, theme.outline);
    }

    fn dialog(&mut self, ui: &mut Ui<'_, Id>, window: Rect) {
        let theme = self.theme.clone();
        let (gap, edge) = (theme.space.xs, theme.space.s);
        let width = theme.em(DIALOG).min(window.width() - 24.0);
        let inner = width - 2.0 * edge;
        let of = |control| Id::Dialog(control);
        let is_around = |id: &Id| {
            matches!(
                id,
                Id::Dialog(InDialog::Top | InDialog::Close | InDialog::Confirm)
            )
        };
        let ids = self.ids(|id| matches!(id, Id::Dialog(_)) && !is_around(id));

        // What is in it, from the top of its body.
        let said = |ui: &mut Ui<'_, Id>, region, color| {
            let control = ui.control(&Id::Region(region))?;
            let mut job = Job::new(control.name, theme.words(color));
            job.width = inner;
            Some(ui.backend.lay(job))
        };
        let subject = said(ui, Region::Subject, theme.ink);
        let trouble = said(ui, Region::Trouble, theme.danger.ink);
        let start = subject.as_ref().map_or(0.0, |it| it.height + gap);
        let body = Rect::new(0.0, start, inner, start);
        let sizes: Vec<_> = ids.iter().map(|id| self.size(ui, id, inner)).collect();
        let (places, mut end) = flow(body, (gap, gap), sizes);
        let trouble_at = end + gap;
        if let Some(trouble) = &trouble {
            end = trouble_at + trouble.height;
        }
        // The ring around what has the keyboard needs some room.
        let reach = 6.0;
        let height = end + 2.0 * reach;

        let close = of(InDialog::Close);
        let mut top = self.size(ui, &close, 0.0);
        let title = ui.control(&of(InDialog::Top));
        let mut title = Job::new(title.map_or(String::new(), |it| it.name), self.heading());
        title.width = inner - top.0 - gap;
        top.1 = ui.backend.lay(title).height.max(top.1);
        let confirm = of(InDialog::Confirm);
        let foot = if ui.control(&confirm).is_some() {
            self.size(ui, &confirm, 0.0).1 + gap
        } else {
            0.0
        };
        let around = 2.0 * edge + top.1 + gap + foot;
        let room = (window.height() - 24.0 - around).max(40.0);
        let shown = height.min(room);
        let corner = window.center().moved(-width / 2.0, -(around + shown) / 2.0);
        let corner = Point::new(corner.x.round(), corner.y.round());
        let sheet = Rect::sized(corner, width, around + shown);
        ui.backend.fill(window, 0.0, theme.bg.scrim);
        self.sheet(ui, &Id::Region(Region::Dialog), sheet);
        let inside = sheet.inset(edge, edge);

        let title = Rect {
            bottom: inside.top + top.1,
            right: inside.right - top.0 - gap,
            ..inside
        };
        self.put(ui, &of(InDialog::Top), title);
        let place = Rect::new(title.right + gap, title.top, inside.right, title.bottom);
        self.put(ui, &close, place);
        if foot > 0.0 {
            let (wide, high) = self.size(ui, &confirm, 0.0);
            let corner = Point::new(inside.right - wide, inside.bottom - high);
            self.put(ui, &confirm, Rect::sized(corner, wide, high));
        }

        let view = Rect::sized(
            Point::new(inside.left - edge, title.bottom + gap - reach),
            width,
            shown,
        );
        // What has the focus: a choice's chosen option, or the whole control.
        let focus = ids
            .iter()
            .position(|id| ui.focus() == Some(id))
            .map(|index| {
                let place = places[index];
                let part = chosen_place(ui, &theme, &ids[index], place.width());
                let part = part.map_or(place, |it| it.moved(place.left, place.top));
                // A part taller than the view, as a long list of warnings, shows from its top, with the margin a reveal keeps.
                (
                    part.top,
                    (part.bottom + 2.0 * reach).min(part.top + shown / 2.0),
                )
            });
        let warnings = ids
            .iter()
            .position(|id| *id == Id::Dialog(InDialog::Warnings));
        if let Some(index) = warnings {
            self.body.warnings = places[index].top;
        }
        let top = self.body.settle(ui, &theme, view, height, focus) + reach;
        let left = inside.left;
        ui.within(view, |ui| {
            if let Some(subject) = &subject {
                ui.backend.text(Point::new(left, top), subject, None);
            }
            for (id, place) in ids.iter().zip(&places) {
                let place = place.moved(left, top);
                if *id == Id::Dialog(InDialog::Warnings) {
                    // Lines scrolled part out of view end inside the ring, with the text's own margin from it.
                    let inside = place.cut(&view.inset(reach, reach));
                    ui.within(inside.inset(0.0, theme.space.xs), |ui| {
                        self.put(ui, id, place)
                    });
                } else {
                    self.put(ui, id, place);
                }
            }
            if let Some(trouble) = &trouble {
                let at = Point::new(left, top + trouble_at);
                ui.backend.text(at, trouble, None);
            }
            // The warnings scroll under their ring, which stays on the part in view.
            if let Some(index) = warnings.filter(|it| ui.is_marked(&ids[*it])) {
                let place = places[index].moved(left, top);
                let shown = place.cut(&view.inset(reach, reach));
                native_components::ring(ui, &theme, shown);
            }
        });
        let (_, track) = List::<u8, ()>::divide(view);
        self.body.list.paint_bar(ui, track);
    }

    /// Shows controls side by side, in rows, and returns the bottom of the last.
    fn put_all(&mut self, ui: &mut Ui<'_, Id>, ids: &[Id], rect: Rect) -> f32 {
        let sizes: Vec<_> = ids
            .iter()
            .map(|id| self.size(ui, id, rect.width()))
            .collect();
        let gap = self.theme.space.xs2;
        let (places, bottom) = flow(rect, (gap, gap), sizes);
        for (id, place) in ids.iter().zip(places) {
            self.put(ui, id, place);
        }
        bottom
    }

    /// How wide and high a control is, where there is room for one this wide.
    fn size(&self, ui: &mut Ui<'_, Id>, id: &Id, width: f32) -> (f32, f32) {
        let theme = &self.theme;
        let Some(control) = ui.control(id) else {
            return (0.0, 0.0);
        };
        match control.role {
            Role::Check { .. } => {
                let width = if width > 0.0 { width } else { f32::INFINITY };
                check_size(ui, theme, id, width)
            }
            Role::Choice { .. } => (width, choice_height(ui, theme, id, width)),
            Role::Field { .. } | Role::Area { .. } => (width, field_height(theme, 1, true)),
            Role::Inert if *id == Id::Dialog(InDialog::Warnings) => {
                // Set in from its ring, which goes round it.
                let pad = theme.space.xs;
                let mut job = Job::new(control.about.unwrap_or_default(), self.running());
                job.width = (width - 2.0 * pad).max(1.0);
                (width, ui.backend.lay(job).height.ceil() + 2.0 * pad)
            }
            Role::Inert => {
                let words = ui.words(&control.name, self.heading());
                (words.width.ceil(), words.height)
            }
            _ if width > 0.0 => button_size_within(ui, theme, id, width),
            _ => button_size(ui, theme, id),
        }
    }

    /// What a dialog says in running text, such as the warnings of a palette.
    fn running(&self) -> Style {
        Style {
            color: self.theme.ink,
            ..self.theme.notes()
        }
    }

    fn heading(&self) -> Style {
        self.theme.heading(self.theme.size.l, self.theme.ink)
    }

    /// Shows a control by what it is to a person.
    fn put(&mut self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        let theme = self.theme.clone();
        let Some(control) = ui.control(id) else {
            return;
        };
        let at = |_, _| rect.corner();
        match control.role {
            Role::Button(()) => {
                let goes_on = matches!(id, Id::View(InView::Send) | Id::Dialog(InDialog::Confirm));
                let kind = if goes_on { Kind::Primary } else { Kind::Plain };
                button_within(ui, &theme, kind, id, rect.width(), at);
            }
            Role::Link(()) => drop(button_within(ui, &theme, Kind::Link, id, rect.width(), at)),
            Role::Check { .. } => check(ui, &theme, id, rect),
            Role::Choice { .. } => choice(ui, &theme, id, rect),
            Role::Field { .. } | Role::Area { .. } => self.edit(ui, id, rect),
            Role::Inert | Role::Row { .. } => {
                let is_said = *id == Id::Dialog(InDialog::Warnings);
                let style = if is_said {
                    self.running()
                } else {
                    self.heading()
                };
                let text = if is_said {
                    control.about.unwrap_or_default()
                } else {
                    control.name
                };
                let pad = if is_said { theme.space.xs } else { 0.0 };
                let mut job = Job::new(text, style);
                job.width = (rect.width() - 2.0 * pad).max(1.0).ceil();
                let words = ui.backend.lay(job);
                ui.place(id, rect);
                ui.backend.text(rect.corner().moved(pad, pad), &words, None);
                if ui.is_marked(id) && !is_said {
                    native_components::ring(ui, &theme, rect);
                }
            }
        }
    }

    /// Shows a field with the state's text in it.
    fn edit(&self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        let Some(which) = field_of(id) else {
            return;
        };
        let hint = (which == Field::Search).then(|| self.feed.state().search_prompt());
        let text = match which {
            Field::Search => self.feed.state().query(),
            Field::Message => self.feed.state().draft(),
            _ => self
                .feed
                .state()
                .dialog()
                .and_then(|dialog| dialog.text(which))
                .unwrap_or(""),
        };
        field(ui, &self.theme, id, rect, (text, hint.as_deref()));
    }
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

impl Body {
    /// Moves the body as a key of the warnings asks.
    fn scroll(&mut self, scroll: markdown::Scroll) {
        use markdown::Scroll;
        match scroll {
            Scroll::Up => self.list.scroll_lines(-1.0),
            Scroll::Down => self.list.scroll_lines(1.0),
            Scroll::PageUp => self.list.scroll_pages(-1.0),
            Scroll::PageDown => self.list.scroll_pages(1.0),
            Scroll::Start => self.list.scroll_to(f64::from(self.warnings)),
            Scroll::End => self.list.scroll_to(f64::MAX),
        }
    }

    /// Fits the body to its view, with a control that the focus has just gone to in it. Returns where its top is.
    fn settle(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        height: f32,
        focus: Option<(f32, f32)>,
    ) -> f32 {
        let has_grown = self.height.to_bits() != height.to_bits();
        if has_grown {
            self.height = height;
            let old = self.list.rows().len();
            self.list.replace(0..old, vec![(0, height, (0.0, 0.0))]);
        }
        let look = theme.look(view.width());
        let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| height;
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.scroll(ui, view);
        let has_moved = focus.map(bits) != self.focus.map(bits);
        self.focus = focus;
        if let Some(part) = focus.filter(|_| ui.has_gone() || has_moved || has_grown) {
            self.list.reveal(ui.budget(), 0, &mut lay, |()| Some(part));
        }
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.top(0)
    }
}

/// A place's edges as bits, to tell whether it moved.
fn bits((top, bottom): (f32, f32)) -> (u32, u32) {
    (top.to_bits(), bottom.to_bits())
}

/// Where a palette, a person's or the system's, fails the check, in each scheme, as the settings list it: first what
/// it adds to the set it extends, then what it keeps of that set's, under their own heading; `None` where it fails
/// nowhere, or the palette is shipped, whose sets are tested instead.
fn warnings(catalog: &Catalog, palette: &str) -> Option<String> {
    if catalog.get(palette)?.findings == 0 {
        return None;
    }
    let found = catalog.warnings(palette);
    let line = |(scheme, finding): &(Scheme, Finding)| {
        let scheme = match scheme {
            Scheme::Light => "Light",
            Scheme::Dark => "Dark",
        };
        let note = if finding.is_note() {
            " (a note: contrast wins)"
        } else {
            ""
        };
        format!("{scheme}: {finding}{note}.")
    };
    // The default's palette is zen's, which a person knows by that name.
    let laid_over = if found.baseline == DEFAULT {
        DEFAULT_PALETTE
    } else {
        &found.baseline
    };
    let baseline = laid_over;
    let added = found.added.len();
    let mut lines = vec![match added {
        0 => format!("{palette} adds no warnings to those of {baseline}."),
        _ => format!(
            "{palette} adds {added} warnings, where its colors fail the check. It is still used."
        ),
    }];
    if let Some(missing) = &found.missing {
        lines.push(format!(
            "It extends {missing}, which is missing, so {baseline} stands in for it."
        ));
    }
    lines.extend(found.added.iter().map(line));
    // What it keeps of its baseline's it didn't cause: a count, so that the list is what a person can mend.
    let kept = found.inherited.len();
    if kept > 0 {
        lines.push(format!(
            "It keeps {kept} warnings of {baseline}'s, not listed."
        ));
    }
    Some(lines.join("\n"))
}

/// What the settings want the screen to look like, with the system's scheme where they follow it.
fn wanted(settings: &Settings, system: Scheme) -> Wanted {
    Wanted {
        palette: settings.palette.as_str().to_owned(),
        space: settings.space.as_str().to_owned(),
        letters: settings.letters.as_str().to_owned(),
        scheme: match settings.scheme {
            Chosen::System => system,
            Chosen::Light => Scheme::Light,
            Chosen::Dark => Scheme::Dark,
        },
        text: settings.text_size.pixels(),
    }
}

/// The sets each setting offers, as the catalog lists them: each by its name, and where it isn't
/// shipped, whose it is and what is wrong with it. A set that can't be read is offered as a
/// palette, so that choosing it says why.
fn offered_sets(catalog: &Catalog) -> Offered {
    let mut offered = Offered::default();
    for set in catalog.list() {
        let mut said = Vec::new();
        match set.source {
            Whose::Shipped => {}
            Whose::System => said.push("the system's".to_owned()),
            Whose::Person => said.push("yours".to_owned()),
        }
        let is_refused = set.families == Families::NONE && !set.notices.is_empty();
        if is_refused {
            said.push("unreadable".to_owned());
        } else {
            // The warnings it adds to the set it extends, as its list and the look's notice count them: what it keeps
            // of that set's it didn't cause. What was wrong with reading it is apart.
            if set.added > 0 {
                said.push(format!("{} warnings", set.added));
            }
            match set.notices.len() {
                0 => {}
                1 => said.push("1 notice".to_owned()),
                count => said.push(format!("{count} notices")),
            }
        }
        let label = if set.name == DEFAULT {
            "Default".to_owned()
        } else if said.is_empty() {
            set.name.clone()
        } else {
            format!("{} ({})", set.name, said.join(", "))
        };
        let entry = (SetName::new(set.name.clone()), label);
        // The default's palette is the shipped one a person knows by its name, which is offered in its place, once.
        let is_default_palette = set.name == DEFAULT_PALETTE && set.source == Whose::Shipped;
        if (set.families.palette || is_refused) && set.name != DEFAULT {
            if is_default_palette {
                let label = format!("{DEFAULT_PALETTE} (default)");
                offered.palettes.insert(0, (entry.0.clone(), label));
            } else {
                offered.palettes.push(entry.clone());
            }
        }
        if set.families.palette && set.findings > 0 {
            offered.warned.push(entry.0.clone());
        }
        if set.families.space {
            offered.spaces.push(entry.clone());
        }
        if set.families.letters {
            offered.letters.push(entry);
        }
    }
    offered
}

impl<F: Feed> Screen<F> {
    /// Makes the theme this frame is drawn with from the settings, and tells the state what the sets raised.
    fn restyle(&mut self, width: f32) {
        let wanted = wanted(self.feed.state().settings(), self.system);
        self.themes.choose(&wanted);
        self.theme = Theme::new(&self.themes.resolved(&wanted), wanted.text, width);
        let is_open = self.feed.state().dialog() == Some(&mikoshi_state::dialog::Dialog::Settings);
        let is_known = self
            .warnings
            .as_ref()
            .is_some_and(|(name, _)| *name == wanted.palette);
        if is_open && !is_known {
            let text = warnings(self.themes.catalog(), &wanted.palette);
            self.warnings = Some((wanted.palette.clone(), text));
        }
        // The window tells the state each Event the sets raised: by this choice, or by reading them again.
        for Event::Told(told) in self.themes.events() {
            let _ = self.feed.run(tell_of_look(told));
        }
    }
}
