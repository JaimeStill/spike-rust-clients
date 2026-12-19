//! The screen: its state, what changes it, and its layout.
use super::bench::{Job, Start};
use super::control::button;
use super::field::Field;
use super::regions::Regions;
use super::rows::{Click, Row, Rows};
use super::scope::Scope;
use super::theme::{self, Kind, colors};
use super::transcript::Transcript;
use crate::model::fixture::{ANSWER, DOCUMENTS, Document, Path, REFUSAL, STREAMING_STOP, document};
use crate::model::list::moved;
use crate::model::tree::{Item, Key, Tree};
use iced::advanced::widget::Widget as _;
use iced::keyboard::{self, key::Named};
use iced::widget::{column, container, markdown, row, space, text, text_editor, text_input};
use iced::{Center, Color, Element, Event, Fill, Subscription, Task, Theme, mouse};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// The room around the page.
pub const EDGE: f32 = 12.0;

/// What `look` can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Root open, answer complete.
    Main,
    /// `Context 1` open, its loading row held.
    TreeLoading,
    /// The last row selected.
    ListEnd,
    /// As `Main`, with the answer in front.
    Answer,
    /// The answer stopped inside the table.
    Streaming,
    /// The dialog open.
    Dialog,
    /// Nothing in any region.
    Empty,
    /// The refusal in each region.
    Error,
    /// The answer five times over, streamed.
    Live,
}

impl Screen {
    /// Every screen, by the name `LOOK_SCREEN` gives it.
    pub const ALL: [(&'static str, Self); 9] = [
        ("main", Self::Main),
        ("tree-loading", Self::TreeLoading),
        ("list-end", Self::ListEnd),
        ("answer", Self::Answer),
        ("streaming", Self::Streaming),
        ("dialog", Self::Dialog),
        ("empty", Self::Empty),
        ("error", Self::Error),
        ("live", Self::Live),
    ];

    /// The region in front when only one fits: the tree, the list, or the answer.
    fn region(self) -> usize {
        match self {
            Self::Main | Self::TreeLoading => 0,
            Self::ListEnd | Self::Empty | Self::Error => 1,
            Self::Answer | Self::Streaming | Self::Dialog | Self::Live => 2,
        }
    }
}

/// One turn of the conversation.
pub enum Turn {
    /// What a person sent.
    Sent(String),
    /// An answer, whole or still arriving.
    Answer {
        /// Its Markdown.
        content: Box<markdown::Content>,
        /// Whether it is whole.
        done: bool,
    },
}

impl Turn {
    fn answer(text: &str, done: bool) -> Self {
        Self::Answer {
            content: Box::new(markdown::Content::parse(text)),
            done,
        }
    }
}

/// How the window opens.
#[derive(Debug, Clone, Copy)]
pub struct Setup {
    /// The screen.
    pub screen: Screen,
    /// Whether the theme is dark.
    pub dark: bool,
    /// Whether the caret holds still, so that a capture can settle.
    pub still: bool,
    /// What to time.
    pub job: Option<Job>,
    /// Copies of the answer that are there before `live` starts.
    pub copies: usize,
    /// Whether each copy is a turn of its own.
    pub split: bool,
    /// Stop the answer with this much still to come, until a button or key is let go, so that a
    /// capture can act in the middle.
    pub hold: Option<usize>,
}

impl Setup {
    /// A screen in light, as a person would open it.
    pub fn new(screen: Screen) -> Self {
        Self {
            screen,
            dark: false,
            still: true,
            job: None,
            copies: 0,
            split: false,
            hold: None,
        }
    }
}

/// The sample's state.
pub struct App {
    setup: Setup,
    theme: Theme,
    region: usize,
    /// The tree.
    pub tree: Tree,
    /// The selected document.
    pub selected: Option<usize>,
    /// The conversation.
    pub turns: Vec<Turn>,
    arriving: String,
    /// What is being written.
    pub draft: text_editor::Content,
    /// Whether the dialog is open.
    pub open: bool,
    /// The name in the dialog.
    pub name: String,
    /// The last thing that happened, as it was printed.
    pub last: String,
    frames: Rc<Cell<u64>>,
    start: Option<Start>,
}

/// What happened.
#[derive(Debug, Clone)]
pub enum Message {
    /// A key in the tree, and how many rows make a page.
    TreeKey(Key, usize),
    /// A click in the tree.
    TreeClick(Click),
    /// A context's children arrived.
    Loaded(Path),
    /// A key in the list, and how many rows make a page.
    ListKey(Key, usize),
    /// A click in the list.
    ListClick(Click),
    /// More of the answer is due.
    Tick,
    /// A held answer goes on.
    Resume,
    /// Edited the message.
    Edit(text_editor::Action),
    /// Pressed Enter in the message, or Send.
    Send,
    /// Pressed "New context".
    Open,
    /// Pressed Cancel, or Escape.
    Close,
    /// Pressed Create, or Enter in the name.
    Create,
    /// Typed in the name.
    Name(String),
    /// Followed a link.
    Link(markdown::Uri),
    /// Switched the theme.
    Theme,
    /// Chose a region, in a narrow window.
    Region(usize),
    /// Learned the graphics adapter's name.
    #[cfg(feature = "measure")]
    Adapter(String),
    /// Started timing.
    Busy,
    /// Finished what is timed.
    Done,
}

impl App {
    /// Opens the window's content.
    pub fn new(setup: Setup) -> (Self, Task<Message>) {
        let screen = setup.screen;
        let mut app = Self {
            theme: theme::theme(setup.dark),
            region: screen.region(),
            tree: Tree::default(),
            selected: (screen == Screen::ListEnd).then_some(DOCUMENTS - 1),
            turns: Vec::new(),
            arriving: String::new(),
            draft: text_editor::Content::new(),
            open: screen == Screen::Dialog,
            name: String::new(),
            last: String::new(),
            frames: Rc::new(Cell::new(0)),
            start: None,
            setup,
        };
        let before = format!("{ANSWER}\n");
        if setup.split {
            for _ in 0..setup.copies {
                app.turns.push(Turn::answer(ANSWER, true));
            }
        } else if setup.copies > 0 {
            app.turns
                .push(Turn::answer(&before.repeat(setup.copies), false));
        }
        match screen {
            Screen::Empty | Screen::Error => {}
            Screen::Streaming => {
                let part: String = ANSWER.chars().take(STREAMING_STOP).collect();
                app.turns.push(Turn::answer(&part, false));
            }
            Screen::Live => app.arriving = before.repeat(5),
            _ => app.turns.push(Turn::answer(ANSWER, true)),
        }
        if screen == Screen::TreeLoading {
            app.tree.toggle(&vec![1]);
        }
        let start = setup.job.map_or_else(Task::none, |_| {
            Task::perform(wait(Duration::from_millis(1500)), |()| Message::Busy)
        });
        #[cfg(feature = "measure")]
        let start = Task::batch([
            start,
            iced::system::information().map(|of| Message::Adapter(of.graphics_adapter)),
        ]);
        (app, start)
    }

