//! The fixture's answer in the transcript component, on our toolkit: what selection by touch is shown on.

use native_components::{Grip, LinkKey, Names, Theme, Transcript};
use native_markdown::{Command, Scroll, Speaker};
use native_toolkit::{App, Backend, Input, Page, Ui};

/// The answer every sample shows.
const ANSWER: &str = include_str!("../../fixture/answer.md");

/// What there is to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Whole,
    Link(LinkKey),
    Grip(Grip),
}

/// The window: one answer.
pub struct Reading {
    transcript: Transcript<Id>,
    theme: Theme,
    /// Whether it has yet to be shown, from the start of the answer.
    is_new: bool,
}

impl Reading {
    pub fn new(dark: bool) -> Self {
        let names = Names {
            whole: Id::Whole,
            link: Id::Link,
            read: |id| match id {
                Id::Link(link) => Some(*link),
                Id::Whole | Id::Grip(_) => None,
            },
            touch: Id::Grip,
        };
        let mut transcript = Transcript::new("answer", names);
        let message = transcript.add(Speaker::Answer);
        transcript.push(message, ANSWER);
        Self {
            transcript,
            theme: Theme::new(dark),
            is_new: true,
        }
    }
}

impl App for Reading {
    type Id = Id;
    type Command = Command;

    fn begin(&mut self, _input: &Input, backend: &mut dyn Backend) {
        if std::mem::take(&mut self.is_new) {
            self.run(Command::Scroll(Scroll::Start), backend);
        }
    }

    fn page(&self) -> Page<'_, Id, Command> {
        let mut page = Page::default();
        self.transcript.declare(&mut page, |command| command);
        page
    }

    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        if let Some(Command::Open(target)) = self.transcript.run(command, backend) {
            log::info!("open {target}");
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let rect = ui.window();
        ui.backend.fill(rect, 0.0, self.theme.colors.background);
        self.transcript.show(ui, &self.theme, rect);
    }
}
