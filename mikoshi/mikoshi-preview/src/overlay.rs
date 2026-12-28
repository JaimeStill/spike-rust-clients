//! What a person does in the dialog and the drawer, from the first key to the last.

use crate::client::{Client, Id, Open, Options, Region};
use crate::session::Talk;
use mikoshi_state::command::{Field, NoticeKey, Task};
use mikoshi_state::focus::{InDialog, InHeader, InNotices, InPane, InView};
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Setting, Settings, TextSize};
use native_contract::{Driver, Mark, Watched};
use native_frame::App as _;
use native_interface::{Key, Modifiers};
use native_surface::{Files, NoFiles, Point, Rect, Wheel};

on_each_backend!(
    a_context_is_made_by_keys_and_by_clicks,
    a_name_that_is_taken_is_said_so,
    a_dialog_higher_than_the_window_scrolls_and_keeps_the_focus_in_view,
    the_drawer_opens_and_closes_and_gives_the_focus_back,
    a_sheet_takes_what_is_done_on_it_from_the_conversation_below,
    what_comes_under_a_pointer_that_rests_is_lit,
    what_cant_be_done_says_why_until_something_can,
    a_session_that_takes_no_message_shows,
    an_answer_that_grows_keeps_what_is_selected,
    tab_passes_by_headings_and_what_has_no_room,
    the_notices_leave_the_focus_where_it_was,
    a_name_to_rename_is_replaced_whole_whatever_was_written_before,
    what_a_dialog_covers_is_told_of_as_it_was,
    the_key_that_goes_to_the_search_is_not_typed_there,
    the_notices_are_named_by_what_they_say,
);

const CREATE: Id = Id::View(InView::Begin(Task::CreateContext));
const NAME: Id = Id::Dialog(InDialog::Name);

fn open<D: Driver<Client>>(size: (f32, f32), open: Open) -> D {
    let options = Options {
        open,
        is_wide: size.0 > 768.0,
        ..Options::default()
    };
    let mut window = D::open(
        size,
        Watched::new(Client::new(
            options.clone(),
            crate::client::shipped(),
            "none",
        )),
    );
    window.rest();
    window
}

/// A window over what a context holds, beside whose tabs its actions stand.
fn at_a_context<D: Driver<Client>>() -> D {
    let context = crate::session::location().and_then(|it| it.context());
    let options = Options {
        location: context.map_or(Location::HOME, Location::Context),
        ..Options::default()
    };
    shown(Client::new(options, crate::client::shipped(), "none"))
}

fn place<D: Driver<Client>>(window: &D, id: &Id) -> Option<Rect> {
    let mut places = window.app().places();
    let found = places.find(|(own, ..)| *own == id).map(|it| it.1);
    found.filter(|rect| rect.height() > 1.0)
}

fn click<D: Driver<Client>>(window: &mut D, id: &Id) {
    let at = place(window, id).unwrap_or_else(|| panic!("{id:?} isn't in view"));
    window.click(at.center());
    window.rest();
}

fn press<D: Driver<Client>>(window: &mut D, key: Key) {
    window.press(key, Modifiers::NONE);
    window.rest();
}

/// Presses Tab until the focus is on a control.
fn tab_to<D: Driver<Client>>(window: &mut D, id: &Id) {
    let most = window.app().page().stops();
    for _ in 0..=most {
        if window.app().focus() == Some(id) {
            return;
        }
        window.tab(false);
        window.frame();
    }
    panic!("Tab never comes to {id:?}");
}

fn says<D: Driver<Client>>(window: &D, words: &str) -> bool {
    let mut marks = window.app().marks().iter();
    marks.any(|mark| matches!(mark, Mark::Text(text) if text.text.contains(words)))
}

fn a_context_is_made_by_keys_and_by_clicks<D: Driver<Client>>() {
    let [by_keys, by_clicks] = [true, false].map(|is_by_keys| {
        let mut window = at_a_context::<D>();
        if is_by_keys {
            tab_to(&mut window, &CREATE);
            press(&mut window, Key::Enter);
        } else {
            click(&mut window, &CREATE);
        }
        assert_eq!(window.app().focus(), Some(&NAME), "where typing begins");
        window.text("Harbors");
        window.rest();
        if is_by_keys {
            press(&mut window, Key::Enter);
        } else {
            click(&mut window, &Id::Dialog(InDialog::Confirm));
        }
        assert!(window.app().app.state().dialog().is_none(), "it's done");
        // The new context shows, and reading begins at its heading.
        let heading = Id::View(InView::Top);
        assert_eq!(window.app().focus(), Some(&heading), "where it goes on");
        assert!(says(&window, "Harbors"), "it's in the tree");
        window
    });
    let path = |window: &D| format!("{:?}", window.app().app.state().path());
    assert_eq!(path(&by_keys), path(&by_clicks));
}

