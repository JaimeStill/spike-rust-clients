//! A feed of the state alone, answered at once, and a window over it.

pub mod reader;

use mikoshi_domain::error::Error;
use mikoshi_domain::time::{Timestamp, Zone};
use mikoshi_fixture::answers::problem;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_screens::{Feed, Screen};
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::focus::{InHeader, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request, Source};
use mikoshi_state::settings::{self, Layout, Setting, Settings, TextSize};
use mikoshi_state::state::{Event, Start, State};
use native_catalog::Themes;
use native_components::tokens::Scheme;
use native_contract::{Driver, Mark, Painted, Watched, overlaps, shows_whole};
use native_core::error::Error as ServiceError;
use native_frame::App as _;
use native_headless::Window;
use native_interface::aria::{Action, Node, NodeId};
use native_interface::{Key, Kind, Modifiers, node_id};
use native_surface::Rect;

/// A window over the state alone, with its service.
pub type Shown<S = Answers> = Window<Screen<Bare<S>>>;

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

/// A service of a test's own, which answers what the state asks for, or leaves it waiting.
pub trait Service {
    fn answer(&mut self, request: &Request) -> Option<Answer>;
    /// Called as a command is about to run.
    fn hear(&mut self) {}
}

/// One that keeps nothing.
pub type Answers = fn(&Request) -> Option<Answer>;

impl Service for Answers {
    fn answer(&mut self, request: &Request) -> Option<Answer> {
        self(request)
    }
}

/// The state, answered by `answer` at once.
pub struct Bare<S = Answers> {
    pub state: State,
    pub answer: S,
    /// Whether each command run tells something too.
    pub is_chatty: bool,
    /// What time it is, which stands still but for a test that moves it.
    pub now: Timestamp,
}

impl<S: Service> Feed for Bare<S> {
    fn state(&self) -> &State {
        &self.state
    }

    fn now(&self) -> Timestamp {
        self.now
    }

    fn run(&mut self, command: Command) -> Result<(), Refusal> {
        self.answer.hear();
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
        self.state
            .settle_with(|request| self.answer.answer(request));
    }

    fn events(&mut self) -> Vec<Event> {
        self.state.events()
    }
}

