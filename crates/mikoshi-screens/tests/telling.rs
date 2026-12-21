//! What the screen tells a person, and where an accessibility tool hears it: what happened, as a polite status
//! that each Event makes anew; the notices, followed and dismissed in the window; and what holds, as a banner.

use mikoshi_screens::screen::{Id, InNotice};
use mikoshi_screens::{Feed, Screen};
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::focus::Focus;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::settings::Offered;
use mikoshi_state::state::{Start, State};
use native_components::Themes;
use native_own::Window;
use native_toolkit::accesskit::{Live, Node, Role};
use native_toolkit::contract::{Driver, Heard, Watched};
use native_toolkit::router::{Key, Modifiers};

/// The state, answered by `answer` at once.
struct Bare {
    state: State,
    answer: fn(&Request) -> Option<Answer>,
}

impl Feed for Bare {
    fn state(&self) -> &State {
        &self.state
    }

    fn run(&mut self, command: Command) -> Result<(), Refusal> {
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
fn silent(_: &Request) -> Option<Answer> {
    None
}

fn themes() -> Themes {
    Themes::read(Vec::new()).unwrap_or_else(|it| panic!("the shipped sets: {it}"))
}

fn open(start: Start, answer: fn(&Request) -> Option<Answer>, width: f32) -> Window<Screen<Bare>> {
    let feed = Bare {
        state: State::new(start),
        answer,
    };
    let mut window = Window::open(
        (width, 720.0),
        Watched::new(Screen::new(feed, themes(), false)),
    );
    window.frame();
    window.rest();
    window
}

/// The nodes an accessibility tool knows, of a role, now in the tree.
fn of_role(heard: &Heard, role: Role) -> Vec<Node> {
    let mut nodes: Vec<Node> = heard
        .nodes
        .values()
        .filter(|node| node.role() == role)
        .cloned()
        .collect();
    nodes.sort_by_key(|node| node.label().map(str::to_owned));
    nodes
}

fn labels(nodes: &[Node]) -> Vec<String> {
    nodes
        .iter()
        .map(|node| node.label().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn what_happened_is_told_politely_and_the_same_told_again_is_heard_again() {
    let mut window = open(Start::default(), silent, 1280.0);
    let statuses = |window: &Window<Screen<Bare>>| {
        window.told(|heard| {
            let nodes = of_role(heard, Role::Status);
            let ids: Vec<_> = heard
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Status)
                .map(|(id, _)| *id)
                .collect();
            (
                labels(&nodes),
                nodes.iter().map(Node::live).collect::<Vec<_>>(),
                ids,
            )
        })
    };
    assert_eq!(
        statuses(&window).0,
        Vec::<String>::new(),
        "nothing has happened"
    );

    window
        .app_mut()
        .app
        .feed_mut()
        .tell_of_look(Some("a.toml: not TOML".to_owned()));
    window.frame();
    window.rest();
    let (said, live, first) = statuses(&window);
    assert_eq!(said, ["a.toml: not TOML"]);
    assert_eq!(live, [Some(Live::Polite)]);

    // The same text again, after something else, is another node: a tool tells a node when it comes.
    window.app_mut().app.feed_mut().tell_of_look(None);
    window
        .app_mut()
        .app
        .feed_mut()
        .tell_of_look(Some("a.toml: not TOML".to_owned()));
    window.frame();
    window.rest();
    let (said, _, again) = statuses(&window);
    assert_eq!(said, ["a.toml: not TOML"]);
    assert_ne!(
        first, again,
        "told again in the same node, which a tool doesn't tell"
    );
}

/// A window with one notice of the look's, its list open.
fn with_a_notice(width: f32) -> Window<Screen<Bare>> {
    let mut window = open(Start::default(), silent, width);
    let feed = window.app_mut().app.feed_mut();
    feed.tell_of_look(Some(
        "a.toml: not TOML; the default set stands in".to_owned(),
    ));
    assert_eq!(feed.run(Command::ToggleNotices), Ok(()));
    window.frame();
    window.rest();
    window
}

/// The notices' region as a tool reads it: its name, and its children's roles and names.
fn notices_heard(window: &Window<Screen<Bare>>) -> Option<(String, Vec<(Role, String)>)> {
    window.told(|heard| {
        let (_, region) = heard
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Region)?;
        let children = region.children().iter().filter_map(|id| {
            let node = heard.nodes.get(id)?;
            Some((node.role(), node.label().unwrap_or_default().to_owned()))
        });
        Some((
            region.label().unwrap_or_default().to_owned(),
            children.collect(),
        ))
    })
}

fn place_of(window: &Window<Screen<Bare>>, id: &Id) -> Option<native_toolkit::Rect> {
    let mut places = window.app().places();
    places.find(|(it, _, _)| *it == id).map(|(_, rect, _)| rect)
}

const SAID: &str = "a.toml: not TOML; the default set stands in";

#[test]
fn a_notice_is_named_in_the_tree_with_its_link_and_its_dismiss_button() {
    for width in [1280.0, 390.0] {
        let window = with_a_notice(width);
        let heard = notices_heard(&window);
        let expected = (
            "Notices".to_owned(),
            vec![
                (Role::Link, SAID.to_owned()),
                (Role::Button, "Dismiss".to_owned()),
            ],
        );
        assert_eq!(heard, Some(expected), "at {width}");
        for part in [InNotice::Follow, InNotice::Dismiss] {
            let place = place_of(&window, &Id::Notice(0, part));
            let place = place.unwrap_or_else(|| panic!("{part:?} isn't drawn at {width}"));
            assert!(
                place.right <= width && place.left >= 0.0,
                "{part:?} is cut at {width}"
            );
        }
    }
}

#[test]
fn a_notice_is_dismissed_by_keyboard_and_stays_dismissed() {
    let mut window = open(Start::default(), silent, 1280.0);
    window
        .app_mut()
        .app
        .feed_mut()
        .tell_of_look(Some(SAID.to_owned()));
    window.frame();
    // The bell's key opens the list on the notice's link, and Tab goes on to its button.
    window.press(Key::Char('n'), Modifiers::NONE);
    window.rest();
    assert_eq!(window.app().focus(), Some(&Id::Notice(0, InNotice::Follow)));
    window.tab(false);
    window.frame();
    assert_eq!(
        window.app().focus(),
        Some(&Id::Notice(0, InNotice::Dismiss))
    );
    window.press(Key::Enter, Modifiers::NONE);
    window.rest();
    assert!(window.app().app.state().notices().is_empty());
    assert_eq!(
        notices_heard(&window).map(|it| it.0).as_deref(),
        Some("No notices")
    );

    // Told again of the same, it isn't news.
    window
        .app_mut()
        .app
        .feed_mut()
        .tell_of_look(Some(SAID.to_owned()));
    window.frame();
    window.rest();
    assert!(
        window.app().app.state().notices().is_empty(),
        "a dismissed notice came back"
    );
}

#[test]
fn a_notice_is_dismissed_by_pointer() {
    let mut window = with_a_notice(390.0);
    let place = place_of(&window, &Id::Notice(0, InNotice::Dismiss));
    let place = place.unwrap_or_else(|| panic!("Dismiss isn't drawn"));
    window.click(place.center());
    window.rest();
    assert!(window.app().app.state().notices().is_empty());
}

#[test]
fn what_is_wrong_with_the_look_leads_to_the_settings() {
    let mut window = with_a_notice(1280.0);
    let place = place_of(&window, &Id::Notice(0, InNotice::Follow));
    let place = place.unwrap_or_else(|| panic!("the link isn't drawn"));
    window.click(place.center());
    window.rest();
    let dialog = window
        .app()
        .app
        .state()
        .dialog()
        .map(|it| it.title().to_owned());
    assert_eq!(dialog.as_deref(), Some("Settings"));
}
