//! What the screen tells a person, and where an accessibility tool hears it: what happened, as a polite status
//! that each Event makes anew; the notices, followed and dismissed in the window; and what holds, as a banner.

use crate::support::{self, Shown, open, rest, silent};
use crate::tree;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::time::Zone;
use mikoshi_screens::Feed;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, NoticeKey, Refusal};
use mikoshi_state::focus::InNotices;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard as Listened, Request, Source};
use mikoshi_state::state::Start;
use native_contract::{Driver, Heard};
use native_core::error::{Distrust, Error as ServiceError, Unlogged};
use native_core::problem::Problem;
use native_frame::App as _;
use native_interface::aria::{Live, Role};
use native_interface::{Key, Modifiers};
use native_surface::adapter::HeardNode;

/// The nodes an accessibility tool knows, of a role, now in the tree.
fn of_role(heard: &Heard, role: Role) -> Vec<HeardNode> {
    let mut nodes: Vec<HeardNode> = heard
        .nodes
        .values()
        .filter(|node| node.role == role)
        .cloned()
        .collect();
    nodes.sort_by_key(|node| node.label.as_deref().map(str::to_owned));
    nodes
}

fn labels(nodes: &[HeardNode]) -> Vec<String> {
    nodes
        .iter()
        .map(|node| node.label.as_deref().unwrap_or_default().to_owned())
        .collect()
}

/// Where no view says how it stands, so that what is heard is told of what happened alone.
fn quiet() -> Start {
    Start {
        location: Location::read("/nowhere/at/all"),
        ..Start::in_zone(Zone::UTC)
    }
}

