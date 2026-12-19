//! The screen: what it holds, and what each action does.

use crate::stream::Stream;
use crate::{Options, Screen};
use own_components::{
    Align, Button, Closed, Dialog, Field, Kit, Label, Pressed, Reading, Speaker, Stack, Submitted,
    Theme, Transcript,
};
use own_text::Fonts;
use own_tree::widget::{ErasedAction, NewWidget, Widget, WidgetId};
use own_tree::{Request, Ui};
use std::fmt;
use std::time::Instant;

const ANSWER: &str = include_str!("../../../fixture/answer.md");
const REFUSAL: &str = "You can't read this context. Ask its owner for access.";
const INTER: &[u8] = include_bytes!("../fonts/inter/Inter.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../fonts/jetbrains-mono/JetBrainsMono.ttf");

/// What the person got done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Sent a message.
    Sent(String),
    /// Created a context in the dialog.
    Created(String),
    /// Left the dialog without creating one.
    Cancelled,
    /// Followed a link.
    Opened(String),
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sent(text) => write!(f, "sent {text:?}"),
            Self::Created(name) => write!(f, "created {name:?}"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::Opened(target) => f.write_str(target),
        }
    }
}

/// The interface and its state.
pub struct Program {
    /// The widgets, which input goes to.
    pub ui: Ui,
    kit: Kit,
    parts: Parts,
    dialog: Option<DialogParts>,
    latest: Option<WidgetId>,
    draft: String,
    stream: Option<(usize, Stream)>,
}

/// The widgets that stay.
#[derive(Clone, Copy)]
struct Parts {
    new_context: WidgetId,
    theme: WidgetId,
    transcript: WidgetId,
    message: WidgetId,
    actions: WidgetId,
    send: WidgetId,
}

#[derive(Clone, Copy)]
struct DialogParts {
    name: WidgetId,
    cancel: WidgetId,
    create: WidgetId,
}

impl Program {
    /// Builds the screen for a window of a size in pixels.
    pub fn new(options: &Options, size: (u32, u32), scale: f64, now: Instant) -> Self {
        let theme = if options.dark {
            Theme::DARK
        } else {
            Theme::LIGHT
        };
        let kit = Kit::new(Fonts::new(INTER, JETBRAINS_MONO), theme, options.blinks);
        let (content, parts) = content(&kit);
        let mut program = Self {
            ui: Ui::new("Mikoshi", content, size, scale),
            kit,
            parts,
            dialog: None,
            latest: None,
            draft: String::new(),
            stream: None,
        };
        program.fill(options, now);
        program
    }

    fn fill(&mut self, options: &Options, now: Instant) {
        let shown = match options.screen {
            Screen::Main | Screen::Dialog => ANSWER,
            Screen::Streaming => {
                let cut = ANSWER.char_indices().nth(598);
                &ANSWER[..cut.map_or(ANSWER.len(), |(index, _)| index)]
            }
            Screen::Error => {
                self.say(Speaker::Refusal, REFUSAL);
                return;
            }
            Screen::Empty => return,
            Screen::Live => "",
        };
        let before = if options.split {
            for _ in 0..options.earlier {
                self.say(Speaker::Answer, ANSWER);
            }
            String::new()
        } else {
            format!("{}\n\n", ANSWER.trim_end()).repeat(options.earlier)
        };
        let answer = self.say(Speaker::Answer, &(before + shown));
        if options.screen == Screen::Live {
            let text = [ANSWER.trim_end(); 5].join("\n\n");
            self.stream = Some((answer, Stream::new(text, options.hold, now)));
        } else if options.screen == Screen::Dialog {
            self.ui.focus(self.parts.new_context);
            self.open_dialog();
        }
        if options.screen == Screen::Main {
            // Someone who opens an old conversation reads it from the top.
            self.ui.edit(self.parts.transcript, |mut transcript| {
                Transcript::show_start(&mut transcript);
            });
        }
    }

