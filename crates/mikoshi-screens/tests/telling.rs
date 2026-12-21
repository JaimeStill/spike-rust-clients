//! What the screen tells a person, and where an accessibility tool hears it: what happened, as a polite status
//! that each Event makes anew; the notices, followed and dismissed in the window; and what holds, as a banner.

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
