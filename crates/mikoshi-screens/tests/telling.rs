//! What the screen tells a person, and where an accessibility tool hears it: what happened, as a polite status
//! that each Event makes anew; the notices, followed and dismissed in the window; and what holds, as a banner.

use mikoshi_domain::error::Error;
use mikoshi_domain::events::Heard as Told;
use mikoshi_screens::screen::{Id, InNotice, Region};
use mikoshi_screens::{Feed, Screen};
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::focus::Focus;
use mikoshi_state::request::{Answer, Heard as Listened, Request, Source};
use mikoshi_state::settings::Offered;
use mikoshi_state::state::{Start, State};
use native_components::Themes;
use native_own::Window;
use native_sdk::error::Error as ServiceError;
use native_toolkit::App as _;
use native_toolkit::accesskit::{Live, Node, Role};
use native_toolkit::contract::{Driver, Heard, Watched};
use native_toolkit::router::{Key, Modifiers};

/// The state, answered by `answer` at once.
struct Bare {
    state: State,
    answer: fn(&Request) -> Option<Answer>,
    /// Whether each command run tells something too.
    is_chatty: bool,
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
        is_chatty: false,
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

/// Whether all of a place shows in a window this wide, and 720 high.
fn is_in_view(place: native_toolkit::Rect, width: f32) -> bool {
    let has_room = place.width() > 0.0 && place.height() > 0.0;
    has_room
        && place.left >= 0.0
        && place.top >= 0.0
        && place.right <= width
        && place.bottom <= 720.0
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
            assert!(is_in_view(place, width), "{part:?} is cut at {width}");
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
    window.rest();
    let before = window
        .app()
        .focus()
        .cloned()
        .unwrap_or_else(|| panic!("no focus"));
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
    // With none left, the focus is on the bell, and Escape goes back to where it was before the list opened.
    let bell = Id::Header(mikoshi_state::focus::InHeader::Notices);
    assert_eq!(window.app().focus(), Some(&bell));
    window.press(Key::Escape, Modifiers::NONE);
    window.rest();
    assert!(!window.app().app.state().shows_notices());
    assert_eq!(window.app().focus(), Some(&before));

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

/// The listening loses the service, for want of an answer that says `detail`.
fn lose(window: &mut Window<Screen<Bare>>, detail: &str) {
    let state = &mut window.app_mut().app.feed_mut().state;
    let mut listens = state.listens().into_iter();
    let events = listens.find(|it| it.source == Source::Events);
    let events = events.unwrap_or_else(|| panic!("nothing listens"));
    let error = Error::Service(ServiceError::Network(detail.to_owned()));
    state.hear(&events, Listened::Events(Told::Lost(error)));
    window.frame();
    window.rest();
}

/// The nodes of a role with their name, politeness, and description.
fn told_of(
    window: &Window<Screen<Bare>>,
    role: Role,
) -> Vec<(String, Option<Live>, Option<String>)> {
    window.told(|heard| {
        let nodes = of_role(heard, role);
        let told = nodes.iter().map(|node| {
            let about = node.description().map(str::to_owned);
            (
                node.label().unwrap_or_default().to_owned(),
                node.live(),
                about,
            )
        });
        told.collect()
    })
}

#[test]
fn a_service_out_of_reach_is_told_at_once_in_the_main_pane_at_every_width() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::default(), silent, width);
        assert_eq!(told_of(&window, Role::Alert), [], "at {width}");
        lose(&mut window, "connection refused");
        let alerts = told_of(&window, Role::Alert);
        let [(said, live, about)] = &alerts[..] else {
            panic!("at {width}, alerts: {alerts:?}");
        };
        assert!(said.starts_with("Can't reach the service."), "{said}");
        assert_eq!(*live, Some(Live::Assertive));
        let about = about.as_deref().unwrap_or_default();
        assert!(about.starts_with("Why: network error"), "{about}");
        let banner = place_of(&window, &Id::Region(Region::Unreachable));
        let banner = banner.unwrap_or_else(|| panic!("no banner drawn at {width}"));
        assert!(is_in_view(banner, width), "at {width}: {banner:?}");

        // Trying again, and failing for another reason, tells the reason and doesn't say it all again.
        let ids = |window: &Window<Screen<Bare>>| {
            window.told(|heard| {
                let alerts = heard
                    .nodes
                    .iter()
                    .filter(|(_, it)| it.role() == Role::Alert);
                let alerts = alerts.map(|(id, node)| {
                    let about = node.description().map(str::to_owned);
                    ((*id, node.label().map(str::to_owned)), about)
                });
                alerts.collect::<Vec<_>>()
            })
        };
        let before = ids(&window);
        lose(&mut window, "timed out");
        let after = ids(&window);
        let (told, about): (Vec<_>, Vec<_>) = after.into_iter().unzip();
        let (told_before, about_before): (Vec<_>, Vec<_>) = before.into_iter().unzip();
        assert_eq!(told, told_before, "at {width}");
        assert_ne!(about, about_before, "at {width}: the reason didn't change");
    }
}

