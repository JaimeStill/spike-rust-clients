//! A whole screen of the client, filled from `mikoshi-state`: the header, the contexts, a conversation, the
//! message to send, and what opens over them.
//!
//! Everything a person can use comes from the state: what there is and in which order, what each control says
//! and sends, what covers what, and where the focus goes. Here is only where it all stands.

use crate::app::{ANSWER, PIECE, QUESTION};
use crate::bench::{Bench, Measure};
use crate::contexts::{Contexts, Service, Stock};
use crate::session::{self, Talk};
use mikoshi_domain::chat::answer::Update;
use mikoshi_state::command::{Command as Asked, Field, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog, InFilter, InHeader, InPane, InView, Offer};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Listen, Source};
use mikoshi_state::settings::{Offered, Scheme as Chosen, SetName, Settings};
use mikoshi_state::state::{Start, State};
use mikoshi_state::view::View;
use native_components::tokens::{
    Catalog, DEFAULT, DEFAULT_PALETTE, Families, Scheme, Source as Whose,
};
use native_components::{
    Grip, Kind, LinkKey, Look, Names, Theme, Themes, Transcript, Tree, Wanted, button, button_size,
    check, check_size, choice, choice_height, field, field_height, flow,
};
use native_markdown::{self as markdown, Scroll};
use native_toolkit::accesskit::Role as Access;
use native_toolkit::router::{Key, Modifiers, Press, Role, Shortcut};
use native_toolkit::{
    Backend, Control, Input, Job, List, Many as _, Page, Point, Rect, Stop, Style, Ui,
};

/// How wide a window is at least that has room for the contexts beside the conversation.
const WIDE: f32 = 768.0;
/// How wide the contexts are, and a dialog at most, in em: layout, not tokens.
const PANE: f32 = 320.0 / 15.0;
const DIALOG: f32 = 560.0 / 15.0;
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
    /// A region, or what says something.
    Region(Region),
    /// A link in the conversation.
    Link(LinkKey),
    /// What selects by touch.
    Grip(Grip),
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
    /// The open dialog.
    Dialog,
    /// What the open dialog is about, and why it couldn't go ahead.
    Subject,
    /// Why the open dialog's last attempt failed.
    Trouble,
    /// Why the last thing that was asked for couldn't be done.
    Refusal,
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
}

/// What is open when it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Open {
    /// Nothing.
    #[default]
    Nothing,
    /// The side pane, as a drawer.
    Drawer,
    /// The dialog that makes a context.
    Dialog,
    /// The dialog, for a context that a filter fills.
    Query,
    /// The list of notices.
    Notices,
}

impl Default for Options {
    /// A wide, light window with nothing open.
    fn default() -> Self {
        Self {
            stock: Stock::Some,
            talk: Talk::default(),
            open: Open::default(),
            is_wide: true,
            dark: false,
            settings: Settings::default(),
            measure: None,
        }
    }
}

/// What it starts with.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub stock: Stock,
    pub talk: Talk,
    pub open: Open,
    pub is_wide: bool,
    /// Whether the system's scheme is dark.
    pub dark: bool,
    /// What the person chose before.
    pub settings: Settings,
    pub measure: Option<Measure>,
}

/// What the screen is filled from: made-up answers, given at once, or a service, through the app that owns the
/// state. The screen is the same over either.
#[expect(clippy::large_enum_variant, reason = "a window has one, made once")]
pub enum Feed {
    /// The made-up service, which answers what the state waits for at once.
    Fixture {
        /// Everything the screen shows.
        state: State,
        /// What answers it.
        service: Service,
    },
    /// A service, which answers in its own time and wakes the window when it has.
    Live(mikoshi_state::app::App),
}

impl Feed {
    fn state(&self) -> &State {
        match self {
            Self::Fixture { state, .. } => state,
            Self::Live(app) => app.state(),
        }
    }