#[test]
fn what_happened_is_told_politely_and_the_same_told_again_is_heard_again() {
    let mut window = open(quiet(), silent, 1280.0);
    let statuses = |window: &Shown| {
        window.told(|heard| {
            let nodes = of_role(heard, Role::Status);
            let ids: Vec<_> = heard
                .nodes
                .iter()
                .filter(|(_, node)| node.role == Role::Status)
                .map(|(id, _)| *id)
                .collect();
            (
                labels(&nodes),
                nodes.iter().map(|node| node.live).collect::<Vec<_>>(),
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
    rest(&mut window);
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
    rest(&mut window);
    let (said, _, again) = statuses(&window);
    assert_eq!(said, ["a.toml: not TOML"]);
    assert_ne!(
        first, again,
        "told again in the same node, which a tool doesn't tell"
    );
}

/// What happened needn't be so any more a while later, and a page that a tool reads would still say it.
#[test]
fn what_happened_is_told_for_ten_seconds_and_goes_by_itself() {
    let mut window = open(quiet(), silent, 1280.0);
    let said = |window: &Shown| window.told(|heard| labels(&of_role(heard, Role::Status)));
    let tell = |window: &mut Shown| {
        let feed = window.app_mut().app.feed_mut();
        feed.tell_of_look(None);
        feed.tell_of_look(Some("a.toml: not TOML".to_owned()));
        rest(window);
        let ids = window.app().page().ids().into_iter();
        ids.map(|(_, id)| id).find(|id| matches!(id, Id::Said(_)))
    };
    let first = tell(&mut window);
    assert_eq!(said(&window), ["a.toml: not TOML"]);
    // A frame is 16 ms here.
    let mut frames = 0;
    while said(&window) == ["a.toml: not TOML"] {
        assert!(window.wakes().is_some(), "nothing wakes it to end that");
        assert!(frames < 1000, "it stays");
        window.frame();
        frames += 1;
    }
    assert!((615..=635).contains(&frames), "{frames}");
    assert_eq!(said(&window), [""; 0]);
    assert!(window.wakes().is_none(), "it rests");
    // The same again is another, though none is told between them.
    let second = tell(&mut window);
    assert_eq!(said(&window), ["a.toml: not TOML"]);
    assert!(first.is_some() && second.is_some());
    assert_ne!(first, second);
}

/// A window with one notice of the look's, its list open.
fn with_a_notice(width: f32) -> Shown {
    let mut window = open(Start::in_zone(Zone::UTC), silent, width);
    let feed = window.app_mut().app.feed_mut();
    feed.tell_of_look(Some(
        "a.toml: not TOML; the default set stands in".to_owned(),
    ));
    assert_eq!(feed.run(Command::ToggleNotices), Ok(()));
    rest(&mut window);
    window
}

/// The notices' region as a tool reads it: its name, and its children's roles and names.
fn notices_heard(window: &Shown) -> Option<(String, Vec<(Role, String)>)> {
    window.told(|heard| {
        let (_, region) = heard
            .nodes
            .iter()
            .find(|(_, node)| node.role == Role::Region)?;
        let children = region.children.iter().filter_map(|id| {
            let node = heard.nodes.get(id)?;
            Some((
                node.role,
                node.label.as_deref().unwrap_or_default().to_owned(),
            ))
        });
        Some((
            region.label.as_deref().unwrap_or_default().to_owned(),
            children.collect(),
        ))
    })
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
        for part in [InNotices::Follow, InNotices::Dismiss].map(|it| it(NoticeKey::Look)) {
            let place = window.app().whole(&Id::Notice(part.clone()));
            assert!(place.is_some(), "{part:?} is cut at {width}");
        }
    }
}

#[test]
fn a_notice_is_dismissed_by_keyboard_and_stays_dismissed() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    window
        .app_mut()
        .app
        .feed_mut()
        .tell_of_look(Some(SAID.to_owned()));
    rest(&mut window);
    let before = window
        .app()
        .focus()
        .cloned()
        .unwrap_or_else(|| panic!("no focus"));
    // The bell's key opens the list on the notice's link, and Tab goes on to its button.
    window.press(Key::Char('n'), Modifiers::NONE);
    window.rest();
    assert_eq!(
        window.app().focus(),
        Some(&Id::Notice(InNotices::Follow(NoticeKey::Look)))
    );
    window.tab(false);
    window.frame();
    assert_eq!(
        window.app().focus(),
        Some(&Id::Notice(InNotices::Dismiss(NoticeKey::Look)))
    );
    window.press(Key::Enter, Modifiers::NONE);
    window.rest();
    assert!(window.app().app.state().notices().is_empty());
    assert_eq!(
        notices_heard(&window).map(|it| it.0).as_deref(),
        Some("No notices")
    );
    // With none left, the focus is on the bell, and Escape closes the list and leaves it there, as the web's
    // popover does: the focus wasn't in the list.
    let bell = Id::Header(mikoshi_state::focus::InHeader::Notices);
    assert_eq!(window.app().focus(), Some(&bell));
    window.press(Key::Escape, Modifiers::NONE);
    window.rest();
    assert!(!window.app().app.state().shows_notices());
    assert_eq!(window.app().focus(), Some(&bell));
    assert_ne!(before, bell);

    // Told again of the same, it isn't news.
    window
        .app_mut()
        .app
        .feed_mut()
        .tell_of_look(Some(SAID.to_owned()));
    rest(&mut window);
    assert!(
        window.app().app.state().notices().is_empty(),
        "a dismissed notice came back"
    );
}

#[test]
fn a_notice_is_dismissed_by_pointer() {
    let mut window = with_a_notice(390.0);
    let place = support::whole(&window, &Id::Notice(InNotices::Dismiss(NoticeKey::Look)));
    window.click(place.center());
    window.rest();
    assert!(window.app().app.state().notices().is_empty());
}

#[test]
fn what_is_wrong_with_the_look_leads_to_the_settings() {
    let mut window = with_a_notice(1280.0);
    let place = support::whole(&window, &Id::Notice(InNotices::Follow(NoticeKey::Look)));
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
pub fn lose(window: &mut Shown, detail: &str) {
    lose_by(window, ServiceError::Network(detail.to_owned()));
}

fn lose_by(window: &mut Shown, error: ServiceError) {
    let state = &mut window.app_mut().app.feed_mut().state;
    let mut listens = state.listens().into_iter();
    let events = listens.find(|it| it.source == Source::Events);
    let events = events.unwrap_or_else(|| panic!("nothing listens"));
    let error = Error::Service(error);
    state.hear(&events, Listened::Events(Told::Lost(error)));
    rest(window);
}

/// The listening has the service again, and missed nothing.
pub fn find_again(window: &mut Shown) {
    let state = &mut window.app_mut().app.feed_mut().state;
    let mut listens = state.listens().into_iter();
    let events = listens.find(|it| it.source == Source::Events);
    let events = events.unwrap_or_else(|| panic!("nothing listens"));
    let back = Told::Connected { missed: false };
    state.hear(&events, Listened::Events(back));
    rest(window);
}

/// The nodes of a role with their name, politeness, and description.
fn told_of(window: &Shown, role: Role) -> Vec<(String, Option<Live>, Option<String>)> {
    window.told(|heard| {
        let nodes = of_role(heard, role);
        let told = nodes.iter().map(|node| {
            let about = node.description.as_deref().map(str::to_owned);
            (
                node.label.as_deref().unwrap_or_default().to_owned(),
                node.live,
                about,
            )
        });
        told.collect()
    })
}

#[test]
fn a_service_out_of_reach_is_told_at_once_in_the_main_pane_at_every_width() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        assert_eq!(told_of(&window, Role::Alert), [], "at {width}");
        lose(&mut window, "connection refused");
        let alerts = told_of(&window, Role::Alert);
        let [(said, live, about)] = &alerts[..] else {
            panic!("at {width}, alerts: {alerts:?}");
        };
        assert!(said.starts_with("Live updates have stopped."), "{said}");
        assert_eq!(*live, Some(Live::Assertive));
        let about = about.as_deref().unwrap_or_default();
        // What it means in our words, and only then what the library said of it.
        let why = "Why: The connection to the service failed. connection refused";
        assert!(about.starts_with(why), "{about}");
        let banner = window.app().whole(&Id::Region(Region::Unreachable));
        assert!(banner.is_some(), "it is cut at {width}");

        // Trying again, and failing for another reason, tells the reason and doesn't say it all again.
        let ids = |window: &Shown| {
            window.told(|heard| {
                let alerts = heard.nodes.iter().filter(|(_, it)| it.role == Role::Alert);
                let alerts = alerts.map(|(id, node)| {
                    let about = node.description.as_deref().map(str::to_owned);
                    ((*id, node.label.as_deref().map(str::to_owned)), about)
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

/// It isn't a connection that broke: what the client tries by itself doesn't help, so what a person can do is said.
#[test]
fn a_certificate_that_the_system_refuses_is_said_with_what_to_do_whole_at_every_width() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let refused = ServiceError::Untrusted {
            why: Distrust::UnknownAuthority,
            detail: Unlogged("invalid peer certificate: UnknownIssuer".to_owned()),
        };
        lose_by(&mut window, refused.clone());
        let alerts = told_of(&window, Role::Alert);
        let [(said, _, about)] = &alerts[..] else {
            panic!("at {width}, alerts: {alerts:?}");
        };
        assert_eq!(*said, Error::Service(refused).to_string());
        assert!(said.contains("Ask whoever runs the service"), "{said}");
        let why = "Why: invalid peer certificate: UnknownIssuer";
        assert_eq!(about.as_deref(), Some(why));
        let banner = window.app().whole(&Id::Region(Region::Unreachable));
        assert!(banner.is_some(), "it is cut at {width}");
    }
}

/// As behind a proxy that has no room for a stream and passes every read, and where the service itself has none. What was
/// just read shows beside it, so it can't say that the service is out of reach.
#[test]
fn a_service_that_answers_and_refuses_the_stream_is_said_to_have_stopped_telling() {
    let full = br#"{"title":"Service Unavailable","detail":"it serves 8 streams already"}"#;
    for (kind, body, why) in [
        ("text/html", &b"<h1>503</h1>"[..], "HTTP 503"),
        (
            "application/problem+json",
            full,
            "it serves 8 streams already",
        ),
    ] {
        let mut window = open(Start::in_zone(Zone::UTC), tree::answer, 1280.0);
        let refused = Problem::from_answer(503, "Service Unavailable", kind, body);
        lose_by(&mut window, ServiceError::Refused(refused));
        let alerts = told_of(&window, Role::Alert);
        let [(said, _, about)] = &alerts[..] else {
            panic!("alerts: {alerts:?}");
        };
        assert_eq!(
            said,
            "Live updates have stopped. The client tries again by itself; what shows may be out of date."
        );
        let about = about.as_deref().unwrap_or_default();
        assert!(about.starts_with("Why: ") && about.contains(why), "{about}");
        let state = &window.app_mut().app.feed_mut().state;
        assert!(state.path().shown().is_some(), "the reads are answered");
    }
}

#[test]
fn a_client_that_only_reads_says_so_at_launch_and_its_writes_say_why() {
    let start = Start {
        is_read_only: true,
        ..quiet()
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
        let banner = window.app().whole(&Id::Region(Region::ReadOnly));
        assert!(banner.is_some(), "it is cut at {width}");
    }
    // At a context, whose actions there are.
    let location = Location::HOME;
    let window = open(Start { location, ..start }, silent, 1280.0);
    let create = window.told(|heard| {
        let buttons = heard.nodes.values().filter(|it| it.role == Role::Button);
        let mut found = buttons.filter(|it| it.label.as_deref() == Some("New context"));
        found
            .next()
            .map(|it| (it.disabled, it.description.as_deref().map(str::to_owned)))
    });
    let why = Refusal::ReadOnly.to_string();
    assert_eq!(create, Some((true, Some(why))));
}

#[test]
fn each_dismiss_says_which_notice_it_takes_away() {
    let mut window = with_a_notice(1280.0);
    window.rest();
    let dismiss = window.told(|heard| {
        let buttons = heard.nodes.values().filter(|it| it.role == Role::Button);
        let mut found = buttons.filter(|it| it.label.as_deref() == Some("Dismiss"));
        found
            .next()
            .and_then(|it| it.description.as_deref().map(str::to_owned))
    });
    assert_eq!(dismiss.as_deref(), Some(SAID));
}

#[test]
fn two_things_told_within_one_frame_are_both_heard() {
    let mut window = open(quiet(), silent, 1280.0);
    let screen = &mut window.app_mut().app;
    screen.feed_mut().tell_of_look(Some("first".to_owned()));
    screen.ask(Command::Reload);
    screen.feed_mut().tell_of_look(None);
    screen.feed_mut().tell_of_look(Some("second".to_owned()));
    screen.ask(Command::Reload);
    rest(&mut window);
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
        ..Start::in_zone(Zone::UTC)
    };
    let mut window = open(start, silent, 1280.0);
    let refusals = |window: &Shown| {
        window.told(|heard| {
            let alerts = heard.nodes.iter().filter(|(_, it)| it.role == Role::Alert);
            let alerts =
                alerts.map(|(id, it)| (*id, it.label.as_deref().map(str::to_owned), it.live));
            alerts.collect::<Vec<_>>()
        })
    };
    let mut seen = Vec::new();
    for _ in 0..2 {
        window
            .app_mut()
            .app
            .ask(Command::Begin(mikoshi_state::command::Task::CreateContext));
        rest(&mut window);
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

/// What a typed letter's command tells comes once the frame's tree was told, so it is in the next one's, with what is told
/// as that begins.
#[test]
fn told_as_a_letter_is_typed_and_at_the_next_frames_start_are_both_heard() {
    let mut window = open(quiet(), silent, 1280.0);
    window.press(Key::Char('/'), Modifiers::NONE);
    window.rest();
    let screen = &mut window.app_mut().app;
    screen.feed_mut().is_chatty = true;
    window.text("a");
    window.frame();
    let screen = &mut window.app_mut().app;
    screen.feed_mut().is_chatty = false;
    screen.feed_mut().tell_of_look(None);
    screen.feed_mut().tell_of_look(Some("third".to_owned()));
    window.frame();
    let said = told_of(&window, Role::Status).into_iter();
    assert_eq!(said.map(|it| it.0).collect::<Vec<_>>(), ["second third"]);
}

#[test]
fn told_at_a_frames_start_and_by_a_key_in_it_are_both_heard() {
    let mut window = open(quiet(), silent, 1280.0);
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
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let state = &mut window.app_mut().app.feed_mut().state;
        assert_eq!(state.run(Command::Reload), Ok(()));
        let error = Error::Service(ServiceError::Network(
            "a reason long enough to need more than one line at 390 pixels wide".to_owned(),
        ));
        state.settle_with(|request| match request {
            Request::Path(_) => Some(request.failed(error.clone())),
            _ => None,
        });
        rest(&mut window);
        let again = window.app().page().find(&Id::View(InView::Reload));
        let again = again.map(|it| (it.name, it.about));
        assert_eq!(
            again,
            Some(("Try again".into(), Some(error.to_string()))),
            "at {width}"
        );
        let place = window.app().whole(&Id::View(InView::Reload));
        assert!(place.is_some(), "it is cut at {width}");
    }
}

#[test]
fn where_the_state_asks_for_the_focus_the_toolkit_goes_at_once() {
    use mikoshi_state::focus::InHeader;
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    window.app_mut().app.ask(Command::EditSearch);
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Header(InHeader::Search)));
}