impl<S: Service> Bare<S> {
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

/// The name that the page declares for a region, or its texts, each on a line, or `None` where it declares none.
pub fn declared<F: Feed>(window: &Window<Screen<F>>, region: Region) -> Option<String> {
    let found = window.app().page().find(&Id::Region(region))?;
    let read = found.node().whole_value();
    Some(read.unwrap_or_else(|| found.name.into()))
}

/// What an accessibility tool was told of a control or a region, or `None` where that isn't in its tree.
pub fn heard<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> Option<Node> {
    window.told(|heard| heard.nodes.get(&node_id(id)).map(|it| Node::clone(it)))
}

/// What a tool reads of a region's words: its value, or its name where it has none.
pub fn words<F: Feed>(window: &Window<Screen<F>>, region: Region) -> Option<String> {
    let node = heard(window, &Id::Region(region))?;
    node.value.or(node.label).map(Into::into)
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

/// A start at a place, with letters of this size. How wide the window is the screen tells the state itself.
pub fn start(location: Location, text: TextSize) -> Start {
    let mut start = Start {
        opens_copies: true,
        location,
        ..Start::in_zone(Zone::UTC)
    };
    start.left.settings = Settings::default().with(Setting::TextSize(text));
    start
}

/// A window of this size at rest, over what this service answers.
pub fn open_at<S: Service>(start: Start, answer: S, size: (f32, f32)) -> Shown<S> {
    let mut window = opening_at(start, answer, size, (themes(), Scheme::Light));
    window.rest();
    window
}

pub fn open(start: Start, answer: Answers, width: f32) -> Shown {
    open_at(start, answer, (width, HEIGHT))
}

/// The same, with these sets.
pub fn open_with(start: Start, answer: Answers, width: f32, themes: Themes) -> Shown {
    let mut window = opening(start, answer, width, themes);
    window.rest();
    window
}

/// The same, after its first frame, before it settles.
pub fn opening(start: Start, answer: Answers, width: f32, themes: Themes) -> Shown {
    opening_at(start, answer, (width, HEIGHT), (themes, Scheme::Light))
}

/// The same, over what this service answers, in a window of this size, where the system prefers this scheme.
pub fn opening_at<S: Service>(
    start: Start,
    answer: S,
    size: (f32, f32),
    (themes, scheme): (Themes, Scheme),
) -> Shown<S> {
    let feed = Bare {
        state: State::new(start),
        answer,
        is_chatty: false,
        now: "2026-12-19T16:03:00Z".parse().unwrap(),
    };
    let mut window: Window<_> = Window::open(size, Watched::new(Screen::new(feed, themes, scheme)));
    window.frame();
    window
}

const HEIGHT: f32 = 720.0;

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

/// What the screen shows.
pub fn state<F: Feed>(window: &Window<Screen<F>>) -> &State {
    window.app().app.state()
}

/// Shows a frame, and those that the window asks for after it, until it rests.
#[track_caller]
pub fn rest<F: Feed>(window: &mut Window<Screen<F>>) {
    window.frame();
    asked(window);
}

/// Shows the frames that the window asks for, until it rests. It gives none that wasn't asked for: what is right only a
/// frame later is wrong for a person, who sees no such frame.
///
/// While a message is sent or answered a window never rests, for its indicator moves. It is given one frame then, if it asks.
#[track_caller]
fn asked<F: Feed>(window: &mut Window<Screen<F>>) {
    let mut listens = state(window).listens().into_iter();
    if !listens.any(|it| matches!(it.source, Source::Message(..) | Source::Decisions(..))) {
        window.rest();
    } else if !window.is_resting() {
        window.frame();
    }
}

/// Presses a key, which takes a frame for each of its two ways, and shows what comes of it.
#[track_caller]
pub fn press<F: Feed>(window: &mut Window<Screen<F>>, key: Key) {
    window.press(key, Modifiers::NONE);
    asked(window);
}

/// Has the focus at a control that Tab stops at, whatever the way there: see [`native_contract::go_to`].
#[track_caller]
pub fn go_to<F: Feed>(window: &mut Window<Screen<F>>, id: &Id) {
    native_contract::go_to(window, id);
    asked(window);
}

/// Gives the focus to a control as an accessibility tool does, whether or not Tab stops at it.
#[track_caller]
pub fn focus_on<F: Feed>(window: &mut Window<Screen<F>>, id: &Id) {
    window.ask(Action::Focus, node_id(id));
    rest(window);
    assert_eq!(window.app().focus(), Some(id));
}

/// Goes to a control by Tab alone, for a test that is about the way there.
///
/// # Panics
///
/// If more than a hundred don't come to it.
#[track_caller]
pub fn tab_to<F: Feed>(window: &mut Window<Screen<F>>, id: &Id) {
    tab_until(window, |at| at == id);
}

/// The same, to the first control that is meant. It stays where it is if that is.
#[track_caller]
pub fn tab_until<F: Feed>(window: &mut Window<Screen<F>>, is_it: impl Fn(&Id) -> bool) {
    for _ in 0..100 {
        if window.app().focus().is_some_and(&is_it) {
            return;
        }
        window.tab(false);
        rest(window);
    }
    let focus = window.app().focus();
    panic!("Tab doesn't come there, and is at {focus:?}");
}

/// The actions of the bar that shows, in order: those that show, each by its control, and those in its menu, each by its word,
/// with why it can't be used where that is so.
pub fn actions<F: Feed>(window: &Window<Screen<F>>) -> (Vec<Id>, Vec<(String, Option<String>)>) {
    let is_it = |id: &Id| {
        matches!(
            id,
            Id::View(
                InView::Begin(_)
                    | InView::Save
                    | InView::OpenCopy
                    | InView::Citations
                    | InView::Answers
                    | InView::Rename
                    | InView::Delete
            )
        )
    };
    let page = window.app().page();
    let shown = page.ids().into_iter().map(|(_, id)| id).filter(is_it);
    let menu = page.find(&Id::More).map(|it| it.kind);
    let menu = match &menu {
        Some(Kind::Menu { options }) => {
            let each = options
                .iter()
                .map(|it| (it.name.clone(), it.refused.clone()));
            each.collect()
        }
        _ => Vec::new(),
    };
    (shown.collect(), menu)
}

/// Does an action of the bar by the keyboard, where it shows, or by its `word` in the menu.
#[track_caller]
pub fn act<F: Feed>(window: &mut Window<Screen<F>>, id: &Id, word: &str) {
    let (shown, menu) = actions(window);
    if shown.contains(id) {
        go_to(window, id);
        press(window, Key::Enter);
        return;
    }
    let at = menu.iter().position(|(own, _)| own == word);
    let at = at.unwrap_or_else(|| panic!("{word} is neither in the bar nor in its menu: {menu:?}"));
    go_to(window, &Id::More);
    press(window, Key::Enter);
    for _ in 0..at {
        press(window, Key::Down);
    }
    press(window, Key::Enter);
}

/// Does what a control of the header does, by the pointer: on it, or on the button or the menu that has it where the header
/// has no room.
#[track_caller]
pub fn press_in_header<F: Feed>(window: &mut Window<Screen<F>>, control: InHeader) {
    let own = Id::Header(control);
    let stands = window.app().page().find(&own).is_some();
    let at = match control {
        _ if stands => own,
        InHeader::Search => Id::ShowSearch,
        _ => Id::HeaderMenu,
    };
    window.click(whole(window, &at).center());
    rest(window);
    if at == Id::HeaderMenu {
        let_click_pass(window);
        let row = text_with(window, control.name()).unwrap_or_else(|| panic!("no {control:?}"));
        window.click(row.rect.center());
        rest(window);
    }
}

/// The texts that the last frame painted, in order, but for those in fields.
pub fn texts<F: Feed>(window: &Window<Screen<F>>) -> impl Iterator<Item = &Painted> {
    window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Text(text) => Some(text),
        _ => None,
    })
}

