//! The layouts: which part stands beside which, the ways to the areas, and the list of every context's chats.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Answers, Shown, declared, go_to, open, painted, press, start};
use mikoshi_domain::contexts::Path;
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::id::ContextId;
use mikoshi_fixture::answers::{SHARE, context, root};
use mikoshi_fixture::chat::{Held, SESSION, conversation, numbered, session, transcript};
use mikoshi_screens::arrangement::{Arrangement, Placed, Takes, Way};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::area::Area;
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{Focus, InDialog, InPane, InView, Part};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::settings::{self, Layout, Setting, TextSize};
use native_contract::{Driver, Mark};
use native_core::page::{At, Page};
use native_frame::App;
use native_interface::Key;
use native_surface::Rect;

const WIDE: f32 = 1280.0;
const NARROW: f32 = 390.0;
const BOTH: [f32; 2] = [WIDE, NARROW];
/// How large the text is that a person who chose none has, and so an em.
const TEXT: f32 = 16.0;

/// A window at `path`, in the layout with a way to each area.
fn placed(path: &str, service: Answers, width: f32) -> Shown {
    let mut start = start(Location::read(path), TextSize::default());
    start.left.settings = start.left.settings.with(Setting::Layout(Layout::Places));
    open(start, service, width)
}

/// A new chat is for asking: what is done with the context that it is about is with the files, and nowhere in the chats.
#[test]
fn what_can_be_done_with_a_context_is_with_its_files_alone() {
    use crate::organize::{PSYOPS, id, opened};
    use mikoshi_state::focus::CONTEXT_TASKS;
    for (end, due) in [("", 5), ("/chat", 0)] {
        let path = format!("/contexts/{}{end}", id(PSYOPS));
        let mut window = opened(&path, (WIDE, 720.0), TextSize::default());
        let layout = Command::Settings(settings::Command::Set(Setting::Layout(Layout::Places)));
        window.app_mut().app.ask(layout);
        support::rest(&mut window);
        let (shown, menu) = support::actions(&window);
        assert_eq!(shown.len() + menu.len(), due, "at {path}");
        let state = window.app().app.state();
        let mut tasks = CONTEXT_TASKS
            .map(|it| Focus::View(InView::Begin(it)))
            .to_vec();
        tasks.retain(|it| state.control(it).is_some());
        assert_eq!(tasks.len(), due, "at {path}");
    }
}

/// Without tabs a context's actions stand as a file's do: at the same height, and with the name of where a person is beside them.
#[test]
fn what_can_be_done_stands_in_one_place_for_a_context_and_a_file() {
    use crate::organize::{ITEM, PSYOPS, id, opened};
    let context = format!("/contexts/{}", id(PSYOPS));
    let file = format!("{context}/items/{}", id(ITEM));
    for width in BOTH {
        // How far the main action is below the top of what shows, or below the path over it.
        let mut stands = Vec::new();
        for (path, name, main) in [
            (&context, "share/psyops", InView::Begin(Task::CreateContext)),
            (&file, "tape.pdf", InView::Save),
        ] {
            let mut window = opened(path, (width, 720.0), TextSize::default());
            let layout = Setting::Layout(Layout::Places);
            let set = Command::Settings(settings::Command::Set(layout));
            window.app_mut().app.ask(set);
            support::rest(&mut window);
            let main = support::whole(&window, &Id::View(main));
            if let Some(name) = painted(&window, name) {
                assert!(name.right < main.left, "{width}: {name:?}, {main:?}");
                let middle = name.center().y;
                assert!((main.top..main.bottom).contains(&middle), "{width}");
            } else {
                assert_eq!((width, name), (WIDE, "share/psyops"), "it isn't named");
            }
            // Under the file's own name is the context, where no tree beside it says that.
            if name == "tape.pdf" && width == NARROW {
                let own = painted(&window, name).unwrap();
                let path = painted(&window, "share/psyops").unwrap();
                assert_eq!(path.left, own.left);
                assert!((0.0..4.0).contains(&(path.top - own.bottom)), "{path:?}");
            }
            stands.push(main);
        }
        if width == WIDE {
            assert_eq!(stands[0].top, stands[1].top);
        }
        assert_eq!(stands[0].height(), stands[1].height());
    }
}

