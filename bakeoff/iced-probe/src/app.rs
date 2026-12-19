//! The probe's page: controls, a text field, a Markdown answer, and a dialog.
use crate::control::button;
use crate::links::Viewer;
use crate::scope::Scope;
use iced::widget::{column, container, markdown, row, scrollable, text, text_input};
use iced::{Center, Element, Fill, Theme, Widget as _};

const ANSWER: &str = "\
# Retention of shipment records

Keep every record for **seven years**, counted from the date of delivery.

1. The carrier agreement counts from delivery.
2. The warehouse agreement counts from *invoice*, which is usually later.

```sql
SELECT id FROM shipments ORDER BY delivered_at;
```

Names such as Müller and 東京倉庫 are covered. See [the **carrier** agreement](item:carrier) or
[the customs agreement](item:customs) for the full wording.
";

/// What the window opens on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The page.
    Main,
    /// The page, with the answer as Iced draws it.
    Stock,
    /// The dialog, already open.
    Dialog,
}

/// The probe's state.
#[derive(Clone)]
pub struct App {
    screen: Screen,
    theme: Theme,
    answer: Vec<markdown::Item>,
    /// How often "Count" was pressed.
    pub count: usize,
    /// Whether the dialog is open.
    pub open: bool,
    /// The page's text field.
    pub message: String,
    /// The dialog's text field.
    pub name: String,
    /// The last thing that happened.
    pub status: String,
}

/// What a person did.
#[derive(Debug, Clone)]
pub enum Message {
    /// Pressed "Count".
    Count,
    /// Pressed "New context".
    Open,
    /// Pressed "Cancel", or Escape.
    Close,
    /// Pressed "Create", or Enter in the dialog's field.
    Create,
    /// Typed in the page's field.
    Message(String),
    /// Typed in the dialog's field.
    Name(String),
    /// Followed a link.
    Link(markdown::Uri),
}

impl App {
    /// Opens on a screen.
    pub fn new(screen: Screen, theme: Theme) -> Self {
        Self {
            screen,
            theme,
            answer: markdown::parse(ANSWER).collect(),
            count: 0,
            open: screen == Screen::Dialog,
            message: String::new(),
            name: String::new(),
            status: "Nothing yet".into(),
        }
    }

    /// The theme in use.
    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    /// Applies what a person did.
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Count => {
                self.count += 1;
                self.status = format!("Counted {}", self.count);
            }
            Message::Open => {
                self.open = true;
                self.name.clear();
            }
            Message::Close => {
                self.open = false;
                self.status = "Cancelled".into();
            }
            Message::Create => {
                self.open = false;
                self.status = format!("Created '{}'", self.name);
            }
            Message::Message(text) => self.message = text,
            Message::Name(text) => self.name = text,
            Message::Link(uri) => self.status = format!("Followed {uri}"),
        }
    }

    /// Draws the page, and the dialog when it is open.
    pub fn view(&self) -> Element<'_, Message> {
        let settings = markdown::Settings::default();
        let answer = if self.screen == Screen::Stock {
            markdown::view(&self.answer, settings, self.theme()).boxed()
        } else {
            markdown::view_with(&self.answer, settings, &Viewer(self.theme())).boxed()
        };
        let page = column![
            row![
                button("open", "New context", Some(Message::Open)),
                button("count", "Count", Some(Message::Count)),
                button("disabled", "Disabled", None),
            ]
            .spacing(12),
            text(&self.status),
            text_input("Message", &self.message)
                .id("message")
                .on_input(Message::Message),
            scrollable(container(answer.map(Message::Link)).padding(6)).height(Fill),
            button("last", "Count again", Some(Message::Count)),
        ]
        .spacing(16)
        .padding(20);

        let scope = Scope::new(page);
        if !self.open {
            return scope.boxed();
        }
        let dialog = container(
            column![
                text("New context").size(20),
                text_input("Name", &self.name)
                    .id("name")
                    .on_input(Message::Name)
                    .on_submit(Message::Create),
                row![
                    button("cancel", "Cancel", Some(Message::Close)),
                    button("create", "Create", Some(Message::Create)),
                ]
                .spacing(12)
                .align_y(Center),
            ]
            .spacing(16),
        )
        .padding(20)
        .width(340)
        .style(container::rounded_box);
        scope.dialog(dialog, Message::Close).boxed()
    }
}