    fn run(&mut self, command: Asked) -> Result<(), Refusal> {
        match self {
            Self::Fixture { state, .. } => state.run(command),
            Self::Live(app) => app.run(command),
        }
    }

    fn offer_sets(&mut self, offered: Offered) {
        match self {
            Self::Fixture { state, .. } => state.offer_sets(offered),
            Self::Live(app) => app.offer_sets(offered),
        }
    }

    fn tell_of_look(&mut self, told: Option<String>) {
        match self {
            Self::Fixture { state, .. } => state.tell_of_look(told),
            Self::Live(app) => app.tell_of_look(told),
        }
    }

    fn set_wide(&mut self, is_wide: bool) {
        match self {
            Self::Fixture { state, .. } => state.set_wide(is_wide),
            Self::Live(app) => app.set_wide(is_wide),
        }
    }

    fn focus_is(&mut self, at: Focus) {
        match self {
            Self::Fixture { state, .. } => state.focus_is(at),
            Self::Live(app) => app.focus_is(at),
        }
    }

    fn take_focus(&mut self) -> Option<Focus> {
        match self {
            Self::Fixture { state, .. } => state.take_focus(),
            Self::Live(app) => app.take_focus(),
        }
    }

    /// Takes in what has been answered.
    fn settle(&mut self) {
        match self {
            Self::Fixture { state, service } => {
                state.settle_with(|request| service.answer(request));
            }
            Self::Live(app) => {
                // What was done is said by what the screen shows; announcing it is the next concept's.
                _ = app.settle();
            }
        }
    }
}

/// The whole client screen: the header, the contexts, a conversation, the message to send, and what opens over
/// them, over a [`Feed`].
pub struct Client {
    feed: Feed,
    /// What the last frame was drawn with, made from the settings at its start.
    pub(crate) theme: Theme,
    themes: Themes,
    /// The system's scheme, which the setting `System` follows.
    system: Scheme,
    tree: Tree<Id>,
    pub(crate) transcript: Transcript<Id>,
    /// What the transcript shows.
    shown: Option<session::Shown>,
    body: Body,
    /// Why the last thing that was asked for couldn't be done, until something else is asked for.
    refusal: Option<String>,
    bench: Option<Bench>,
    /// What is still to come of a bench's answer.
    answer: std::vec::IntoIter<char>,
}

/// What of the open dialog scrolls, as one row.
struct Body {
    list: List<u8, ()>,
    height: f32,
}

const BODY: &str = "dialog";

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

fn name(focus: &Focus) -> Option<Id> {
    Some(match focus {
        Focus::Header(control) => Id::Header(*control),
        Focus::Pane(control) => Id::Pane(*control),
        Focus::View(control) => Id::View(control.clone()),
        Focus::Dialog(control) => Id::Dialog(*control),
        // There are none without a service that tells of something.
        Focus::Notices(_) | Focus::Elsewhere => return None,
    })
}

