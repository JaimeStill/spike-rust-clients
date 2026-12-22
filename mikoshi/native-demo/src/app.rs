//! The window: a bar, the conversation, and a field for the next message.

use crate::bench::{Bench, Measure};
use crate::contexts::{Service, Stock, name_of};
use mikoshi_screens::tree::Contexts;
use mikoshi_state::focus::{Focus, InPane, Offer};
use mikoshi_state::location::Location;
use mikoshi_state::state::{Event as Happened, Start, State};
use mikoshi_state::tree::{RowKey, TreeId};
use native_catalog::{Themes, Wanted};
use native_components::tokens::Scheme;
use native_components::{
    Grip, Kind, LinkKey, Names, Theme, Transcript, Tree, button, button_size, flow,
};
use native_markdown::{self as markdown, Speaker};
use native_toolkit::accesskit::Role as Access;
use native_toolkit::router::{Key, Modifiers, Press, Role};
use native_toolkit::{
    Backend, Control, Effect, Event, Field, Input, Many as _, Page, Point, Rect, Style, Ui,
};

pub const ANSWER: &str = include_str!("../../../bakeoff/fixture/answer.md");
const REFUSAL: &str = "You can't ask about this context: it needs the access level \"Confidential\", and yours is \"Internal\".";
pub const QUESTION: &str = "How long must we keep shipment records?\n\nCompare the carrier, warehouse, and customs agreements, and say when the period starts in\neach.";
pub const LONG: &str = "# Retention-of-shipment-records-for-every-carrier-warehouse-and-customs-agreement-in-the-archive\n\nSee `an_identifier_that_goes_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on` and [a-link-with-no-place-to-break-it-that-is-longer-than-a-phone-is-wide-and-then-some-more](mikoshi://documents/7).\n\n| A column with a long name | Another | https://example.com/a/very/long/path/without/spaces |\n|:--|:-:|--:|\n| one | two words | 3 |\n\n> A quote\n>\n> - with a list\n> - and `code`\n\n![A drawing of the warehouse](drawing.png)\n\n东京的仓库协议。 Ångström, e\u{301}tude.";

/// How much of an answer arrives at once, and how often.
pub const PIECE: usize = 12;
const PAUSE: f64 = 0.016;
/// Where the streaming screen stops, inside the table.
const STOPPED: usize = 598;

/// What to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The fixture's answer.
    Answer,
    /// It, stopped half way.
    Streaming,
    /// It five times over, as it arrives.
    Live,
    /// Two questions, an answer with long words, and a refusal.
    Chat,
    /// Nothing yet.
    Empty,
    /// A refusal.
    Error,
    /// The answer, beside the tree of contexts.
    Contexts(Stock),
}

/// What a run starts with.
pub struct Options {
    pub screen: Screen,
    pub dark: bool,
    /// The set whose colors are used.
    pub palette: String,
    /// Whether the caret stays lit, so that the picture comes to rest.
    pub still: bool,
    pub copies: usize,
    pub split: bool,
    pub distinct: bool,
    pub hold: Option<usize>,
    pub measure: Option<Measure>,
}

/// What there is to use, and the regions it's in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Title,
    Smaller,
    Larger,
    Dark,
    Side,
    Contexts,
    Row(RowKey),
    Answer,
    Conversation,
    Link(LinkKey),
    /// What selects by touch.
    Grip(Grip),
    /// What shows where there are no messages.
    Nothing,
    Message,
    Send,
}

/// What a person can do here.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Something in the conversation.
    Conversation(markdown::Command),
    /// Something with the contexts, or why it can't be done now.
    Mikoshi(Offer),
    /// Change from light to dark, or back.
    SwitchTheme,
    /// Make the text larger by this much.
    Enlarge(f32),
    /// The message being written says this now.
    Write(String),
    /// The focus has landed on a control: a row becomes the tree's current one, and the message leaves no text
    /// selected elsewhere.
    Focused(Id),
    /// Send the draft.
    Send,
    Quit,
}

/// An answer as it arrives.
pub struct Stream {
    message: usize,
    letters: Vec<char>,
    sent: usize,
    started: Option<f64>,
    hold: Option<usize>,
}

