//! The window: a bar, the conversation, and a field for the next message.

use crate::bench::{Bench, Measure};
use eframe::egui::{
    Align, CentralPanel, Context, Event, FontId, Frame, Id, Key, Layout, Margin, Panel, RichText,
    Role, ScrollArea, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, vec2,
};
use native_components::{Kind, Theme, Transcript, button};
use native_markdown::{self as markdown, Speaker};

const ANSWER: &str = include_str!("../../../bakeoff/fixture/answer.md");
const REFUSAL: &str = "You can't ask about this context: it needs the access level \"Confidential\", and yours is \"Internal\".";
const QUESTION: &str = "How long must we keep shipment records?\n\nCompare the carrier, warehouse, and customs agreements, and say when the period starts in\neach.";
const LONG: &str = "# Retention-of-shipment-records-for-every-carrier-warehouse-and-customs-agreement-in-the-archive\n\nSee `an_identifier_that_goes_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on` and [a-link-with-no-place-to-break-it-that-is-longer-than-a-phone-is-wide-and-then-some-more](mikoshi://documents/7).\n\n| A column with a long name | Another | https://example.com/a/very/long/path/without/spaces |\n|:--|:-:|--:|\n| one | two words | 3 |\n\n> A quote\n>\n> - with a list\n> - and `code`\n\n![A drawing of the warehouse](drawing.png)\n\n东京的仓库协议。 Ångström, e\u{301}tude.";

/// How much of an answer arrives at once, and how often.
const PIECE: usize = 12;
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
}

/// What a run starts with.
pub struct Options {
    pub screen: Screen,
    pub dark: bool,
    /// Whether the caret stays lit, so that the picture comes to rest.
    pub still: bool,
    pub copies: usize,
    pub split: bool,
    pub distinct: bool,
    pub hold: Option<usize>,
    pub measure: Option<Measure>,
}

/// What a person can do here.
enum Command {
    /// Something in the conversation.
    Conversation(markdown::Command),
    /// Change from light to dark, or back.
    SwitchTheme,
    /// Make the text larger by this much.
    Enlarge(f32),
    /// Send the draft.
    Send,
}

/// An answer as it arrives.
pub struct Stream {
    message: usize,
    letters: Vec<char>,
    sent: usize,
    started: Option<f64>,
    hold: Option<usize>,
}

pub struct App {
    pub theme: Theme,
    pub transcript: Transcript,
    pub stream: Option<Stream>,
    still: bool,
    draft: String,
    bench: Option<Bench>,
    bar: f32,
}

