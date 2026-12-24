//! A feed of the state alone, answered at once, and a window over it.

pub mod reader;

use mikoshi_screens::screen::{Id, Region};
use mikoshi_screens::{Feed, Screen};
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::focus::InView;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::settings;
use mikoshi_state::state::{Event, Start, State};
use native_catalog::Themes;
use native_components::tokens::Scheme;
use native_own::Window;
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::controls::aria::{Action, NodeId};
use native_toolkit::{App as _, Rect, node_id};

/// What an accessibility tool says by itself, heard after each frame: a live node's name, as that comes or changes.
#[derive(Default)]
pub struct Announced {
    live: Vec<(NodeId, String)>,
    pub said: Vec<String>,
}

impl Announced {
    pub fn hear<F: Feed>(&mut self, window: &Window<Screen<F>>) {
        let live: Vec<(NodeId, String)> = window.told(|heard| {
            let live = heard.nodes.iter().filter(|(_, it)| it.live.is_some());
            let named = live.map(|(id, it)| (*id, it.label.as_deref().unwrap_or("").to_owned()));
            named.filter(|(_, it)| !it.is_empty()).collect()
        });
        let news = live.iter().filter(|it| !self.live.contains(it));
        self.said.extend(news.map(|(_, it)| it.clone()));
        self.live = live;
    }

    /// How often it said this.
    pub fn times(&self, words: &str) -> usize {
        self.said.iter().filter(|it| it.contains(words)).count()
    }
}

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
        let is_the_windows = matches!(command, Command::SetWide(_) | Command::Settings(_));
        if self.is_chatty && !is_the_windows {
            // A person's command that tells something as it runs.
            for told in [None, Some("second".to_owned())] {
                let look = Command::Settings(settings::Command::TellOfLook(told));
                self.state.run(look)?;
            }
        }
        self.state.run(command)
    }

    fn settle(&mut self) {
        self.state.settle_with(self.answer);
    }

    fn events(&mut self) -> Vec<Event> {
        self.state.events()
    }
}

impl Bare {
    /// Tells the state what is wrong with the look, as the catalog does.
    pub fn tell_of_look(&mut self, told: Option<String>) {
        let look = Command::Settings(settings::Command::TellOfLook(told));
        assert_eq!(self.state.run(look), Ok(()));
    }
}

/// Whether all of a control shows, or of one that is higher than the part named `within`, its start, on most of that part.
/// Else this says where it is.
pub fn in_view<F: mikoshi_screens::Feed>(
    window: &Window<Screen<F>>,
    id: &Id,
    within: &Id,
) -> Result<(), String> {
    let mut places = window.app().places();
    let view = places.find(|it| it.0 == within).map(|it| it.1);
    let view = view.ok_or_else(|| format!("{within:?} isn't drawn"))?;
    in_view_of(window, id, view)
}

/// The same, where the part has this place: one that several regions share.
pub fn in_view_of<F: mikoshi_screens::Feed>(
    window: &Window<Screen<F>>,
    id: &Id,
    view: Rect,
) -> Result<(), String> {
    /// What a tree in that part leaves beside itself, and the space around what is brought into view, take less than this.
    const REST: f32 = 0.25;
    let app = window.app();
    let place = |id: &Id| app.places().find(|it| it.0 == id).map(|it| it.1);
    let (Some(own), Some(shows)) = (app.extent(id), place(id)) else {
        return Err(format!("{id:?} isn't drawn"));
    };
    let is_filling = own.height() > view.height()
        && (shows.top - own.top).abs() < 0.5
        && shows.height() > view.height() * (1.0 - REST);
    let is_seen = app.whole(id).is_some() || is_filling;
    is_seen
        .then_some(())
        .ok_or_else(|| format!("{id:?} is cut: {shows:?} of {own:?} in {view:?}"))
}

/// What is drawn over something else that stands beside it on the page, in the same region: each pair, with where they are.
pub fn overlaps<F: mikoshi_screens::Feed>(window: &Window<Screen<F>>) -> Vec<String> {
    /// How much two that touch may share, in points: what an edge between two pixels takes.
    const LEAST: f32 = 1.0;
    let app = window.app();
    let mut around: Vec<Id> = Vec::new();
    let mut beside: Vec<(Option<Id>, Id, Rect)> = Vec::new();
    for (deep, id) in app.page().ids() {
        around.truncate(deep);
        let shows = app.places().find(|it| *it.0 == id && it.2.is_none());
        beside.extend(shows.map(|it| (around.last().cloned(), id.clone(), it.1)));
        around.push(id);
    }
    let mut found = Vec::new();
    for (at, (of, one, place)) in beside.iter().enumerate() {
        // What isn't in a region, such as a dialog, may lie over the page.
        for (_, other, its) in beside[..at].iter().filter(|it| of.is_some() && it.0 == *of) {
            // The heading of an item scrolls with its text, and is declared before that.
            let (listed, top) = (Id::Region(Region::Listed), Id::View(InView::Top));
            if (one, other) == (&listed, &top) && place.contains(its.center()) {
                continue;
            }
            let both = place.cut(its);
            if both.width() > LEAST && both.height() > LEAST {
                found.push(format!("{one:?} at {place:?} over {other:?} at {its:?}"));
            }
        }
    }
    found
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
    opening_in(start, answer, width, themes, Scheme::Light)
}

/// The same, where the system prefers this scheme.
pub fn opening_in(
    start: Start,
    answer: fn(&Request) -> Option<Answer>,
    width: f32,
    themes: Themes,
    scheme: Scheme,
) -> Window<Screen<Bare>> {
    let feed = Bare {
        state: State::new(start),
        answer,
        is_chatty: false,
    };
    let mut window: Window<_> = Window::open(
        (width, 720.0),
        Watched::new(Screen::new(feed, themes, scheme)),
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
    use native_catalog::Source;
    Themes::read(vec![(Source::Person, folder)]).unwrap_or_else(|it| panic!("the sets: {it}"))
}

/// Has the focus on the way to what shows, where a person arrives.
pub fn to_the_path(window: &mut Window<Screen<Bare>>) {
    let path = Id::View(InView::Top);
    window.ask(Action::Focus, node_id(&path));
    window.frame();
    assert_eq!(window.app().focus(), Some(&path));
}