/// The contexts beside the conversation.
pub struct Side {
    pub state: State,
    service: Service,
    tree: Tree<Id>,
}

pub struct App {
    /// What the last frame was drawn with.
    pub theme: Theme,
    themes: Themes,
    /// The look its buttons choose: the default sets, light or dark, and a text size.
    pub look: Wanted,
    pub transcript: Transcript<Id>,
    pub stream: Option<Stream>,
    pub side: Option<Side>,
    draft: String,
    bench: Option<Bench>,
    wanted: Option<Id>,
}

impl App {
    pub fn new(options: Options, mut themes: Themes, adapter: &str) -> Self {
        let look = Wanted {
            palette: options.palette.clone(),
            space: "default".to_owned(),
            letters: "default".to_owned(),
            scheme: if options.dark {
                Scheme::Dark
            } else {
                Scheme::Light
            },
            text: Theme::TEXT,
        };
        themes.choose(&look);
        let theme = Theme::new(&themes.resolved(&look), look.text, 1280.0);
        let names = Names {
            whole: Id::Conversation,
            link: Id::Link,
            touch: Id::Grip,
            read: |id| match id {
                Id::Link(link) => Some(*link),
                _ => None,
            },
        };
        let mut transcript = Transcript::new("conversation", names);
        let mut message = None;
        for copy in 0..options.copies {
            if options.split || message.is_none() {
                message = Some(transcript.add(Speaker::Answer));
            }
            let text = if options.distinct {
                numbered(copy)
            } else {
                ANSWER.trim_end().to_owned() + "\n\n"
            };
            if let Some(message) = message {
                transcript.push(message, &text);
            }
        }
        let shown = if options.split { None } else { message };
        let mut answer = |text: &str| {
            let message = shown.unwrap_or_else(|| transcript.add(Speaker::Answer));
            transcript.push(message, text);
            message
        };
        let mut stream = None;
        match options.screen {
            Screen::Answer | Screen::Contexts(_) => {
                answer(ANSWER);
            }
            Screen::Streaming => {
                let text: String = ANSWER.chars().take(STOPPED).collect();
                answer(&text);
            }
            Screen::Live => {
                stream = Some(Stream {
                    message: answer(""),
                    letters: [ANSWER.trim_end(); 5].join("\n\n").chars().collect(),
                    sent: 0,
                    started: None,
                    hold: options.hold,
                });
            }
            Screen::Chat => {
                for (speaker, text) in [
                    (Speaker::Person, QUESTION),
                    (Speaker::Answer, LONG),
                    (Speaker::Person, "And *this* context?"),
                    (Speaker::Refusal, REFUSAL),
                ] {
                    let message = transcript.add(speaker);
                    transcript.push(message, text);
                }
            }
            Screen::Empty => {}
            Screen::Error => {
                let message = transcript.add(Speaker::Refusal);
                transcript.push(message, REFUSAL);
            }
        }
        let side = match options.screen {
            Screen::Contexts(stock) => Some(Side::new(stock)),
            _ => None,
        };
        Self {
            side,
            theme,
            themes,
            look,
            transcript,
            stream,
            draft: String::new(),
            bench: options.measure.map(|measure| Bench::new(measure, adapter)),
            wanted: Some(Id::Message),
        }
    }

    /// Starts another live answer, for as long as a bench needs one.
    pub fn stream_on(&mut self) {
        if let Some(stream) = self.stream.as_mut().filter(|stream| stream.done()) {
            stream.sent = 0;
            stream.started = None;
            self.transcript.push(stream.message, "\n\n");
        }
    }

    /// How many rows the tree has, for a bench.
    pub fn rows_in_tree(&self) -> usize {
        let rows = self.side.as_ref().and_then(|side| side_rows(&side.state));
        rows.map_or(0, |rows| rows.count())
    }

    /// Does what a key means on the tree's row with the focus, for a bench.
    pub fn press_in_tree(&mut self, key: Key, backend: &mut dyn Backend) {
        let rows = self.side.as_ref().and_then(|side| side_rows(&side.state));
        if let Some(command) = rows.and_then(|rows| rows.press(key)) {
            native_toolkit::App::run(self, command, backend);
        }
    }