fn a_name_that_is_taken_is_said_so<D: Driver<Client>>() {
    let mut window = open::<D>((390.0, 720.0), Open::Dialog);
    window.text("Coast");
    window.rest();
    press(&mut window, Key::Enter);
    assert!(says(&window, "already there"));
    assert_eq!(window.app().focus(), Some(&NAME));
    press(&mut window, Key::Escape);
    assert!(window.app().app.state().dialog().is_none());
}

fn a_dialog_higher_than_the_window_scrolls_and_keeps_the_focus_in_view<D: Driver<Client>>() {
    let mut window = open::<D>((390.0, 420.0), Open::Query);
    let before = place(&window, &NAME).map(|rect| rect.top);
    // Over a control that has nothing to do with the list that shows it.
    let kind = Id::Dialog(InDialog::Kind);
    let at = place(&window, &kind).map(|rect| rect.center());
    window.point(at.unwrap_or(Point::ZERO));
    window.wheel(Wheel {
        lines: 0.0,
        points: -20.0,
    });
    window.frame();
    window.rest();
    let after = place(&window, &NAME).map(|rect| rect.top);
    assert!(after < before, "{before:?}, and then {after:?}");
    for _ in 0..window.app().app.state().stops().len() {
        window.tab(false);
        window.frame();
        window.rest();
        let Some(focus) = window.app().focus().cloned() else {
            panic!("the focus is nowhere");
        };
        assert!(matches!(focus, Id::Dialog(_)), "{focus:?}");
        assert!(
            window.app().whole(&focus).is_some(),
            "{focus:?} is out of view"
        );
    }
}

fn the_drawer_opens_and_closes_and_gives_the_focus_back<D: Driver<Client>>() {
    let close = Id::Pane(InPane::Close);
    let contexts = Id::Header(InHeader::Contexts);
    let mut window = open::<D>((390.0, 720.0), Open::Nothing);
    assert!(place(&window, &close).is_none());
    click(&mut window, &contexts);
    assert!(place(&window, &close).is_some());
    let focus = window.app().focus().cloned();
    assert!(matches!(focus, Some(Id::Pane(InPane::Row(_)))), "{focus:?}");
    press(&mut window, Key::Escape);
    assert!(place(&window, &close).is_none());
    assert_eq!(window.app().focus(), Some(&contexts));
}

/// The notices cover nothing: what lies beside them is there to use.
fn a_sheet_takes_what_is_done_on_it_from_the_conversation_below<D: Driver<Client>>() {
    let mut client = Client::new(Options::default(), crate::client::shipped(), "none");
    // One notice this long, so that the sheet comes down over the conversation.
    let told = mikoshi_state::settings::Command::TellOfLook(Some("It can't be read. ".repeat(16)));
    for command in [
        mikoshi_state::command::Command::Settings(told),
        mikoshi_state::command::Command::ToggleNotices,
    ] {
        assert_eq!(client.fixture().run(command), Ok(()));
    }
    let mut window = shown::<D>(client);
    let Some(sheet) = place(&window, &Id::Region(Region::Notices)) else {
        panic!("the notices aren't in view");
    };
    // Where the sheet lies over the conversation.
    let at = Point::new(sheet.left + 60.0, sheet.bottom - 6.0);
    let Some(below) = place(&window, &Id::Region(Region::Conversation)) else {
        panic!("the conversation isn't in view");
    };
    assert!(below.contains(at), "{below:?} isn't under {at:?}");
    window.point(at);
    window.frame();
    window.rest();
    assert_eq!(window.shape(), None);
    let before = (window.screen(), window.app().focus().cloned());
    window.drag(at, at.moved(-20.0, 4.0));
    window.point(at);
    window.wheel(Wheel {
        lines: 0.0,
        points: 60.0,
    });
    window.frame();
    window.rest();
    assert!(window.screen() == before.0, "something below has changed");
    assert_eq!(window.app().focus(), before.1.as_ref());
}

