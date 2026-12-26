//! The fixture's answer in the transcript component, on our toolkit: what selection by touch is shown on.

use eframe::egui::Context;
use native_components::{Command, Grip, Inside, LinkKey, Names, Scroll, Theme, Transcript};
use native_frame::App;
use native_markdown::Speaker;
use native_surface::{Backend, Input, Rect};
use native_view::{Page, Pressing, Ui};

/// The answer every sample shows.
const ANSWER: &str = include_str!("../../fixture/answer.md");

/// What there is to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Whole,
    Link(LinkKey),
    Fold(u64),
    Grip(Grip),
}

/// The window: one answer.
pub struct Reading {
    transcript: Transcript<Id>,
    theme: Theme,
    /// The frames it has shown, as the first few go to the start of the answer while it's measured.
    frames: u32,
    /// Where the system's bars leave room, which our toolkit doesn't know yet.
    context: Context,
}

impl Reading {
    pub fn new(context: &Context, dark: bool) -> Self {
        let names = Names {
            whole: Id::Whole,
            link: Id::Link,
            fold: Id::Fold,
            read: |id| match id {
                Id::Link(link) => Some(Inside::Link(*link)),
                Id::Fold(message) => Some(Inside::Fold(*message)),
                Id::Whole | Id::Grip(_) => None,
            },
            touch: Id::Grip,
        };
        let mut transcript = Transcript::new("answer", names);
        let message = transcript.add(Speaker::Answer);
        transcript.push(message, ANSWER);
        Self {
            transcript,
            theme: {
                let sets = native_components::tokens::Sets::shipped()
                    .unwrap_or_else(|notice| panic!("the shipped default: {notice}"));
                let scheme = if dark {
                    native_components::tokens::Scheme::Dark
                } else {
                    native_components::tokens::Scheme::Light
                };
                let choice = native_components::tokens::Choice::default();
                Theme::new(&sets.resolve(&choice, scheme), Theme::TEXT, 1280.0)
            },
            frames: 0,
            context: context.clone(),
        }
    }
}

impl App for Reading {
    type Id = Id;
    type Command = Command;

    fn begin(&mut self, _input: &Input, _pressing: Pressing, backend: &mut dyn Backend) {
        if self.frames < 5 {
            self.frames += 1;
            self.run(Command::Scroll(Scroll::Start), backend);
        }
    }

    fn page(&self) -> Page<'_, Id, Command> {
        let mut page = Page::default();
        self.transcript.declare(&mut page, |command| command);
        page
    }

    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        if let Some(Command::Open(lead)) = self.transcript.run(command, backend) {
            log::info!("open {}", lead.url());
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let window = ui.window();
        let top = self.context.content_rect().min.y;
        let rect = Rect::new(window.left, top, window.right, top + window.height());
        ui.backend.fill(rect, 0.0, self.theme.bg.base);
        self.transcript.show(ui, &self.theme, rect);
    }
}