    /// Holds the live answer back.
    pub fn rest(&mut self) {
        if let Some(stream) = &mut self.stream {
            stream.started = None;
        }
    }

    fn arrive(&mut self, input: &Input, backend: &mut dyn Backend) {
        let Some(stream) = &mut self.stream else {
            return;
        };
        let lets_go = |event: &Event| match event {
            Event::Key(_) | Event::Tab { .. } | Event::Up(_) => true,
            Event::Moved(_) => input.held,
            _ => false,
        };
        if input.events.iter().any(lets_go) {
            stream.hold = None;
        }
        let more = stream.take(input.time);
        if !more.is_empty() {
            self.transcript.push(stream.message, &more);
        }
        if !stream.done() {
            backend.wake();
        }
    }

    fn control(&self, id: Id) -> Control<Command> {
        match id {
            Id::Title => Control::inert("Mikoshi", Access::Heading),
            Id::Smaller => Control::button("Smaller", Command::Enlarge(-1.0)),
            Id::Larger => Control::button("Larger", Command::Enlarge(1.0)),
            Id::Dark => {
                let name = if self.theme.dark { "Light" } else { "Dark" };
                Control::button(name, Command::SwitchTheme)
            }
            Id::Answer => Control::inert("Answer", Access::Region),
            Id::Nothing => Control::inert("No messages yet", Access::Label),
            Id::Message => Control::new(
                "Message",
                Role::Area {
                    submit: Command::Send,
                    urgent: Command::Send,
                },
            ),
            Id::Send => Control::button("Send", Command::Send),
            Id::Side => Control::inert("Contexts", Access::Navigation),
            Id::Contexts | Id::Row(_) | Id::Conversation | Id::Link(_) | Id::Grip(_) => {
                Control::inert("", Access::Unknown)
            }
        }
    }

    /// Shows the header, and returns its bottom.
    fn header(&self, ui: &mut Ui<'_, Id>, rect: Rect) -> f32 {
        let theme = self.theme.clone();
        let title = theme.heading(theme.size.l, theme.ink);
        let title = ui.words("Mikoshi", title);
        let ids = [Id::Smaller, Id::Larger, Id::Dark];
        let mut sizes = vec![(title.width, title.height)];
        sizes.extend(ids.map(|id| button_size(ui, &theme, &id)));
        let gap = theme.space.xs2;
        let (places, bottom) = flow(rect, (gap, gap), sizes);
        ui.backend.text(places[0].corner(), &title, None);
        for (index, id) in ids.iter().enumerate() {
            let place = places[index + 1];
            // Each row ends at the right.
            let row = places
                .iter()
                .filter(|it| (it.center().y - place.center().y).abs() < 1.0);
            let end = row.map(|it| it.right).fold(place.right, f32::max);
            let at = |_, _| place.corner().moved(rect.right - end, 0.0);
            button(ui, &theme, Kind::Plain, id, at);
        }
        bottom
    }

    fn composer(&mut self, ui: &mut Ui<'_, Id>, rect: Rect) {
        let theme = self.theme.clone();
        let label = Style {
            color: theme.ink,
            ..theme.notes()
        };
        let label = ui.words("Message", label);
        ui.backend.text(rect.corner(), &label, None);
        let row = rect.top + label.height + theme.space.xs3;
        let split = rect.right - theme.em(72.0 / 15.0);
        let field = Rect::new(rect.left, row, split, rect.bottom);
        let (width, edge) = if ui.focus() == Some(&Id::Message) {
            (theme.width.thick, theme.primary.ink)
        } else {
            (theme.width.thin, theme.outline)
        };
        ui.backend.edge(field, theme.radius.m, width, edge);
        let field = Field {
            name: "Message",
            text: &mut self.draft.clone(),
            rect: field,
            style: theme.words(theme.ink),
            marks: (theme.primary.tint, theme.primary.ink),
            lines: true,
        };
        ui.edit(&Id::Message, field);
        let middle = f32::midpoint(row, rect.bottom);
        let place = |width: f32, height: f32| Point::new(rect.right - width, middle - height / 2.0);
        button(ui, &theme, Kind::Primary, &Id::Send, place);
    }
}