fn focus(id: &Id) -> Focus {
    match id {
        Id::Header(control) => Focus::Header(*control),
        Id::Pane(control) => Focus::Pane(*control),
        Id::View(control) => Focus::View(control.clone()),
        Id::Dialog(control) => Focus::Dialog(*control),
        Id::Region(_) | Id::Link(_) | Id::Grip(_) => Focus::Elsewhere,
    }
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

/// The contexts as the side pane's tree.
fn rows(state: &State) -> Option<Contexts<'_, Id, Command>> {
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

impl Client {
    pub(crate) fn new(options: Options, themes: Themes, adapter: &str) -> Self {
        let mut start = Start {
            location: session::location().unwrap_or(Location::HOME),
            is_wide: options.is_wide,
            ..Start::default()
        };
        start.left.settings = options.settings;
        let system = if options.dark {
            Scheme::Dark
        } else {
            Scheme::Light
        };
        let feed = Feed::Fixture {
            state: State::new(start),
            service: Service::talking(options.stock, options.talk),
        };
        let mut client = Self::with(feed, themes, system, adapter, options.measure);
        let opening: &[Asked] = match options.open {
            Open::Nothing => &[],
            Open::Drawer => &[Asked::ToggleContexts],
            Open::Dialog => &[Asked::Begin(Task::CreateContext)],
            Open::Query => &[
                Asked::Begin(Task::CreateContext),
                Asked::ChooseKind(mikoshi_state::command::Kind::Query),
            ],
            Open::Notices => &[Asked::ToggleNotices],
        };
        for command in opening {
            client.ask(command.clone());
        }
        client
    }

    /// The screen on a service, through `app`, which owns the state. `dark` is the system's scheme.
    pub fn live(app: mikoshi_state::app::App, themes: Themes, dark: bool, adapter: &str) -> Self {
        let system = if dark { Scheme::Dark } else { Scheme::Light };
        Self::with(Feed::Live(app), themes, system, adapter, None)
    }

    fn with(
        feed: Feed,
        themes: Themes,
        system: Scheme,
        adapter: &str,
        measure: Option<Measure>,
    ) -> Self {
        let (mut feed, mut themes) = (feed, themes);
        feed.offer_sets(offered_sets(themes.catalog()));
        let wanted_now = wanted(feed.state().settings(), system);
        themes.choose(&wanted_now);
        let theme = themes.theme(&wanted_now, 1280.0);
        for Look(told) in themes.events() {
            feed.tell_of_look(told);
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
            },
            refusal: None,
            answer: Vec::new().into_iter(),
            bench: measure.map(|measure| Bench::new(measure, adapter)),
        };
        client.settle();
        client
    }

    /// Everything the screen shows.
    pub fn state(&self) -> &State {
        self.feed.state()
    }

    /// The made-up state itself, for tests that set it as they need.
    #[cfg(test)]
    pub(crate) fn fixture(&mut self) -> &mut State {
        match &mut self.feed {
            Feed::Fixture { state, .. } => state,
            Feed::Live(_) => panic!("only a made-up screen is set by hand"),
        }
    }

    /// Gives back the app that owns the state, for its owner to shut down: `None` for a made-up one.
    pub fn into_app(self) -> Option<mikoshi_state::app::App> {
        match self.feed {
            Feed::Live(app) => Some(app),
            Feed::Fixture { .. } => None,
        }
    }

    /// Reads the sets again, as when a file is added to a folder of them, and offers what is there now.
    pub fn read_sets(&mut self) {
        self.themes.read_again();
        self.feed.offer_sets(offered_sets(self.themes.catalog()));
    }

    /// Runs `command` as a control asks for it, with what the client does around it.
    pub(crate) fn ask(&mut self, command: Asked) {
        if command == Asked::ShowSettings {
            // A set a person added since shows in the list.
            self.read_sets();
        }
        let refused = self.feed.run(command).err();
        self.refusal = refused.map(|refusal| refusal.to_string());
        self.settle();
    }

    /// Opens the dialog that makes a context, or closes it, for a bench. Returns whether it did.
    pub(crate) fn open_dialog(&mut self, opens: bool) -> bool {
        self.ask(if opens {
            Asked::Begin(Task::CreateContext)
        } else {
            Asked::Close
        });
        self.feed.state().dialog().is_some() == opens
    }

    /// The same of the drawer.
    pub(crate) fn open_drawer(&mut self, opens: bool) -> bool {
        if self.feed.state().has_drawer() && self.feed.state().shows_contexts() != opens {
            self.ask(Asked::ToggleContexts);
        }
        self.feed.state().has_drawer() && self.feed.state().shows_contexts() == opens
    }

    /// Scrolls the conversation, for a bench.
    pub(crate) fn scroll(&mut self, way: Scroll, backend: &mut dyn Backend) {
        self.transcript.run(markdown::Command::Scroll(way), backend);
    }

    /// Sends a message, and then takes a little of its answer each time, for a bench. Returns whether there is
    /// more to come.
    pub(crate) fn answer_on(&mut self) -> bool {
        let Feed::Fixture { .. } = self.feed else {
            return false;
        };
        let is_post = |it: &Listen| matches!(it.source, Source::Message(..));
        let post = self.feed.state().listens().into_iter().find(is_post);
        let Some(post) = post else {
            self.ask(Asked::Write(Field::Message, QUESTION.to_owned()));
            let send = self.feed.state().control(&Focus::View(InView::Send));
            let send = send.and_then(|it| it.role.click().cloned());
            if let Some(Ok(send)) = send {
                self.ask(send);
            }
            let post = self.feed.state().listens().into_iter().find(is_post);
            if let Some(post) = &post {
                self.hear(post, Heard::Started);
                if let Ok(message) = "00000000-0000-0000-0000-000000000061".parse() {
                    let text = QUESTION.to_owned();
                    let took = Update::Took {
                        agent: None,
                        message,
                        text,
                    };
                    self.hear(post, Heard::Update(took));
                }
            }
            let letters = [ANSWER.trim_end(); 5].join("\n\n");
            self.answer = letters.chars().collect::<Vec<_>>().into_iter();
            return post.is_some();
        };
        let delta: String = self.answer.by_ref().take(PIECE).collect();
        let is_over = delta.is_empty();
        let heard = Heard::Update(Update::Text { agent: None, delta });
        self.hear(&post, heard);
        session::follow(
            self.feed.state(),
            &mut self.shown,
            &mut self.transcript,
            blank,
        );
        !is_over
    }

    /// How many rows the tree has, for a bench.
    pub(crate) fn rows_in_tree(&self) -> usize {
        rows(self.feed.state()).map_or(0, |rows| rows.count())
    }

    /// Does what a key means on the tree's row with the focus, for a bench.
    pub(crate) fn press_in_tree(&mut self, key: Key, backend: &mut dyn Backend) {
        if let Some(command) = rows(self.feed.state()).and_then(|rows| rows.press(key)) {
            native_toolkit::App::run(self, command, backend);
        }
    }

    /// Gives the made-up state what a bench hears. A service's app hears its own.
    fn hear(&mut self, listen: &Listen, heard: Heard) {
        if let Feed::Fixture { state, .. } = &mut self.feed {
            state.hear(listen, heard);
        }
    }

    fn settle(&mut self) {
        self.feed.settle();
        session::follow(
            self.feed.state(),
            &mut self.shown,
            &mut self.transcript,
            blank,
        );
    }

    /// One of the state's controls as the toolkit has it.
    fn control(&self, at: &Focus) -> Option<Control<Command>> {
        let own = self.feed.state().control(at)?;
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
            ..Control::new(own.label, own.role.map(offered))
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
            Region::View => ("Session".to_owned(), Access::Main),
            Region::Conversation => ("Conversation".to_owned(), Access::Log),
            Region::Standing => (self.standing(), Access::Label),
            Region::Notices => ("No notices".to_owned(), Access::Region),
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
            Region::Refusal => (self.refusal.clone().unwrap_or_default(), Access::Alert),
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
            _ => "This screen shows only sessions.".to_owned(),
        }
    }

    /// Declares the conversation, and how it stands.
    fn talk<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        self.transcript.declare(page, Command::Conversation);
        page.add(Id::Region(Region::Standing), self.region(Region::Standing));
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

    /// The controls of a region that stand there now, in order, but for rows.
    fn ids(&self, is_it: impl Fn(&Id) -> bool) -> Vec<Id> {
        let order = self.feed.state().order().into_iter();
        let ids = order.filter_map(|focus| name(&focus));
        ids.filter(|id| !matches!(id, Id::Pane(InPane::Row(_))) && is_it(id))
            .collect()
    }
}