#[test]
fn a_client_that_only_reads_says_so_at_launch_and_its_writes_say_why() {
    let start = Start {
        is_read_only: true,
        ..Start::default()
    };
    for width in [1280.0, 390.0] {
        let window = open(start.clone(), silent, width);
        let statuses = told_of(&window, Role::Status);
        let said: Vec<_> = statuses
            .iter()
            .map(|(said, live, _)| (said.as_str(), *live))
            .collect();
        assert_eq!(
            said,
            [(
                "Read only: this client looks at this service, and changes nothing there.",
                Some(Live::Polite)
            )],
            "at {width}"
        );
        let banner = place_of(&window, &Id::Region(Region::ReadOnly));
        assert!(
            banner.is_some_and(|it| is_in_view(it, width)),
            "at {width}: {banner:?}"
        );
    }
    let window = open(start, silent, 1280.0);
    let create = window.told(|heard| {
        let buttons = heard.nodes.values().filter(|it| it.role() == Role::Button);
        let mut found = buttons.filter(|it| it.label() == Some("New context"));
        found
            .next()
            .map(|it| (it.is_disabled(), it.description().map(str::to_owned)))
    });
    let why = Refusal::ReadOnly.to_string();
    assert_eq!(create, Some((true, Some(why))));
}

#[test]
fn each_dismiss_says_which_notice_it_takes_away() {
    let mut window = with_a_notice(1280.0);
    window.rest();
    let dismiss = window.told(|heard| {
        let buttons = heard.nodes.values().filter(|it| it.role() == Role::Button);
        let mut found = buttons.filter(|it| it.label() == Some("Dismiss"));
        found
            .next()
            .and_then(|it| it.description().map(str::to_owned))
    });
    assert_eq!(dismiss.as_deref(), Some(SAID));
}

#[test]
fn two_things_told_within_one_frame_are_both_heard() {
    let mut window = open(Start::default(), silent, 1280.0);
    let screen = &mut window.app_mut().app;
    screen.feed_mut().tell_of_look(Some("first".to_owned()));
    screen.ask(Command::Reload);
    screen.feed_mut().tell_of_look(None);
    screen.feed_mut().tell_of_look(Some("second".to_owned()));
    screen.ask(Command::Reload);
    window.frame();
    window.rest();
    let said: Vec<_> = told_of(&window, Role::Status)
        .into_iter()
        .map(|it| it.0)
        .collect();
    assert_eq!(said, ["first second"]);
}

#[test]
fn the_same_refusal_twice_is_heard_twice() {
    let start = Start {
        is_read_only: true,
        ..Start::default()
    };
    let mut window = open(start, silent, 1280.0);
    let refusals = |window: &Window<Screen<Bare>>| {
        window.told(|heard| {
            let alerts = heard
                .nodes
                .iter()
                .filter(|(_, it)| it.role() == Role::Alert);
            let alerts = alerts.map(|(id, it)| (*id, it.label().map(str::to_owned), it.live()));
            alerts.collect::<Vec<_>>()
        })
    };
    let mut seen = Vec::new();
    for _ in 0..2 {
        window
            .app_mut()
            .app
            .ask(Command::Begin(mikoshi_state::command::Task::CreateContext));
        window.frame();
        window.rest();
        let why = Refusal::ReadOnly.to_string();
        let told = refusals(&window);
        let [(id, said, live)] = &told[..] else {
            panic!("{told:?}");
        };
        assert_eq!(
            (said.as_deref(), *live),
            (Some(why.as_str()), Some(Live::Assertive))
        );
        seen.push(*id);
    }
    assert_ne!(
        seen[0], seen[1],
        "told again in the same node, which a tool doesn't tell"
    );
}

#[test]
fn told_at_a_frames_start_and_by_a_key_in_it_are_both_heard() {
    let mut window = open(Start::default(), silent, 1280.0);
    // What an answer brings, taken in at the frame's start; then a key in the same frame runs a command that tells
    // something too. The toolkit asks for the page before each key, so that can't be when a tree has been told.
    window
        .app_mut()
        .app
        .feed_mut()
        .tell_of_look(Some("first".to_owned()));
    window.app_mut().app.feed_mut().is_chatty = true;
    window.key(Key::Char('n'), Modifiers::NONE, true);
    window.frame();
    let said: Vec<_> = told_of(&window, Role::Status)
        .into_iter()
        .map(|it| it.0)
        .collect();
    assert_eq!(said, ["first second"]);
}

#[test]
fn a_view_that_failed_says_why_beside_a_try_again_that_fits_at_every_width() {
    use mikoshi_state::focus::InView;
    for width in [1280.0, 390.0] {
        let mut window = open(Start::default(), silent, width);
        let state = &mut window.app_mut().app.feed_mut().state;
        assert_eq!(state.run(Command::Reload), Ok(()));
        let error = Error::Service(ServiceError::Network(
            "a reason long enough to need more than one line at 390 pixels wide".to_owned(),
        ));
        state.settle_with(|request| match request {
            Request::Path(_) => Some(request.failed(error.clone())),
            _ => None,
        });
        window.frame();
        window.rest();
        let again = window.app().page().find(&Id::View(InView::Reload));
        let again = again.map(|it| (it.name, it.about));
        assert_eq!(
            again,
            Some(("Try again".to_owned(), Some(error.to_string()))),
            "at {width}"
        );
        let place = place_of(&window, &Id::View(InView::Reload));
        assert!(
            place.is_some_and(|it| is_in_view(it, width)),
            "at {width}: {place:?}"
        );
    }
}