impl native_toolkit::App for App {
    type Id = Id;
    type Command = Command;

    fn begin(&mut self, input: &Input, backend: &mut dyn Backend) {
        if let Some(mut bench) = self.bench.take() {
            bench.frame(self, input, backend);
            self.bench = Some(bench);
        }
        self.arrive(input, backend);
    }

    fn page(&self) -> Page<'_, Id, Command> {
        let mut page = Page::default();
        for id in [Id::Title, Id::Smaller, Id::Larger, Id::Dark] {
            page.add(id, self.control(id));
        }
        if let Some(side) = &self.side
            && let Some(rows) = side_rows(&side.state)
        {
            page.open(Id::Side, self.control(Id::Side), Vec::new());
            side.tree
                .declare(&mut page, (Id::Contexts, "Contexts"), rows);
            page.close();
        }
        page.open(Id::Answer, self.control(Id::Answer), Vec::new());
        self.transcript.declare(&mut page, Command::Conversation);
        if self.transcript.conversation().messages().is_empty() {
            page.add(Id::Nothing, self.control(Id::Nothing));
        }
        page.close();
        for id in [Id::Message, Id::Send] {
            page.add(id, self.control(id));
        }
        let control = Modifiers {
            control: true,
            ..Modifiers::NONE
        };
        let quit = Press {
            modifiers: control,
            ..Key::Char('q').into()
        };
        page.hear(quit, Command::Quit);
        page.write = Some(|_, text| Some(Command::Write(text)));
        page.on_focus = Some(|id| match id {
            Id::Row(_) | Id::Message => Some(Command::Focused(*id)),
            _ => None,
        });
        page.fallback = Some(Box::new(|id| match id {
            // A row that is gone gives the focus to the tree's current one.
            Id::Row(_) => vec![Id::Contexts],
            _ => Vec::new(),
        }));
        page
    }

    /// The one place where anything is done.
    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        match command {
            Command::Conversation(command) => {
                let left = self.transcript.run(command, backend);
                if let Some(markdown::Command::Open(target)) = left {
                    println!("opened {target}");
                }
            }
            Command::Mikoshi(offer) => {
                if let Some(side) = &mut self.side {
                    side.run(offer);
                }
            }
            Command::SwitchTheme => {
                self.look.scheme = if self.look.scheme == Scheme::Dark {
                    Scheme::Light
                } else {
                    Scheme::Dark
                };
            }
            Command::Enlarge(by) => {
                self.look.text = (self.look.text + by).clamp(Theme::SMALLEST, Theme::LARGEST);
            }
            Command::Write(text) => self.draft = text,
            Command::Focused(Id::Row(key)) => {
                if let Some(side) = &mut self.side {
                    side.run(Ok(mikoshi_state::command::Command::GoToRow(
                        TreeId::Side,
                        key,
                    )));
                }
            }
            Command::Focused(Id::Message) => self.transcript.deselect(),
            Command::Focused(_) => {}
            Command::Send if self.draft.trim().is_empty() => {}
            Command::Send => println!("sent {:?}", std::mem::take(&mut self.draft)),
            Command::Quit => backend.close(),
        }
        backend.wake();
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        let mut events: Vec<_> = self.wanted.take().map(Effect::Focus).into_iter().collect();
        events.extend(self.side.as_mut().map(Side::events).unwrap_or_default());
        events
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let whole = ui.window();
        self.themes.choose(&self.look);
        self.theme = Theme::new(
            &self.themes.resolved(&self.look),
            self.look.text,
            whole.width(),
        );
        let theme = self.theme.clone();
        ui.backend.fill(whole, 0.0, theme.bg.base);
        let inside = whole.inset(theme.space.xs, theme.space.xs2);
        let header = self.header(ui, inside) + theme.space.xs2;
        let composer = (whole.bottom - theme.em(100.0 / 15.0)).max(header);
        let mut answer = Rect::new(whole.left, header, whole.right, composer);
        if let Some(side) = &mut self.side {
            let pane = cut_side(&theme, &mut answer);
            side.show(ui, &theme, pane);
            // The line between the two.
            let line = if pane.top == answer.top {
                Rect::new(pane.right - 1.0, pane.top, pane.right, pane.bottom)
            } else {
                Rect::new(pane.left, pane.bottom - 1.0, pane.right, pane.bottom)
            };
            ui.backend.fill(line, 0.0, theme.rule);
        }
        self.transcript.show(ui, &theme, answer);
        if self.transcript.conversation().messages().is_empty() {
            let words = ui.words("No messages yet", theme.words(theme.muted));
            let at = answer
                .center()
                .moved(-words.width / 2.0, -words.height / 2.0);
            ui.backend.text(at, &words, None);
        }
        self.composer(
            ui,
            Rect {
                top: composer + theme.space.xs2,
                ..inside
            },
        );
    }
}