/// How many icons are drawn in the place of a row. Only a list of things of several kinds has any: in another they would say
/// the same on every row.
#[track_caller]
pub fn icons_in<F: Feed>(window: &Window<Screen<F>>, row: &Id) -> usize {
    let place = whole(window, row);
    let mut count = 0;
    for mark in window.app().marks() {
        match mark {
            // What is under a dialog isn't seen there.
            Mark::Fill(over, color) if color.parts()[3] == 255 && over.cut(&place) == place => {
                count = 0;
            }
            Mark::Path(path, ..) => {
                let bounds = path.bounds();
                count += usize::from(bounds.is_some_and(|it| place.contains(it.center())));
            }
            _ => {}
        }
    }
    count
}

/// Where a text is painted that is these words, and no more.
pub fn painted<F: Feed>(window: &Window<Screen<F>>, words: &str) -> Option<Rect> {
    texts(window).find(|it| it.text == words).map(|it| it.rect)
}

/// The first text painted that has these words in it.
pub fn text_with<'a, F: Feed>(window: &'a Window<Screen<F>>, words: &str) -> Option<&'a Painted> {
    texts(window).find(|it| it.text.contains(words))
}

/// Whether a text that has these words in it is painted.
pub fn says<F: Feed>(window: &Window<Screen<F>>, words: &str) -> bool {
    text_with(window, words).is_some()
}

/// Has the focus on the way to what shows, where a person arrives.
pub fn to_the_path(window: &mut Shown) {
    focus_on(window, &Id::View(InView::Top));
}

/// How a person or a tool presses a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Pointer,
    Finger,
    Key,
    Tool,
}

/// Has the parts of the window stand as in this layout, as the settings do. The next frame shows it.
pub fn lay_out<F: Feed>(window: &mut Window<Screen<F>>, layout: Layout) {
    let set = settings::Command::Set(Setting::Layout(layout));
    window.app_mut().app.ask(Command::Settings(set));
}

/// Lets the time pass in which a press on what has just come to do something else is for nothing, where a page
/// [names it](native_interface::Page::alternate): a person sees that first.
pub fn let_turn<S: Service>(window: &mut Shown<S>) {
    for _ in 0..10 {
        window.frame();
    }
}

/// Lets the time pass in which a second press on the same control is that of a double click.
pub fn let_click_pass<F: Feed>(window: &mut Window<Screen<F>>) {
    for _ in 0..60 {
        window.frame();
    }
}