impl App {
    pub fn new(ctx: &Context, options: Options) -> Self {
        Theme::prepare(ctx);
        let mut transcript = Transcript::new("conversation");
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
            Screen::Answer => {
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
        let app = Self {
            theme: Theme::new(options.dark),
            transcript,
            stream,
            still: options.still,
            draft: String::new(),
            bench: options.measure.map(Bench::new),
            bar: 0.0,
        };
        app.restyle(ctx);
        ctx.memory_mut(|memory| memory.request_focus(Id::unique("message")));
        app
    }

    /// Takes the theme up.
    pub fn restyle(&self, ctx: &Context) {
        self.theme.install(ctx);
        let blink = !self.still;
        ctx.all_styles_mut(|style| style.visuals.text_cursor.blink = blink);
    }

    /// Starts another live answer, for as long as a bench needs one.
    pub fn stream_on(&mut self) {
        if let Some(stream) = self.stream.as_mut().filter(|stream| stream.done()) {
            stream.sent = 0;
            stream.started = None;
            self.transcript.push(stream.message, "\n\n");
        }
    }

    /// Holds the live answer back.
    pub fn rest(&mut self) {
        if let Some(stream) = &mut self.stream {
            stream.started = None;
        }
    }

    fn arrive(&mut self, ui: &Ui) {
        let Some(stream) = &mut self.stream else {
            return;
        };
        let let_go = |event: &Event| {
            matches!(
                event,
                Event::Key { pressed: false, .. } | Event::PointerButton { pressed: false, .. }
            )
        };
        let dragged = ui.input(|input| input.pointer.primary_down() && input.pointer.is_moving());
        if dragged || ui.input(|input| input.events.iter().any(let_go)) {
            stream.hold = None;
        }
        let now = ui.input(|input| input.time);
        let more = stream.take(now);
        if !more.is_empty() {
            self.transcript.push(stream.message, &more);
        }
        if !stream.done() {
            ui.ctx().request_repaint();
        }
    }

    /// The one place where anything is done.
    fn run(&mut self, ctx: &Context, command: Command) {
        match command {
            Command::Conversation(command) => {
                if let Some(markdown::Command::Open(target)) = self.transcript.run(ctx, command) {
                    println!("opened {target}");
                }
                return;
            }
            Command::SwitchTheme => {
                self.theme = Theme {
                    text: self.theme.text,
                    ..Theme::new(!self.theme.dark)
                };
            }
            Command::Enlarge(by) => self.theme.text = (self.theme.text + by).clamp(11.0, 24.0),
            Command::Send if self.draft.trim().is_empty() => return,
            Command::Send => println!("sent {:?}", std::mem::take(&mut self.draft)),
        }
        self.restyle(ctx);
        ctx.request_repaint();
    }

    fn header(&mut self, ui: &mut Ui, asked: &mut Vec<Command>) {
        let theme = self.theme;
        let row = vec2(ui.available_width(), theme.scaled(34.0));
        ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new("Mikoshi").heading());
            ui.add_space((ui.available_width() - self.bar).max(0.0));
            let name = if theme.dark { "Light" } else { "Dark" };
            let pressed = [
                (
                    button(ui, &theme, Kind::Plain, "Smaller"),
                    Command::Enlarge(-1.0),
                ),
                (
                    button(ui, &theme, Kind::Plain, "Larger"),
                    Command::Enlarge(1.0),
                ),
                (button(ui, &theme, Kind::Plain, name), Command::SwitchTheme),
            ];
            let width = pressed[2].0.rect.right() - pressed[0].0.rect.left();
            let pressed = pressed.into_iter().filter(|(button, _)| button.clicked());
            asked.extend(pressed.map(|(_, command)| command));
            if (width - self.bar).abs() > 0.5 {
                self.bar = width;
                ui.ctx().request_discard("the buttons changed width");
            }
        });
    }

    fn composer(&mut self, ui: &mut Ui, asked: &mut Vec<Command>) {
        let theme = self.theme;
        let label = ui.label(RichText::new("Message").small());
        // The button comes after the field for Tab, so the field leaves room for it.
        let row = ui.available_rect_before_wrap();
        let split = row.right() - theme.scaled(72.0);
        let id = Id::unique("message");
        let focused = ui.memory(|memory| memory.has_focus(id));
        let edge = if focused {
            Stroke::new(2.0, theme.colors.accent)
        } else {
            Stroke::new(1.0, theme.colors.border)
        };
        ui.painter().rect(
            row.with_max_x(split),
            6.0,
            theme.colors.background,
            edge,
            StrokeKind::Inside,
        );
        let inside = row.with_max_x(split).shrink(3.0);
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            ScrollArea::vertical()
                .min_scrolled_height(0.0)
                .show(ui, |ui| {
                    let field = TextEdit::multiline(&mut self.draft)
                        .id(id)
                        .font(FontId::proportional(theme.text))
                        .frame(Frame::NONE.inner_margin(Margin::symmetric(5, 3)))
                        .desired_width(f32::INFINITY)
                        .desired_rows(2);
                    ui.add(field).labelled_by(label.id);
                });
        });
        let right = UiBuilder::new()
            .max_rect(row.with_min_x(split))
            .layout(Layout::right_to_left(Align::Center));
        ui.scope_builder(right, |ui| {
            if button(ui, &theme, Kind::Primary, "Send").clicked() {
                asked.push(Command::Send);
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if let Some(mut bench) = self.bench.take() {
            bench.frame(self, ui.ctx(), frame);
            self.bench = Some(bench);
        }
        self.arrive(ui);
        let theme = self.theme;
        let mut asked = Vec::new();
        let pane = Frame::new()
            .fill(theme.colors.background)
            .inner_margin(Margin::symmetric(12, 10));
        Panel::top("header")
            .frame(pane)
            .show_separator_line(false)
            .show(ui, |ui| self.header(ui, &mut asked));
        let body = Frame::new().fill(theme.colors.background);
        // The field comes after the conversation for Tab, and before it for the space it takes.
        let field = theme.scaled(100.0);
        CentralPanel::default().frame(body).show(ui, |ui| {
            let whole = ui.available_rect_before_wrap();
            let split = (whole.bottom() - field).max(whole.top());
            let above = whole.with_max_y(split);
            let region = UiBuilder::new()
                .id_salt("answer")
                .max_rect(above)
                .accessibility_role(Role::Region)
                .accessibility_label("Answer");
            ui.scope_builder(region, |ui| {
                let commands = self.transcript.show(ui, &theme).into_iter();
                asked.extend(commands.map(Command::Conversation));
            });
            let below = whole.with_min_y(split).shrink2([12.0, 10.0].into());
            let region = UiBuilder::new().id_salt("composer").max_rect(below);
            ui.scope_builder(region, |ui| self.composer(ui, &mut asked));
        });
        if self.transcript.conversation().messages().is_empty() {
            let at = ui.max_rect().center();
            let font = FontId::proportional(theme.text);
            let middle = eframe::egui::Align2::CENTER_CENTER;
            ui.painter()
                .text(at, middle, "No messages yet", font, theme.colors.muted);
        }
        for command in asked {
            self.run(ui.ctx(), command);
        }
        let quit =
            |input: &eframe::egui::InputState| input.modifiers.command && input.key_pressed(Key::Q);
        if ui.input(quit) {
            ui.ctx()
                .send_viewport_cmd(eframe::egui::ViewportCommand::Close);
        }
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
fn numbered(copy: usize) -> String {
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