fn what_comes_under_a_pointer_that_rests_is_lit<D: Driver<Client>>() {
    let mut window = at_a_context::<D>();
    click(&mut window, &CREATE);
    let close = Id::Dialog(InDialog::Close);
    let Some(at) = place(&window, &close).map(|rect| rect.center()) else {
        panic!("there is no way to close it");
    };
    press(&mut window, Key::Escape);
    window.point(at);
    window.frame();
    window.rest();
    let fills = |window: &D| -> Vec<_> {
        let marks = window.app().marks().iter();
        let fills = marks.filter_map(|mark| match mark {
            Mark::Fill(rect, color) if rect.contains(at) => Some(*color),
            _ => None,
        });
        fills.collect()
    };
    tab_to(&mut window, &CREATE);
    window.key(Key::Enter, Modifiers::NONE, true);
    window.frame();
    window.rest();
    let lit = window.app().app.theme().bg.hover;
    assert_eq!(fills(&window).last(), Some(&lit), "the pointer is on it");
}

fn what_cant_be_done_says_why_until_something_can<D: Driver<Client>>() {
    let mut window = open::<D>((390.0, 720.0), Open::Nothing);
    tab_to(&mut window, &Id::Header(InHeader::Contexts));
    let alert = |window: &D| {
        let mut places = window.app().places();
        places.any(|(id, _, _)| matches!(id, Id::Refused(_)))
    };
    assert!(!alert(&window));
    window.files(Files::Dropped {
        files: Err(NoFiles::TooMany),
        at: None,
    });
    window.frame();
    window.rest();
    let why = "More than 1000 files at once.";
    assert!(says(&window, why));
    assert!(alert(&window));
    press(&mut window, Key::Char('n'));
    assert!(!says(&window, why), "the notices opened");
}

fn a_session_that_takes_no_message_shows<D: Driver<Client>>() {
    for (talk, words) in [
        (Talk::Silent, "Reading the session"),
        (Talk::Broken, "The connection to the service failed."),
    ] {
        let options = Options {
            talk,
            ..Options::default()
        };
        let mut client = Client::new(options.clone(), crate::client::shipped(), "none");
        // Away from the session, there is nothing to write in.
        let elsewhere = talk == Talk::Broken;
        assert!(says(&shown::<D>(client), words), "{talk:?}");
        client = Client::new(options.clone(), crate::client::shipped(), "none");
        if elsewhere {
            let home = mikoshi_state::command::Command::Open(Location::HOME);
            assert_eq!(client.fixture().run(home), Ok(()));
            let window = shown::<D>(client);
            // The context view says what it is by what it shows, and no demonstration's words.
            assert!(!says(&window, "shows only sessions"));
            let main = window
                .app()
                .page()
                .find(&Id::Region(Region::View))
                .map(|it| it.name);
            assert_eq!(main.as_deref(), Some("Context"));
            assert!(place(&window, &Id::View(InView::Message)).is_none());
        }
    }
}

fn shown<D: Driver<Client>>(client: Client) -> D {
    let mut window = D::open((1280.0, 720.0), Watched::new(client));
    window.rest();
    window
}

fn an_answer_that_grows_keeps_what_is_selected<D: Driver<Client>>() {
    let mut window = shown::<D>(Client::new(
        Options::default(),
        crate::client::shipped(),
        "none",
    ));
    let Some(at) = place(&window, &Id::Region(Region::Conversation)) else {
        panic!("the conversation isn't in view");
    };
    let from = Point::new(at.left + 60.0, at.center().y);
    window.drag(from, from.moved(200.0, 60.0));
    window.rest();
    let before = window.app().app.transcript().selected();
    let messages = |window: &D| {
        window
            .app()
            .app
            .transcript()
            .conversation()
            .messages()
            .len()
    };
    let count = messages(&window);
    assert!(before.is_some());
    for _ in 0..4 {
        assert!(window.app_mut().app.answer_on());
        window.frame();
    }
    // It never rests while an answer streams: the mark of that goes on.
    window.frame();
    assert_eq!(window.app().app.transcript().selected(), before);
    assert_eq!(
        messages(&window),
        count + 2,
        "what was sent, and its answer"
    );
}

fn tab_passes_by_headings_and_what_has_no_room<D: Driver<Client>>() {
    let largest = Setting::TextSize(TextSize::Largest);
    let client = Client::new(
        Options {
            is_wide: false,
            settings: Settings::default().with(largest),
            ..Options::default()
        },
        crate::client::shipped(),
        "none",
    );
    let mut window = D::open((320.0, 640.0), Watched::new(client));
    window.rest();
    let mut seen: Vec<Id> = Vec::new();
    loop {
        window.tab(false);
        window.frame();
        window.rest();
        let Some(focus) = window.app().focus().cloned() else {
            panic!("the focus is nowhere");
        };
        assert!(
            window.app().whole(&focus).is_some(),
            "{focus:?} isn't in view"
        );
        assert_ne!(focus, Id::View(InView::Top), "it's a heading");
        if seen.first() == Some(&focus) {
            break;
        }
        assert!(!seen.contains(&focus), "Tab comes to {focus:?} twice");
        seen.push(focus);
    }
    assert!(seen.contains(&Id::View(InView::Message)), "{seen:?}");
    // It keeps its few lines where all else has none to spare, and the view scrolls to it.
    let whole = Id::Region(Region::Conversation);
    assert!(seen.contains(&whole), "{seen:?}");
}

