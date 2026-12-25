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
use native_contract::{Driver, Watched, overlaps, shows_whole};
use native_frame::App as _;
use native_headless::Window;
use native_interface::aria::{Action, Node, NodeId};
use native_interface::node_id;
use native_surface::Rect;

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

/// Where a control or a region is, of which all shows.
///
/// # Panics
///
/// If a part of it is out of view, or all of it, or it isn't drawn. So do [`shows`] and [`extent`], where there is nothing to
/// say: a place made up for what isn't there would pass for one.
#[track_caller]
pub fn whole<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> Rect {
    let whole = window.app().whole(id);
    whole.unwrap_or_else(|| panic!("{id:?} is cut: {:?}", window.app().extent(id)))
}

/// Where what shows of it is, of which there is something.
#[track_caller]
pub fn shows<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> Rect {
    let places = window.app().places().filter(|it| it.0 == id);
    let shown = places.map(|it| it.1);
    let shown = shown.filter(|it| it.width() >= 1.0 && it.height() >= 1.0);
    let shown = shown.reduce(|all, it| all.join(it));
    shown.unwrap_or_else(|| panic!("nothing of {id:?} shows"))
}

/// Where it is, with what of it is out of view.
#[track_caller]
pub fn extent<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> Rect {
    let own = window.app().extent(id);
    own.unwrap_or_else(|| panic!("{id:?} isn't drawn"))
}

/// Whether nothing shows of what the page declares, as of what was scrolled away.
///
/// # Panics
///
/// If the page doesn't declare it.
#[track_caller]
pub fn is_away<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> bool {
    let declared = window.app().page().find(id);
    assert!(declared.is_some(), "{id:?} isn't on the page");
    let mut places = window.app().places().filter(|it| it.0 == id);
    places.all(|(_, it, _)| it.width() < 1.0 || it.height() < 1.0)
}

/// Whether it isn't there at all: neither on the page nor drawn.
pub fn is_gone<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> bool {
    window.app().page().find(id).is_none() && window.app().extent(id).is_none()
}

/// The name that the page declares for a region, or `None` where it declares none.
pub fn declared<F: Feed>(window: &Window<Screen<F>>, region: Region) -> Option<String> {
    let found = window.app().page().find(&Id::Region(region));
    found.map(|it| it.name)
}

/// What an accessibility tool was told of a control or a region, or `None` where that isn't in its tree.
pub fn heard<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> Option<Node> {
    window.told(|heard| heard.nodes.get(&node_id(id)).map(|it| Node::clone(it)))
}

/// What a tool reads of a region's words: its value, or its name where it has none.
pub fn words<F: Feed>(window: &Window<Screen<F>>, region: Region) -> Option<String> {
    let node = heard(window, &Id::Region(region))?;
    node.value.or(node.label)
}

/// Panics unless a control is in view as the contract asks of what has the focus: whole, or its start where it is higher
/// than its view.
#[track_caller]
pub fn in_view<F: Feed>(window: &Window<Screen<F>>, id: &Id) {
    shows_whole(window, id).unwrap_or_else(|why| panic!("{id:?}: {why}"));
}

/// Panics if anything lies over something else, by the contract's rule.
#[track_caller]
pub fn apart<F: Feed>(window: &Window<Screen<F>>, case: &str) {
    let found = overlaps(window);
    assert!(found.is_empty(), "{case}: {found:#?}");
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