impl Stream {
    pub fn done(&self) -> bool {
        self.sent >= self.letters.len()
    }

    fn take(&mut self, now: f64) -> String {
        let started = *self.started.get_or_insert(now);
        let due = ((now - started) / PAUSE) as usize * PIECE;
        let due = due.min(self.hold.unwrap_or(usize::MAX));
        let due = due.clamp(self.sent, self.letters.len().max(self.sent));
        if self.hold.is_some() {
            // It goes on from here, and not from where it would be by now.
            self.started = Some(now - (due / PIECE) as f64 * PAUSE);
        }
        let more = self.letters[self.sent..due].iter().collect();
        self.sent = due;
        more
    }
}

/// The answer, with a number in each block.
pub fn numbered(copy: usize) -> String {
    let mut text = ANSWER.trim_end().replace("the ", &format!("the {copy} "));
    for word in [
        "Contract",
        "Carrier",
        "Warehouse",
        "Customs",
        "SELECT",
        "FROM",
        "WHERE",
        "Retention",
        "What",
        "It ",
    ] {
        text = text.replace(word, &format!("{word}{copy} ").replace(" | ", "|"));
    }
    text + "\n\n"
}

impl Side {
    fn new(stock: Stock) -> Self {
        let location = match stock {
            Stock::Deep => name_of(220).map(Location::Context),
            _ => None,
        };
        let start = Start {
            location: location.unwrap_or(Location::HOME),
            ..Start::default()
        };
        let mut side = Self {
            state: State::new(start),
            service: Service::new(stock),
            tree: Tree::new("contexts"),
        };
        side.settle();
        side
    }

    fn settle(&mut self) {
        let service = &self.service;
        self.state.settle_with(|request| service.answer(request));
    }

    /// Takes the state's outbox. Of it, only where the focus is asked to go is the window's, and of that only a
    /// row of the tree, since the rest of the client isn't here: it tells nothing.
    fn events(&mut self) -> Vec<Effect<Id>> {
        let events = self.state.events().into_iter();
        let rows = events.filter_map(|event| match event {
            Happened::FocusRequested(Focus::Pane(InPane::Row(key))) => Some(Id::Row(key)),
            _ => None,
        });
        rows.map(Effect::Focus).collect()
    }

    fn run(&mut self, offer: Offer) {
        if let Err(refusal) = offer.and_then(|command| self.state.run(command)) {
            println!("refused: {refusal}");
        }
        self.settle();
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, pane: Rect) {
        let Some(rows) = side_rows(&self.state) else {
            return;
        };
        self.tree.show(ui, theme, pane, &rows);
    }
}

/// Takes the place of the side pane from the conversation's: beside it, or above where there is no room.
fn cut_side(theme: &Theme, answer: &mut Rect) -> Rect {
    let whole = *answer;
    let wide = theme.em(20.0);
    if whole.width() > 2.5 * wide {
        answer.left += wide;
        Rect {
            right: answer.left,
            ..whole
        }
    } else {
        answer.top += (whole.height() * 0.4).round();
        Rect {
            bottom: answer.top,
            ..whole
        }
    }
}

/// The rows of the side pane's tree.
pub fn side_rows(state: &State) -> Option<Contexts<'_, Id, Command>> {
    let key = |id: &Id| match id {
        Id::Row(key) => Some(*key),
        _ => None,
    };
    Contexts::new(state, (Id::Row, key), Command::Mikoshi)
}