/// Panics unless what presses a control as `change` makes it do something else does nothing, and the next press, a moment later, does what it
/// says by then: by each way there is to press it, begun before the change and, but for a key's, after it, with a frame since
/// or none. `read` says what a press can change.
#[track_caller]
pub fn a_press_is_for_what_it_did<S: Service>(
    open: impl Fn() -> Shown<S>,
    id: &Id,
    change: impl Fn(&mut Shown<S>),
    read: impl Fn(&mut Shown<S>) -> String,
) {
    let half = |window: &mut Shown<S>, way: Way, is_down: bool| {
        let at = whole(window, id).center();
        match way {
            Way::Pointer => {
                window.point(at);
                window.button(at, false, is_down);
            }
            Way::Finger => window.finger(at, is_down),
            Way::Key => window.key(Key::Space, Modifiers::NONE, is_down),
            Way::Tool if is_down => window.ask(Action::Click, node_id(id)),
            Way::Tool => {}
        }
    };
    let mut wrong = Vec::new();
    for way in [Way::Pointer, Way::Finger, Way::Key, Way::Tool] {
        // How many frames show what it does now before the press ends, where it began before that.
        for begun in [None, Some(0), Some(1)] {
            if begun.is_some() && matches!(way, Way::Key | Way::Tool) {
                continue;
            }
            let mut window = open();
            native_contract::go_to(&mut window, id);
            rest(&mut window);
            let before = read(&mut window);
            if begun.is_some() {
                half(&mut window, way, true);
                window.frame();
            }
            change(&mut window);
            let changed = read(&mut window);
            assert_ne!(before, changed, "{id:?} does the same as before");
            match begun {
                Some(frames) => (0..frames).for_each(|_| window.frame()),
                None => half(&mut window, way, true),
            }
            half(&mut window, way, false);
            rest(&mut window);
            let done = read(&mut window);
            if done != changed {
                wrong.push(format!("{way:?}, begun: {begun:?}: {changed} is {done}"));
                continue;
            }
            let_turn(&mut window);
            for is_down in [true, false] {
                half(&mut window, way, is_down);
                window.frame();
            }
            rest(&mut window);
            assert_ne!(
                read(&mut window),
                changed,
                "{way:?}, begun: {begun:?}: the next"
            );
        }
    }
    assert!(wrong.is_empty(), "{id:?}: {wrong:#?}");
}

/// Whether the outline of what has the keyboard shows around a control.
pub fn has_ring<F: Feed>(window: &Window<Screen<F>>, id: &Id) -> bool {
    let around = extent(window, id);
    let is_near = |one: f32, other: f32| (one - other).abs() <= 6.0;
    let mut marks = window.app().marks().iter();
    marks.any(|mark| match mark {
        Mark::Edge(at, wide, ..) => {
            *wide > 1.5
                && is_near(at.left, around.left)
                && is_near(at.top, around.top)
                && is_near(at.right, around.right)
                && is_near(at.bottom, around.bottom)
        }
        _ => false,
    })
}

/// The service, which shows no session.
fn no_session(request: &Request, status: u16, why: &str) -> Option<Answer> {
    let (_, body) = problem(status, why, "");
    let error = Error::Service(ServiceError::Refused(serde_json::from_str(&body).unwrap()));
    matches!(request, Request::Session(..)).then(|| request.failed(error))
}

pub fn barred(request: &Request) -> Option<Answer> {
    no_session(request, 403, "this key may not read it")
}

pub fn deleted(request: &Request) -> Option<Answer> {
    no_session(request, 404, "there is no such session")
}

/// The same for now alone.
pub fn busy(request: &Request) -> Option<Answer> {
    no_session(request, 503, "it is being restarted")
}

/// Holds the button that reads something again to what it says: `name`, or that it tries already, which is told of it too. A press on it works all
/// the same.
#[track_caller]
pub fn tries_again<F: Feed>(window: &Window<Screen<F>>, id: &Id, name: &str, tries: bool) {
    let page = window.app().page();
    let own = page.find(id).unwrap_or_else(|| panic!("no {id:?}"));
    let says = if tries { "Trying again\u{2026}" } else { name };
    assert_eq!((own.name.as_ref(), &own.refused), (says, &None));
    let is_told = own
        .about
        .is_some_and(|it| it.starts_with("It is being read again."));
    assert_eq!(is_told, tries);
}