/// The rows of the chats say the day, once that isn't today any more, though nothing of the chats has changed.
/// The areas take some of the window, and what can be done has what they leave: the name keeps its room, whatever shows beside it.
#[test]
fn beside_the_areas_the_name_keeps_its_room_at_every_width() {
    use crate::organize::{ITEM, PSYOPS, id, opened};
    let file = format!("/contexts/{}/items/{}", id(PSYOPS), id(ITEM));
    for text in [TextSize::default(), TextSize::Largest] {
        let mut window = opened(&file, (WIDE, 720.0), text);
        let set = settings::Command::Set(Setting::Layout(Layout::Places));
        window.app_mut().app.ask(Command::Settings(set));
        let mut shows = Vec::new();
        for width in (40_u16..=128).map(|it| f32::from(it) * 10.0) {
            window.resize((width, 720.0));
            support::rest(&mut window);
            let name = support::extent(&window, &Id::View(InView::Top)).width();
            let least = window.app().app.theme().em(10.0).floor();
            let all = [InView::Save, InView::OpenCopy, InView::Delete].map(Id::View);
            let all = all.iter().filter(|it| window.app().extent(it).is_some());
            let count = all.count();
            // With no more than the main one and the menu there is nothing left that could make room.
            assert!(
                name >= least || count == 1,
                "{text:?} at {width}: {name} of {least}"
            );
            shows.push(count);
        }
        assert!(shows.contains(&1) && shows.contains(&3), "{shows:?}");
    }
}

/// The same, where the context's path can be read.
fn found(request: &Request) -> Option<Answer> {
    match request {
        Request::Path(_) => {
            let way = [
                root(),
                context(SHARE, &ContextId::ROOT.to_string(), "share"),
            ];
            let way = way.map(|it| serde_json::from_str(&it).unwrap());
            Some(Answer::Path(Ok(Path::try_from(way.to_vec()).unwrap())))
        }
        _ => three(request),
    }
}

/// A chat's own name is its heading, as the list beside it has it, and the context a quiet line right under that. Where tabs
/// stand over both, the context is said with those, and once.
#[test]
fn a_chat_is_headed_by_its_name_and_says_its_context_once() {
    for (layout, width) in [
        (Layout::Places, WIDE),
        (Layout::Places, NARROW),
        (Layout::Standard, NARROW),
    ] {
        let mut start = start(chat(), TextSize::default());
        start.left.settings = start.left.settings.with(Setting::Layout(layout));
        let window = open(start, found, width);
        let case = format!("{layout:?} at {width}");
        let heading = Id::View(InView::Top);
        let name = window.app().page().find(&heading).unwrap().name;
        let says = "Dec 19, 2026";
        assert!(name.contains(says), "{case}: {name}");
        assert!(name.starts_with("Chat of Dec "), "{name}");
        let named = support::text_with(&window, says).unwrap();
        assert_eq!(named.text.as_str(), &*name, "{case}");
        let path = support::state(&window).path_said().unwrap();
        let paths = support::texts(&window).filter(|it| it.text == path);
        let paths: Vec<_> = paths.map(|it| it.rect).collect();
        let [path] = paths[..] else {
            panic!("{case}: {path} is said {} times", paths.len());
        };
        let bar = support::whole(&window, &Id::View(InView::Delete));
        if layout == Layout::Places {
            assert_eq!(path.left, named.rect.left, "{case}");
            let gap = path.top - named.rect.bottom;
            assert!((0.0..4.0).contains(&gap), "{case}: {gap}");
            assert!(path.right < bar.left, "{case}");
        } else {
            assert!(path.bottom < named.rect.top, "{case}");
        }
    }
}

#[test]
fn a_window_that_is_left_open_over_night_says_the_day_a_chat_was_used() {
    for width in BOTH {
        let mut window = placed("/chats", three, width);
        for (now, said) in [
            ("2026-12-19T23:59:00Z", "active 4:03\u{a0}PM"),
            ("2026-12-20T00:00:00Z", "active Dec 19, 2026"),
        ] {
            window.app_mut().app.feed_mut().now = now.parse().unwrap();
            window.frame();
            let own = row(width == WIDE, SESSION);
            let told = window.app().page().find(&own).unwrap().about.unwrap();
            assert!(told.ends_with(said), "{width}: {told}");
            let drawn = said.replace(' ', "\u{a0}");
            assert!(
                support::text_with(&window, &drawn).is_some(),
                "{width}: {said}"
            );
        }
    }
}