    /// The theme in use.
    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    /// Whether more of the answer is due.
    pub fn is_streaming(&self) -> bool {
        !self.arriving.is_empty()
            && (self.setup.job.is_none() || self.start.is_some())
            && !self.is_held()
    }

    fn is_held(&self) -> bool {
        let left = self.arriving.len();
        left > 0 && self.setup.hold.is_some_and(|hold| left <= hold)
    }

    /// Asks for more of the answer while it arrives.
    pub fn subscription(&self) -> Subscription<Message> {
        if self.is_streaming() {
            iced::time::every(Duration::from_millis(16)).map(|_| Message::Tick)
        } else if self.is_held() {
            iced::event::listen_with(|event, _, _| match event {
                Event::Mouse(mouse::Event::ButtonReleased(_))
                | Event::Keyboard(keyboard::Event::KeyReleased { .. }) => Some(Message::Resume),
                _ => None,
            })
        } else {
            Subscription::none()
        }
    }

    #[expect(
        clippy::print_stdout,
        reason = "the sample's outcomes go to standard output"
    )]
    fn report(&mut self, what: String) {
        println!("{what}");
        self.last = what;
    }

    /// Applies what happened.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TreeKey(key, page) => {
                if !self.is_bare() {
                    let opened = self.tree.press(key, page);
                    return self.load(opened);
                }
            }
            Message::TreeClick(click) => {
                if !self.is_bare() {
                    self.tree.select(click.row);
                    if click.on_mark {
                        let opened = self.tree.press(Key::Enter, 1);
                        return self.load(opened);
                    }
                }
            }
            Message::Loaded(path) => self.tree.loaded(path),
            Message::ListKey(Key::Move(key), page) => {
                self.selected = moved(self.selected, key, self.documents(), page);
            }
            Message::ListKey(..) => {}
            Message::ListClick(click) => self.selected = Some(click.row),
            Message::Tick => self.take_in(),
            Message::Resume => self.setup.hold = None,
            Message::Edit(action) => self.draft.perform(action),
            Message::Send => {
                let text = self.draft.text().trim().to_owned();
                if !text.is_empty() {
                    self.draft = text_editor::Content::new();
                    self.report(format!("sent: {text:?}"));
                    self.turns.push(Turn::Sent(text));
                    if self.arriving.is_empty() {
                        self.arriving = ANSWER.to_owned();
                        self.turns.push(Turn::answer("", false));
                    }
                }
            }
            Message::Open => {
                self.open = true;
                self.name.clear();
            }
            Message::Close => {
                if std::mem::take(&mut self.open) {
                    self.report("dialog: cancelled".into());
                }
            }
            Message::Create => {
                let name = self.name.trim().to_owned();
                if self.open && !name.is_empty() {
                    self.open = false;
                    self.report(format!("dialog: created {name:?}"));
                }
            }
            Message::Name(name) => self.name = name,
            Message::Link(uri) => self.report(uri),
            Message::Theme => {
                self.setup.dark = !self.setup.dark;
                self.theme = theme::theme(self.setup.dark);
            }
            Message::Region(region) => self.region = region,
            #[cfg(feature = "measure")]
            Message::Adapter(name) => self.report(format!("adapter: {name}")),
            Message::Busy => self.start = Some(Start::new(self.frames.get())),
            Message::Done => {
                if let Some(start) = self.start.take() {
                    start.finish(self.frames.get());
                }
            }
        }
        Task::none()
    }

    fn load(&self, opened: Option<Path>) -> Task<Message> {
        match opened {
            Some(path) if self.setup.screen != Screen::TreeLoading => {
                Task::perform(wait(Duration::from_millis(300)), move |()| {
                    Message::Loaded(path.clone())
                })
            }
            _ => Task::none(),
        }
    }

    /// Takes in the next twelve characters.
    fn take_in(&mut self) {
        let cut = self.arriving.char_indices().nth(12);
        let rest = self
            .arriving
            .split_off(cut.map_or(self.arriving.len(), |(at, _)| at));
        let part = std::mem::replace(&mut self.arriving, rest);
        let whole = self.arriving.is_empty();
        let growing = self
            .turns
            .iter_mut()
            .rev()
            .find(|turn| matches!(turn, Turn::Answer { done: false, .. }));
        if let Some(Turn::Answer { content, done }) = growing {
            content.push_str(&part);
            *done = whole;
        } else {
            self.turns.push(Turn::answer(&part, whole));
        }
        if whole && let Some(start) = self.start.take() {
            start.finish(self.frames.get());
        }
    }

    fn is_bare(&self) -> bool {
        self.setup.screen == Screen::Empty
    }

    fn documents(&self) -> usize {
        if self.is_bare() { 0 } else { DOCUMENTS }
    }

    /// Draws everything.
    pub fn view(&self) -> Element<'_, Message> {
        let other = if self.setup.dark { "Light" } else { "Dark" };
        let header = row![
            text("Mikoshi").size(18),
            space::horizontal(),
            button("theme", other, Kind::Plain, Message::Theme),
            button("open", "New context", Kind::Primary, Message::Open),
        ]
        .spacing(10)
        .align_y(Center);

        let names = ["Contexts", "Documents", "Answer"];
        let bar = row(names.into_iter().enumerate().map(|(i, name)| {
            let kind = if i == self.region {
                Kind::Primary
            } else {
                Kind::Plain
            };
            button(format!("region-{i}"), name, kind, Message::Region(i))._boxed()
        }))
        .spacing(8);

        let regions = Regions::new(
            [
                bar._boxed(),
                region(names[0], self.tree_view()),
                region(names[1], self.list_view()),
                region(names[2], self.answer_view()),
            ],
            self.region,
        );
        let page = column![header, regions].spacing(12).padding(EDGE);
        let scope = Scope::new(page, self.frames.clone());
        if !self.open {
            return scope._boxed();
        }
        let name = text_input("", &self.name)
            .id("name")
            .on_input(Message::Name)
            .on_submit(Message::Create)
            .style(theme::input)
            .padding(8);
        let dialog = container(
            column![
                text("New context").size(20),
                text("Name").size(14),
                Field::new(name, self.setup.still),
                row![
                    space::horizontal(),
                    button("cancel", "Cancel", Kind::Plain, Message::Close),
                    button("create", "Create", Kind::Primary, Message::Create),
                ]
                .spacing(10),
            ]
            .spacing(12),
        )
        .width(iced::Length::Fill.max(420))
        .padding(20)
        .style(theme::panel);
        scope.dialog(dialog, Message::Close)._boxed()
    }

    fn tree_view(&self) -> Element<'_, Message> {
        if self.setup.screen == Screen::Error {
            return refusal();
        }
        let mut rows = self.tree.rows();
        if self.is_bare() {
            rows.truncate(1);
            rows[0].open = None;
        }
        Rows::new(
            "tree",
            rows.len(),
            self.tree.selected(),
            move |i| {
                let row = &rows[i];
                Row {
                    indent: row.depth as f32 * 14.0,
                    open: row.open,
                    name: row.name.clone(),
                    columns: Vec::new(),
                    quiet: matches!(row.item, Item::Loading(_)),
                }
            },
            Message::TreeClick,
            Message::TreeKey,
        )
        ._boxed()
    }

    fn list_view(&self) -> Element<'_, Message> {
        match self.setup.screen {
            Screen::Error => return refusal(),
            Screen::Empty => return note("No documents here yet."),
            _ => {}
        }
        let drive = self.setup.job == Some(Job::Scroll) && self.start.is_some();
        Rows::new(
            "list",
            DOCUMENTS,
            self.selected,
            |i| {
                let Document { name, size, status } = document(i);
                Row {
                    indent: -18.0,
                    open: None,
                    name,
                    columns: vec![(size, 66.0), (status.into(), 62.0)],
                    quiet: false,
                }
            },
            Message::ListClick,
            Message::ListKey,
        )
        .drive(drive.then_some(300.0), Message::Done)
        ._boxed()
    }

    fn answer_view(&self) -> Element<'_, Message> {
        let answer = if self.setup.screen == Screen::Error {
            refusal()
        } else if self.turns.is_empty() && self.arriving.is_empty() {
            note("No answer yet. Ask a question below.")
        } else {
            Transcript::new("answer", &self.turns, &self.theme)._boxed()
        };
        let draft = text_editor(&self.draft)
            .id("message")
            .on_action(Message::Edit)
            .key_binding(|press| {
                // Iced asks about every key press, also while something else has focus.
                let enter = press.key == keyboard::Key::Named(Named::Enter);
                if press.is_focused && enter && press.modifiers.is_empty() {
                    Some(text_editor::Binding::Custom(Message::Send))
                } else {
                    text_editor::Binding::from_key_press(press)
                }
            })
            .style(theme::editor)
            .padding(8)
            .height(76);
        column![
            container(answer).height(Fill),
            text("Message").size(13),
            row![
                Field::new(draft, self.setup.still),
                button("send", "Send", Kind::Primary, Message::Send),
            ]
            .spacing(10)
            .align_y(Center),
        ]
        .spacing(8)
        ._boxed()
    }
}

async fn wait(time: Duration) {
    tokio::time::sleep(time).await;
}

/// A region under its name.
fn region<'a>(name: &'a str, content: Element<'a, Message>) -> Element<'a, Message> {
    column![
        text(name)
            .size(13)
            .style(|theme| colored(colors(theme).muted)),
        container(content).height(Fill).width(Fill),
    ]
    .spacing(6)
    ._boxed()
}

fn note(words: &str) -> Element<'_, Message> {
    container(
        text(words)
            .size(14)
            .style(|theme| colored(colors(theme).muted)),
    )
    .padding(10)
    ._boxed()
}

fn refusal() -> Element<'static, Message> {
    container(
        text(REFUSAL)
            .size(14)
            .style(|theme| colored(colors(theme).danger)),
    )
    .padding(10)
    ._boxed()
}

fn colored(color: Color) -> text::Style {
    text::Style {
        color: Some(color),
        ..text::Style::default()
    }
}