impl native_toolkit::App for Client {
    type Id = Id;
    type Command = Command;

    fn begin(&mut self, input: &Input, backend: &mut dyn Backend) {
        self.feed.set_wide(input.size.0 >= WIDE);
        if let Feed::Live(_) = self.feed {
            self.settle();
        }
        if let Some(mut bench) = self.bench.take() {
            bench.frame(self, input, backend);
            self.bench = Some(bench);
        }
    }

    fn page(&self) -> Page<'_, Id, Command> {
        let state = self.feed.state();
        let mut page = Page::default();
        let cover = |page: &mut Page<'_, Id, Command>, at: &Focus| {
            page.cover(state.covers(at).then(|| Refusal::Covered.to_string()));
        };
        let region = |id: &Id| match id {
            Id::Header(_) => Region::Header,
            Id::Pane(_) => Region::Pane,
            Id::View(_) => Region::View,
            _ => Region::Dialog,
        };
        let mut open = None;
        let mut has_talk = self.has_conversation();
        for at in state.order() {
            let Some(id) = name(&at) else {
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
                if open == Some(Region::Header) && state.shows_notices() {
                    page.add(Id::Region(Region::Notices), self.region(Region::Notices));
                }
                open = Some(around);
                page.open(Id::Region(around), self.region(around), Vec::new());
                if around == Region::Dialog {
                    page.scrolls(BODY);
                }
                if around == Region::View && !self.has_conversation() {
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
        page.hear(quit, Command::Quit);
        page.write = Some(|id, text| Some(asked(Asked::Write(field_of(id)?, text))));
        if self.refusal.is_some() {
            page.add(Id::Region(Region::Refusal), self.region(Region::Refusal));
        }
        let place = state.place(state.focus());
        page.leave = place.leave.map(offered);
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
                Err(refusal) => self.refusal = Some(refusal.to_string()),
            },
            Command::Conversation(command) => {
                let left = self.transcript.run(command, backend);
                if let Some(markdown::Command::Open(target)) = left {
                    println!("opened {target}");
                }
            }
            Command::Quit => backend.close(),
            Command::ReadSets => self.read_sets(),
        }
        backend.wake();
    }

    fn take_focus(&mut self) -> Option<Id> {
        self.feed.take_focus().as_ref().and_then(name)
    }

    fn focus_is(&mut self, id: &Id) {
        self.feed.focus_is(focus(id));
        if field_of(id).is_some() {
            // Text is selected there now, and nowhere else.
            self.transcript.deselect();
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let window = ui.window();
        self.restyle(window.width());
        let theme = self.theme;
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
impl Client {
    /// Shows the header, and returns its bottom.
    fn header(&mut self, ui: &mut Ui<'_, Id>, window: Rect) -> f32 {
        let theme = self.theme;
        let inside = window.inset(theme.space.xs, theme.space.xs2);
        let gap = theme.space.xs2;
        let title = Style {
            strong: true,
            ..Style::new(theme.size.l.round(), theme.ink)
        };
        let title = ui.words("Mikoshi", title);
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
        let theme = self.theme;
        ui.place(&Id::Region(Region::Pane), pane);
        let inside = pane.inset(theme.space.xs, theme.space.xs2);
        let ids = self.ids(|id| matches!(id, Id::Pane(_)));
        let bottom = self.put_all(ui, &ids, inside);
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
        let theme = self.theme;
        let inside = view.inset(12.0, 10.0);
        let has_conversation = self.has_conversation();
        let tools = self.ids(|id| matches!(id, Id::View(_)) && !(has_conversation && is_below(id)));
        let top = self.put_all(ui, &tools, inside) + 10.0;
        let standing = ui.control(&Id::Region(Region::Standing));
        let standing = standing.map(|it| it.name).unwrap_or_default();
        if !has_conversation {
            let words = ui.words(&standing, theme.words(theme.muted));
            let middle = Rect { top, ..inside }.center();
            let at = middle.moved(-words.width / 2.0, -words.height / 2.0);
            ui.backend.text(at, &words, None);
            return;
        }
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

    fn notices(&mut self, ui: &mut Ui<'_, Id>, window: Rect, top: f32) {
        let theme = self.theme;
        let wide = theme.em(PANE).min(window.width() - 24.0);
        let edge = theme.space.s;
        let told: Vec<String> = self
            .feed
            .state()
            .notices()
            .iter()
            .map(|(_, it)| it.text.clone())
            .collect();
        let (text, color) = if told.is_empty() {
            ("No notices".to_owned(), theme.muted)
        } else {
            (told.join("\n\n"), theme.ink)
        };
        let mut job = Job::new(&text, theme.words(color));
        job.width = wide - 2.0 * edge;
        let words = ui.backend.lay(job);
        let corner = Point::new(window.right - wide - theme.space.xs, top + theme.space.xs3);
        let sheet = Rect::sized(corner, wide, words.height + 2.0 * edge);
        self.sheet(ui, Region::Notices, sheet);
        ui.backend.text(corner.moved(edge, edge), &words, None);
    }

    /// Says at the bottom, over everything, why the last thing couldn't be done.
    fn refusal(&self, ui: &mut Ui<'_, Id>, window: Rect) {
        let Some(why) = ui.control(&Id::Region(Region::Refusal)) else {
            return;
        };
        let theme = self.theme;
        let (edge, most) = (theme.space.xs, window.width() - 24.0);
        let mut job = Job::new(why.name, theme.words(theme.danger.ink));
        job.width = most - 2.0 * edge;
        let words = ui.backend.lay(job);
        let (wide, high) = (words.width + 2.0 * edge, words.height + 2.0 * edge);
        let corner = Point::new(window.center().x - wide / 2.0, window.bottom - high - 12.0);
        let sheet = Rect::sized(corner, wide, high);
        self.sheet(ui, Region::Refusal, sheet);
        ui.backend.text(corner.moved(edge, edge), &words, None);
    }

    /// The ground of something that lies over the rest. A press on it is a press on nothing.
    fn sheet(&self, ui: &mut Ui<'_, Id>, region: Region, rect: Rect) {
        ui.place(&Id::Region(region), rect);
        let theme = &self.theme;
        ui.backend.fill(rect, theme.radius.m, theme.bg.raised);
        ui.backend
            .edge(rect, theme.radius.m, theme.width.thin, theme.outline);
    }

    fn dialog(&mut self, ui: &mut Ui<'_, Id>, window: Rect) {
        let theme = self.theme;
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
        self.sheet(ui, Region::Dialog, sheet);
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
        let focus = ids.iter().position(|id| ui.focus() == Some(id));
        let focus = focus.map(|index| (places[index].top, places[index].bottom + 2.0 * reach));
        let top = self.body.settle(ui, &theme, view, height, focus) + reach;
        let left = inside.left;
        ui.within(view, |ui| {
            if let Some(subject) = &subject {
                ui.backend.text(Point::new(left, top), subject, None);
            }
            for (id, place) in ids.iter().zip(&places) {
                self.put(ui, id, place.moved(left, top));
            }
            if let Some(trouble) = &trouble {
                let at = Point::new(left, top + trouble_at);
                ui.backend.text(at, trouble, None);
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
            Role::Check { .. } => check_size(ui, theme, id),
            Role::Choice { .. } => (width, choice_height(ui, theme, id, width)),
            Role::Field { .. } | Role::Area { .. } => (width, field_height(theme, 1, true)),
            Role::Inert => {
                let words = ui.words(&control.name, self.heading());
                (words.width.ceil(), words.height)
            }
            _ => button_size(ui, theme, id),
        }
    }

    fn heading(&self) -> Style {
        Style {
            strong: true,
            ..Style::new(self.theme.size.l.round(), self.theme.ink)
        }
    }

    /// Shows a control by what it is to a person.
    fn put(&mut self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        let theme = self.theme;
        let Some(control) = ui.control(id) else {
            return;
        };
        let at = |_, _| rect.corner();
        match control.role {
            Role::Button(()) => {
                let goes_on = matches!(id, Id::View(InView::Send) | Id::Dialog(InDialog::Confirm));
                let kind = if goes_on { Kind::Primary } else { Kind::Plain };
                button(ui, &theme, kind, id, at);
            }
            Role::Link(()) => drop(button(ui, &theme, Kind::Link, id, at)),
            Role::Check { .. } => check(ui, &theme, id, rect),
            Role::Choice { .. } => choice(ui, &theme, id, rect),
            Role::Field { .. } | Role::Area { .. } => self.edit(ui, id, rect),
            Role::Inert | Role::Row { .. } => {
                let style = self.heading();
                let mut job = Job::new(control.name, style);
                job.width = rect.width().ceil();
                let words = ui.backend.lay(job);
                ui.place(id, rect);
                ui.backend.text(rect.corner(), &words, None);
                if ui.is_marked(id) {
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

impl Body {
    /// Fits the body to its view, with a control that the focus has just gone to in it. Returns where its top is.
    fn settle(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        height: f32,
        focus: Option<(f32, f32)>,
    ) -> f32 {
        if self.height.to_bits() != height.to_bits() {
            self.height = height;
            let old = self.list.rows().len();
            self.list.replace(0..old, vec![(0, height, (0.0, 0.0))]);
        }
        let look = theme.look(view.width());
        let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| height;
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.scroll(ui, view);
        if let Some(part) = focus.filter(|_| ui.has_gone()) {
            self.list.reveal(ui.budget(), 0, &mut lay, |()| Some(part));
        }
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.top(0)
    }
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
    let mut offered = Offered {
        palettes: Vec::new(),
        spaces: Vec::new(),
        letters: Vec::new(),
    };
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
        } else if !set.notices.is_empty() || set.findings > 0 {
            let count = set.notices.len() + set.findings;
            said.push(format!("{count} warnings"));
        }
        let label = if set.name == DEFAULT {
            "Default".to_owned()
        } else if said.is_empty() {
            set.name.clone()
        } else {
            format!("{} ({})", set.name, said.join(", "))
        };
        let entry = (SetName::new(set.name.clone()), label);
        if set.families.palette || is_refused {
            // The default's palette is one of the shipped, which a person knows by its name.
            let palette = if set.name == DEFAULT {
                format!("Default ({})", title(DEFAULT_PALETTE))
            } else {
                entry.1.clone()
            };
            offered.palettes.push((entry.0.clone(), palette));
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

/// A set's name as a title: its first letter capital.
fn title(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// Where a person's sets and the system's are read from, from the lowest precedence up.
/// `DEMO_THEMES` names the person's folder in place of the data folder, for captures and tests.
pub(crate) fn folders() -> Vec<(Whose, std::path::PathBuf)> {
    let mut folders: Vec<_> = native_sdk::folders::system_data("mikoshi")
        .into_iter()
        .map(|it| (Whose::System, it.join("themes")))
        .collect();
    let person = std::env::var_os("DEMO_THEMES")
        .map(std::path::PathBuf::from)
        .or_else(|| native_sdk::folders::Folders::of("mikoshi").map(|it| it.data.join("themes")));
    folders.extend(person.map(|it| (Whose::Person, it)));
    folders
}

impl Client {
    /// Makes the theme this frame is drawn with from the settings, and tells the state what the sets raised.
    fn restyle(&mut self, width: f32) {
        let wanted = wanted(self.feed.state().settings(), self.system);
        self.themes.choose(&wanted);
        self.theme = self.themes.theme(&wanted, width);
        // The window tells the state each Event the sets raised: by this choice, or by reading them again.
        for Look(told) in self.themes.events() {
            self.feed.tell_of_look(told);
        }
    }
}

/// The shipped sets alone, for tests.
#[cfg(test)]
pub(crate) fn shipped() -> Themes {
    Themes::read(Vec::new()).unwrap_or_else(|notice| panic!("the shipped default: {notice}"))
}
