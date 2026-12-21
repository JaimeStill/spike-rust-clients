//! A feed of the state alone, answered at once, and a window over it.

#![allow(
    dead_code,
    reason = "each test file compiles this module and uses its own part of it"
)]

pub mod reader;

use mikoshi_screens::{Feed, Screen};
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::focus::Focus;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::settings::Offered;
use mikoshi_state::state::{Start, State};
use native_components::Themes;
use native_own::Window;
use native_toolkit::contract::{Driver, Watched};

/// The state, answered by `answer` at once.
pub struct Bare {
    pub state: State,
    pub answer: fn(&Request) -> Option<Answer>,
    /// Whether each command run tells something too.
    pub is_chatty: bool,
}

impl Feed for Bare {
    fn state(&self) -> &State {
        &self.state
    }

    fn run(&mut self, command: Command) -> Result<(), Refusal> {
        if self.is_chatty {
            // A command that tells something as it runs.
            self.state.tell_of_look(None);
            self.state.tell_of_look(Some("second".to_owned()));
        }
        self.state.run(command)
    }

    fn offer_sets(&mut self, offered: Offered) {
        self.state.offer_sets(offered);
    }

    fn tell_of_look(&mut self, told: Option<String>) {
        self.state.tell_of_look(told);
    }

    fn set_wide(&mut self, is_wide: bool) {
        self.state.set_wide(is_wide);
    }

    fn focus_is(&mut self, at: Focus) {
        self.state.focus_is(at);
    }

    fn take_focus(&mut self) -> Option<Focus> {
        self.state.take_focus()
    }

    fn settle(&mut self) -> Vec<String> {
        let reports = self.state.settle_with(self.answer);
        let reports = reports.into_iter().map(|it| it.to_string());
        reports.chain(self.state.take_news()).collect()
    }
}

/// Nothing is answered: every read waits.
pub fn silent(_: &Request) -> Option<Answer> {
    None
}

pub fn themes() -> Themes {
    Themes::read(Vec::new()).unwrap_or_else(|it| panic!("the shipped sets: {it}"))
}

pub fn open(
    start: Start,
    answer: fn(&Request) -> Option<Answer>,
    width: f32,
) -> Window<Screen<Bare>> {
    open_with(start, answer, width, themes())
}

/// The same, with these sets.
pub fn open_with(
    start: Start,
    answer: fn(&Request) -> Option<Answer>,
    width: f32,
    themes: Themes,
) -> Window<Screen<Bare>> {
    let mut window = opening(start, answer, width, themes);
    window.rest();
    window
}

/// The same, after its first frame, before it settles.
pub fn opening(
    start: Start,
    answer: fn(&Request) -> Option<Answer>,
    width: f32,
    themes: Themes,
) -> Window<Screen<Bare>> {
    let feed = Bare {
        state: State::new(start),
        answer,
        is_chatty: false,
    };
    let mut window = Window::open(
        (width, 720.0),
        Watched::new(Screen::new(feed, themes, false)),
    );
    window.frame();
    window
}

/// A folder of a person's sets for one test, empty, under the build's own folder.
pub fn folder(test: &str) -> std::path::PathBuf {
    let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("themes")
        .join(test);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap_or_else(|it| panic!("{it}"));
    folder
}

/// The shipped sets and those in a person's folder.
pub fn themes_in(folder: std::path::PathBuf) -> Themes {
    use native_components::tokens::Source;
    Themes::read(vec![(Source::Person, folder)]).unwrap_or_else(|it| panic!("the sets: {it}"))
}