    fn say(&mut self, speaker: Speaker, text: &str) -> usize {
        self.ui.edit(self.parts.transcript, |mut transcript| {
            Transcript::add(&mut transcript, speaker, text)
        })
    }

    /// Takes in what has arrived of the answer. Returns whether more is on its way.
    pub fn poll(&mut self, now: Instant) -> bool {
        let Some((answer, stream)) = &mut self.stream else {
            return false;
        };
        let (answer, text) = (*answer, stream.take(now));
        let waits = stream.waits();
        if stream.is_done() {
            self.stream = None;
        }
        if !text.is_empty() {
            self.ui.edit(self.parts.transcript, |mut transcript| {
                Transcript::push(&mut transcript, answer, &text);
            });
        }
        self.stream.is_some() && !waits
    }

    /// Lets an answer go on that waits at its hold.
    pub fn resume(&mut self, now: Instant) {
        if let Some((_, stream)) = &mut self.stream {
            stream.resume(now);
        }
    }

    /// Whether an answer is still to come, though it may wait at its hold.
    pub fn is_live(&self) -> bool {
        self.stream.is_some()
    }

    /// Tells the widgets whether an accessibility tool listens.
    pub fn describe(&mut self, active: bool) {
        self.ui.edit(self.parts.transcript, |mut transcript| {
            Transcript::describe_anew(&mut transcript);
        });
        self.ui.describe(active);
    }

    /// Acts on what the person did. Returns what is left for the window to do, and what came of it.
    pub fn settle(&mut self) -> (Vec<Request>, Vec<Outcome>) {
        let (mut left, mut outcomes) = (Vec::new(), Vec::new());
        loop {
            let requests = self.ui.requests();
            if requests.is_empty() {
                return (left, outcomes);
            }
            for request in requests {
                match request {
                    Request::Action(from, action) => outcomes.extend(self.act(from, &action)),
                    Request::CopySelection => left.extend(self.copy_selection()),
                    request => left.push(request),
                }
            }
        }
    }

    /// Copies from the conversation when the keyboard is elsewhere, since its selection still shows.
    fn copy_selection(&self) -> Option<Request> {
        let transcript = self.ui.get::<Transcript>(self.parts.transcript)?;
        transcript.selected().map(Request::Copy)
    }

    fn act(&mut self, from: WidgetId, action: &ErasedAction) -> Option<Outcome> {
        match action.downcast_ref() {
            Some(Reading::Opened(target)) => return Some(Outcome::Opened(target.clone())),
            Some(Reading::AtEnd(at_end)) => {
                self.offer_latest(!at_end);
                return None;
            }
            None => {}
        }
        if action.is::<Closed>() {
            return self.close_dialog();
        }
        if let Some(dialog) = self.dialog {
            return if action.is::<Pressed>() && from == dialog.cancel {
                self.close_dialog()
            } else if from == dialog.create || from == dialog.name && action.is::<Submitted>() {
                self.create(dialog)
            } else {
                None
            };
        }
        if from == self.parts.send || from == self.parts.message {
            return self.send();
        }
        if from == self.parts.new_context {
            self.open_dialog();
        } else if from == self.parts.theme {
            self.switch_theme();
        } else if Some(from) == self.latest {
            self.ui.edit(self.parts.transcript, |mut transcript| {
                Transcript::follow(&mut transcript);
            });
        }
        None
    }

    fn send(&mut self) -> Option<Outcome> {
        let text = self.text(self.parts.message);
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        self.ui.edit(self.parts.message, |mut field| {
            Field::set_text(&mut field, "");
        });
        self.say(Speaker::Person, text);
        self.ui.edit(self.parts.transcript, |mut transcript| {
            Transcript::follow(&mut transcript);
        });
        Some(Outcome::Sent(text.to_owned()))
    }

    fn text(&self, field: WidgetId) -> String {
        let field = self.ui.get::<Field>(field);
        field.map(|field| field.text()).unwrap_or_default()
    }