fn the_notices_leave_the_focus_where_it_was<D: Driver<Client>>() {
    let mut window = open::<D>((1280.0, 720.0), Open::Nothing);
    let whole = Id::Region(Region::Conversation);
    tab_to(&mut window, &whole);
    let notices = Id::Region(Region::Notices);
    for is_open in [true, false] {
        press(&mut window, Key::Char('n'));
        assert_eq!(place(&window, &notices).is_some(), is_open);
        assert_eq!(window.app().focus(), Some(&whole));
    }
}

fn a_name_to_rename_is_replaced_whole_whatever_was_written_before<D: Driver<Client>>() {
    let mut window = open::<D>((1280.0, 720.0), Open::Dialog);
    window.text("Harbors");
    window.frame();
    press(&mut window, Key::Home);
    press(&mut window, Key::Escape);
    let rename = mikoshi_state::command::Command::Begin(Task::RenameContext);
    assert_eq!(window.app_mut().app.fixture().run(rename), Ok(()));
    window.frame();
    window.rest();
    assert_eq!(window.app().focus(), Some(&NAME));
    let name = |window: &D| {
        let dialog = window.app().app.state().dialog();
        dialog.and_then(|dialog| dialog.text(Field::Name).map(str::to_owned))
    };
    assert_eq!(name(&window).as_deref(), Some("Carriers"));
    window.text("X");
    window.frame();
    window.rest();
    assert_eq!(name(&window).as_deref(), Some("X"));
}

/// The Linux adapter tells of every node that is hidden or shown again, each with several messages, which took
/// 39 ms with 200 answers.
fn what_a_dialog_covers_is_told_of_as_it_was<D: Driver<Client>>() {
    let options = Options {
        talk: Talk::Many(12),
        ..Options::default()
    };
    let mut window = shown::<D>(Client::new(
        options.clone(),
        crate::client::shipped(),
        "none",
    ));
    let told = |window: &D| window.told(|heard| heard.nodes.clone());
    let before = told(&window);
    click(&mut window, &Id::Header(InHeader::Settings));
    let after = told(&window);
    let is_other = |id| {
        before
            .get(id)
            .is_some_and(|node| after.get(id) != Some(node))
    };
    let others = before.keys().filter(|id| is_other(id)).count();
    // The window, which has a dialog in it now, the few regions the dialog covers, each hidden as a whole, and little
    // more.
    assert!(others < 8, "{others} of {} are told anew", before.len());
}

fn the_key_that_goes_to_the_search_is_not_typed_there<D: Driver<Client>>() {
    let mut window = at_a_context::<D>();
    click(&mut window, &CREATE);
    press(&mut window, Key::Escape);
    press(&mut window, Key::Char('/'));
    let search = Id::Header(InHeader::Search);
    assert_eq!(window.app().focus(), Some(&search));
    let text = |window: &D| window.app().app.state().query().to_owned();
    assert_eq!(text(&window), "");
    press(&mut window, Key::Char('/'));
    assert_eq!(text(&window), "/", "the next one is for the field");
}

fn the_notices_are_named_by_what_they_say<D: Driver<Client>>() {
    let mut client = Client::new(Options::default(), crate::client::shipped(), "none");
    let said = "mine.toml:3: not TOML; the default set stands in";
    let told = mikoshi_state::settings::Command::TellOfLook(Some(said.to_owned()));
    let told = mikoshi_state::command::Command::Settings(told);
    assert_eq!(client.fixture().run(told), Ok(()));
    let toggle = mikoshi_state::command::Command::ToggleNotices;
    assert_eq!(client.fixture().run(toggle), Ok(()));
    let window = shown::<D>(client);
    let page = window.app().page();
    let notices = page.find(&Id::Region(Region::Notices));
    assert_eq!(notices.map(|it| it.name).as_deref(), Some("Notices"));
    let link = page.find(&Id::Notice(InNotices::Follow(NoticeKey::Look)));
    assert_eq!(link.map(|it| it.name).as_deref(), Some(said));
}