/// Three chats, of which the first waits and the second can't be read, and the third, [`SESSION`], itself.
fn three(request: &Request) -> Option<Answer> {
    let root = ContextId::ROOT.to_string();
    let path = [(root.as_str(), "root"), (SHARE, "share")];
    let read = |id: &str, name: &str, waits| {
        let own = session(id).replace(r#""name":null"#, &format!(r#""name":"{name}""#));
        Ok(serde_json::from_str(&conversation(&own, &path, waits)).unwrap())
    };
    match request {
        Request::Conversations(_, page) if page.at == At::First => {
            let items = vec![
                read(&numbered(1), "Harbors", true),
                Err(Unreadable {
                    id: None,
                    reason: "it has no context".to_owned(),
                }),
                read(SESSION, "Records", false),
            ];
            Some(Answer::Conversations(Ok(Page {
                items,
                size: 20,
                more: false,
                next: None,
                page: None,
                total: None,
            })))
        }
        Request::Session(..) => {
            let read = serde_json::from_str(&transcript(SESSION, &Held::default())).unwrap();
            Some(Answer::Session(Box::new(Ok(read))))
        }
        _ => None,
    }
}

fn chat() -> Location {
    Location::read(&format!("/contexts/{SHARE}/chat/{SESSION}"))
}

fn row(beside: bool, id: &str) -> Id {
    let session = id.parse().unwrap();
    if beside {
        Id::Pane(InPane::Chat(session))
    } else {
        Id::View(InView::Session(session))
    }
}

fn click(window: &mut Shown, id: &Id) {
    let place = support::whole(window, id);
    window.click(place.center());
    support::rest(window);
}

/// Whether a control is marked as the one that shows, for whoever hears it.
fn is_current(window: &Shown, id: &Id) -> bool {
    window.app().page().find(id).unwrap().is_current
}

#[test]
fn each_part_has_another_beside_it_or_the_edge() {
    use Part::{Areas, Dialog, Header, Notices, Pane, View};
    use Way::{Down, Left, Right, Up};
    let all = |_| true;
    let no_pane = |part| part != Pane;
    let next = |layout, wide, from, way, open: fn(Part) -> bool| {
        Arrangement::of(layout, wide).next(from, way, open)
    };
    let (usual, places) = (Layout::Standard, Layout::Places);
    let (wide, narrow) = (WIDE / TEXT, NARROW / TEXT);
    for (layout, room, from, open, around) in [
        (
            usual,
            wide,
            Header,
            all as fn(Part) -> bool,
            [None, None, None, Some(View)],
        ),
        (
            usual,
            wide,
            Pane,
            all,
            [None, Some(View), Some(Header), None],
        ),
        (
            usual,
            wide,
            View,
            all,
            [Some(Pane), None, Some(Header), None],
        ),
        (usual, wide, View, no_pane, [None, None, Some(Header), None]),
        (usual, narrow, View, all, [None, None, Some(Header), None]),
        (
            places,
            wide,
            Areas,
            all,
            [None, Some(Pane), Some(Header), None],
        ),
        (
            places,
            wide,
            Areas,
            no_pane,
            [None, Some(View), Some(Header), None],
        ),
        (
            places,
            wide,
            Pane,
            all,
            [Some(Areas), Some(View), Some(Header), None],
        ),
        (
            places,
            wide,
            View,
            no_pane,
            [Some(Areas), None, Some(Header), None],
        ),
        (
            places,
            narrow,
            View,
            all,
            [None, None, Some(Header), Some(Areas)],
        ),
        (places, narrow, Areas, all, [None, None, Some(View), None]),
        // What lies over all of them is beside none.
        (places, wide, Dialog, all, [None; 4]),
        (usual, narrow, Notices, all, [None; 4]),
    ] {
        let found = [Left, Right, Up, Down].map(|way| next(layout, room, from, way, open));
        assert_eq!(found, around, "{layout:?} {room} {from:?}");
    }
}

/// Each layout has one that fits in every window, and of the others the widest that a window has room for.
#[test]
fn a_window_has_the_first_arrangement_that_it_has_room_for() {
    for layout in Layout::ALL {
        let all = Arrangement::all(*layout);
        let least: Vec<f32> = all.iter().map(Arrangement::least).collect();
        assert!(least.is_sorted_by(|one, next| one > next), "{least:?}");
        assert_eq!(least.last(), Some(&0.0), "{layout:?}");
        for (index, own) in all.iter().enumerate() {
            assert!(std::ptr::eq(Arrangement::of(*layout, least[index]), own));
            if let Some(next) = all.get(index + 1) {
                let below = Arrangement::of(*layout, least[index] - 0.01);
                assert!(std::ptr::eq(below, next), "{layout:?} {index}");
            }
        }
    }
}

/// Each part has a width where it stands beside the view, and else a height, and the view what they leave. One that isn't there takes
/// nothing.
#[test]
fn the_room_is_divided_among_the_parts_that_are_there() {
    use Part::{Areas, Chat, Details, Header, Notices, Pane, View};
    const ROWS: &[&[Placed]] = &[
        &[(Header, 0.0)],
        &[(Notices, 0.0)],
        &[(Areas, 1.0), (Pane, 1.0), (View, 1.0), (Chat, 1.0)],
        &[(Details, 0.0)],
    ];
    let own = |part, takes| match (part, takes) {
        (Areas, Takes::Width) => Some(70.0),
        (Pane, Takes::Width) => Some(200.0),
        (Chat, Takes::Width) => Some(300.0),
        (Notices, Takes::Height) => Some(30.0),
        (Details, Takes::Height) => Some(50.0),
        other => panic!("{other:?}"),
    };
    let room = Rect::new(10.0, 40.0, 1010.0, 640.0);
    let place = |gone: Option<Part>| {
        let own = |part, takes| own(part, takes).filter(|_| gone != Some(part));
        let mut places = Arrangement::new(ROWS).divide(room, own);
        places.sort_by_key(|it| Part::ALL.iter().position(|part| *part == it.0));
        places
    };
    let all = [
        (Notices, Rect::new(10.0, 40.0, 1010.0, 70.0)),
        (Areas, Rect::new(10.0, 70.0, 80.0, 590.0)),
        (Pane, Rect::new(80.0, 70.0, 280.0, 590.0)),
        (View, Rect::new(280.0, 70.0, 710.0, 590.0)),
        (Details, Rect::new(10.0, 590.0, 1010.0, 640.0)),
        (Chat, Rect::new(710.0, 70.0, 1010.0, 590.0)),
    ];
    assert_eq!(place(None), all);
    let [notices, areas, _, view, details, chat] = all;
    let view = (View, Rect { left: 80.0, ..view.1 });
    assert_eq!(place(Some(Pane)), [notices, areas, view, details, chat]);
}

/// What the table says stands beside what is where it is drawn, at each width that has another of them, also with larger text.
#[test]
fn the_parts_are_drawn_where_the_table_has_them() {
    let regions = [
        (Part::Header, Region::Header),
        (Part::Areas, Region::Areas),
        (Part::Pane, Region::Pane),
        (Part::View, Region::View),
    ];
    let mut cases = Vec::new();
    for layout in Layout::ALL {
        for text in [TextSize::default(), TextSize::Largest] {
            for table in Arrangement::all(*layout) {
                let turns = table.least() * text.pixels();
                let widths = if turns > 0.0 {
                    vec![turns.ceil(), turns.ceil() - 1.0]
                } else {
                    vec![NARROW]
                };
                cases.extend(widths.into_iter().map(|width| (layout, text, width)));
            }
        }
    }
    for (layout, text, width) in cases {
            let mut start = start(Location::HOME, text);
            start.left.settings = start.left.settings.with(Setting::Layout(*layout));
            let window = open(start, three, width);
            let table = Arrangement::of(*layout, width / text.pixels());
            let mut drawn = Vec::new();
            for (part, region) in &regions {
                let is_there = declared(&window, *region).is_some();
                assert_eq!(is_there, table.has(*part), "{layout:?} {width} {part:?}");
                if is_there {
                    drawn.push((*part, support::extent(&window, &Id::Region(*region))));
                }
            }
            for (from, own) in &drawn {
                for (to, other) in &drawn {
                    let right = table.next(*from, Way::Right, |_| true) == Some(*to);
                    assert!(
                        !right || own.right <= other.left,
                        "{layout:?} {from:?} {to:?}"
                    );
                    let down = table.next(*from, Way::Down, |_| true) == Some(*to);
                    assert!(
                        !down || own.bottom <= other.top,
                        "{layout:?} {from:?} {to:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_person_goes_from_area_to_area_and_from_chat_to_chat() {
    for width in BOTH {
        let mut window = placed("/", three, width);
        let [files, chats] = Area::ALL.map(Id::Area);
        assert!(is_current(&window, &files) && !is_current(&window, &chats));
        support::shows(&window, &files);
        click(&mut window, &chats);
        assert_eq!(
            support::state(&window).location(),
            Location::Chats,
            "{width}"
        );
        assert!(!is_current(&window, &files) && is_current(&window, &chats));
        // Beside it where there is room, and in its place where there isn't.
        let is_beside = width == WIDE;
        let records = row(is_beside, SESSION);
        assert!(painted(&window, "Records").is_some(), "{width}");
        assert_eq!(declared(&window, Region::ChooseChat).is_some(), is_beside);
        assert!(!is_current(&window, &records));
        go_to(&mut window, &records);
        press(&mut window, Key::Enter);
        assert_eq!(support::state(&window).location(), chat(), "{width}");
        if is_beside {
            assert!(is_current(&window, &records));
            assert!(!is_current(&window, &row(true, &numbered(1))));
        } else {
            assert_eq!(painted(&window, "Records"), None, "one part at a time");
        }
        // And back, by key and by the way there.
        click(&mut window, &files);
        assert_eq!(support::state(&window).location(), Location::HOME);
        press(&mut window, Key::Char('t'));
        assert_eq!(support::state(&window).location(), chat(), "{width}");
    }
}

#[test]
fn a_row_says_which_chat_it_is_where_and_what_waits_and_one_that_cant_be_read_says_so() {
    for width in BOTH {
        let window = placed("/chats", three, width);
        let page = window.app().page();
        let of = |id: &str| page.find(&row(width == WIDE, id)).unwrap();
        let first = of(&numbered(1));
        assert_eq!(first.name, "Harbors");
        assert_eq!(
            first.about.as_deref(),
            Some("waiting for you, in share, active 4:03\u{a0}PM")
        );
        let about = of(SESSION).about.unwrap();
        assert!(!about.contains("waiting"), "{about}");
        // As what asks for care, and not as what failed.
        let waits = support::text_with(&window, "Waiting for you").unwrap();
        let theme = window.app().app.theme();
        assert!(waits.has_ink(theme.warning.ink) && !waits.has_ink(theme.danger.ink));
        let damaged = declared(&window, Region::Damaged(1)).unwrap();
        assert!(damaged.contains("it has no context"), "{damaged}");
    }
}

/// What waits is told in the color of what a person is to look at, and not in that of what went wrong.
#[test]
fn a_chat_that_waits_has_the_color_of_a_warning() {
    for width in BOTH {
        let window = placed("/chats", three, width);
        let said = support::text_with(&window, "Waiting for you").unwrap();
        let ink = window.app().app.theme().warning.ink;
        assert_eq!(said.inks().next(), Some(ink), "{width}");
    }
}

/// The rows go from beside the view into it, and back, as the window gets narrow and wide. The focus stays on the same.
#[test]
fn the_focus_stays_on_a_chat_as_the_window_gets_narrow_and_wide() {
    for id in [numbered(1), SESSION.to_owned()] {
        let mut window = placed("/chats", three, WIDE);
        go_to(&mut window, &row(true, &id));
        for (width, is_beside) in [(NARROW, false), (WIDE, true), (NARROW, false)] {
            window.resize((width, 720.0));
            support::rest(&mut window);
            let on = row(is_beside, &id);
            assert_eq!(window.app().focus(), Some(&on), "{width}");
            support::in_view(&window, &on);
        }
        press(&mut window, Key::Enter);
        let session = id.parse().unwrap();
        let shown = support::state(&window).location();
        assert!(matches!(shown, Location::Session { session: it, .. } if it == session));
    }
}

/// So does it on what begins one, and on the way to more of them.
#[test]
fn the_focus_stays_on_what_is_over_and_under_the_chats_as_the_window_gets_narrow_and_wide() {
    let more: Answers = |request| {
        let mut answer = three(request);
        if let Some(Answer::Conversations(Ok(page))) = &mut answer {
            (page.more, page.next) = (true, Some("later".to_owned()));
        }
        answer
    };
    for (beside, within) in [
        (InPane::NewChat, InView::NewChat),
        (InPane::MoreChats, InView::Older),
    ] {
        let (beside, within) = (Id::Pane(beside), Id::View(within));
        let mut window = placed("/chats", more, WIDE);
        go_to(&mut window, &beside);
        for (width, on) in [(NARROW, &within), (WIDE, &beside)] {
            window.resize((width, 720.0));
            support::rest(&mut window);
            assert_eq!(window.app().focus(), Some(on), "{width}");
        }
    }
}

/// Why there is no row is said where the rows would be.
#[test]
fn what_there_is_to_say_of_the_chats_is_said_in_their_place() {
    type Case = (Answers, &'static str);
    let none: Answers = |request| {
        matches!(request, Request::Conversations(..)).then(|| {
            Answer::Conversations(Ok(Page {
                items: Vec::new(),
                size: 20,
                more: false,
                next: None,
                page: None,
                total: None,
            }))
        })
    };
    let cases: [Case; 2] = [
        (support::silent, "Reading the chats\u{2026}"),
        (none, "No chats yet"),
    ];
    for width in BOTH {
        for (service, says) in cases {
            let window = placed("/chats", service, width);
            let said = declared(&window, Region::NoChats).unwrap();
            assert!(said.starts_with(says), "{said}");
            // In one place, and beside it is what to do.
            let told = support::texts(&window).filter(|it| it.text.contains(says));
            assert_eq!(told.count(), 1, "{width}: {said}");
            let beside = declared(&window, Region::ChooseChat);
            assert_eq!(beside.is_some(), width == WIDE);
            if let Some(beside) = beside {
                assert!(support::says(&window, &beside), "{beside}");
                assert_eq!(beside.contains("from the list"), says != "No chats yet");
            }
        }
    }
}

/// A chat that was deleted elsewhere says so, and leads to where the others are in this layout, which has no tab for them.
#[test]
fn a_chat_that_is_gone_leads_to_the_others() {
    for width in BOTH {
        let window = placed(&chat().to_string(), support::deleted, width);
        let why = declared(&window, Region::Failure).unwrap();
        assert_eq!(
            why,
            "This session is gone. The other chats are under Chats."
        );
        support::shows(&window, &Id::Region(Region::Failure));
        support::shows(&window, &Id::Area(Area::Chats));
    }
}

/// The layout is one choice of the settings, and takes hold at once.
#[test]
fn a_layout_that_is_chosen_in_the_settings_shows_at_once() {
    for width in BOTH {
        let mut window = open(start(chat(), TextSize::default()), three, width);
        assert_eq!(declared(&window, Region::Areas), None);
        press(&mut window, Key::Char('s'));
        go_to(&mut window, &Id::Dialog(InDialog::Layout));
        press(&mut window, Key::Right);
        assert_eq!(support::state(&window).settings().layout, Layout::Places);
        assert!(declared(&window, Region::Areas).is_some(), "{width}");
        press(&mut window, Key::Escape);
        assert!(is_current(&window, &Id::Area(Area::Chats)), "{width}");
        let tab = Id::View(InView::Context);
        assert_eq!(window.app().page().find(&tab), None, "the tabs went");
        press(&mut window, Key::Char('s'));
        go_to(&mut window, &Id::Dialog(InDialog::Layout));
        press(&mut window, Key::Left);
        press(&mut window, Key::Escape);
        assert_eq!(declared(&window, Region::Areas), None, "{width}");
    }
}

/// The one that a person is in is marked by more than its color.
#[test]
fn the_way_to_the_area_that_shows_has_the_bar_of_a_chosen_row() {
    for width in BOTH {
        let window = placed("/chats", three, width);
        let accent = window.app().app.theme().accent.ink;
        let has_bar = |area| {
            let place = support::whole(&window, &Id::Area(area));
            let mut marks = window.app().marks().iter();
            marks.any(|mark| {
                matches!(mark, Mark::Fill(rect, color) if *color == accent && rect.cut(&place) == *rect)
            })
        };
        assert!(has_bar(Area::Chats) && !has_bar(Area::Files), "{width}");
    }
}