    /// Shows or takes away the button that leads to the end.
    fn offer_latest(&mut self, offer: bool) {
        if offer == self.latest.is_some() {
            return;
        }
        if let Some(latest) = self.latest.take() {
            self.ui.edit(self.parts.actions, |mut actions| {
                Stack::remove(&mut actions, latest);
            });
            return;
        }
        let button = Button::new(&self.kit, "Jump to latest").prepare();
        self.latest = Some(button.id());
        self.ui.edit(self.parts.actions, |mut actions| {
            Stack::insert(&mut actions, 1, button);
        });
    }

    fn switch_theme(&mut self) {
        let dark = !self.kit.theme().dark;
        self.kit
            .set_theme(if dark { Theme::DARK } else { Theme::LIGHT });
        self.ui.edit(self.parts.theme, |mut button| {
            Button::set_text(&mut button, other_theme(dark));
        });
        self.ui.repaint();
    }

    fn open_dialog(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let kit = &self.kit;
        let name = Field::new(kit, "Name", &self.draft).prepare();
        let cancel = Button::new(kit, "Cancel").prepare();
        let create = Button::main(kit, "Create").prepare();
        let parts = DialogParts {
            name: name.id(),
            cancel: cancel.id(),
            create: create.id(),
        };
        let buttons = Stack::row(8.0)
            .with_growing(Stack::row(0.0).prepare())
            .with(cancel)
            .with(create);
        let body = Stack::column(10.0)
            .padded(20.0, 18.0)
            .with(Label::heading(kit, "New context").prepare())
            .with(Label::new(kit, "Name").prepare())
            .with(name)
            .with(buttons.prepare());
        let dialog = Dialog::new(kit, "New context", body.prepare()).prepare();
        self.ui.open_modal(dialog, parts.name);
        self.dialog = Some(parts);
    }

    /// Leaves the dialog, and keeps what was typed in it for the next time.
    fn close_dialog(&mut self) -> Option<Outcome> {
        let dialog = self.dialog.take()?;
        self.draft = self.text(dialog.name);
        self.ui.close_modal();
        Some(Outcome::Cancelled)
    }

    fn create(&mut self, dialog: DialogParts) -> Option<Outcome> {
        let name = self.text(dialog.name).trim().to_owned();
        if name.is_empty() {
            self.ui.focus(dialog.name);
            return None;
        }
        self.dialog = None;
        self.draft.clear();
        self.ui.close_modal();
        Some(Outcome::Created(name))
    }
}

fn other_theme(dark: bool) -> &'static str {
    if dark { "Light theme" } else { "Dark theme" }
}

fn content(kit: &Kit) -> (NewWidget<Stack>, Parts) {
    let new_context = Button::new(kit, "New context").prepare();
    let theme = Button::new(kit, other_theme(kit.theme().dark)).prepare();
    let transcript = Transcript::new(kit, "Conversation").prepare();
    let message = Field::message(kit, "Message", "Ask about these contexts").prepare();
    let send = Button::main(kit, "Send").prepare();
    let actions = Stack::row(8.0).aligned(Align::Center);
    let hint = Label::quiet(kit, "Enter sends, Shift+Enter starts a line");
    let send_id = send.id();
    let actions = actions.with_growing(hint.prepare()).with(send).prepare();
    let parts = Parts {
        new_context: new_context.id(),
        theme: theme.id(),
        transcript: transcript.id(),
        message: message.id(),
        actions: actions.id(),
        send: send_id,
    };
    let header = Stack::row(8.0)
        .aligned(Align::Center)
        .padded(16.0, 10.0)
        .with_growing(Label::heading(kit, "Mikoshi").prepare())
        .with(new_context)
        .with(theme);
    let composer = Stack::column(10.0)
        .padded(16.0, 14.0)
        .at_most(720.0)
        .with(message)
        .with(actions);
    let content = Stack::column(0.0)
        .as_page(kit)
        .with(header.prepare())
        .with_growing(transcript)
        .with(composer.prepare());
    (content.prepare(), parts)
}
