//! The field over the list of every context's chats, the context they are looked for in, and what is said of what was found.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Answers, Shown, declared, go_to, open, press, start};
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::id::ContextId;
use mikoshi_fixture::answers::SHARE;
use mikoshi_fixture::chat::{SESSION, conversation, session};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, Field, Task};
use mikoshi_state::focus::{InPane, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::settings::{Layout, Setting, TextSize};
use native_contract::Driver;
use native_core::page::Page;
use native_interface::Key;

/// A window over the chats in the layout with a way to each area: the list is in the side pane where it is wide.
fn over(service: Answers, (width, text): (f32, TextSize)) -> Shown {
    let mut start = start(Location::Chats, text);
    start.left.settings = start.left.settings.with(Setting::Layout(Layout::Places));
    open(start, service, width)
}

/// One chat, "Records", that the word "rec" finds and nothing else does.
fn one(request: &Request) -> Option<Answer> {
    let Request::Conversations(sought, _) = request else {
        return None;
    };
    let root = ContextId::ROOT.to_string();
    let own = session(SESSION).replace(r#""name":null"#, r#""name":"Records""#);
    let own = conversation(&own, &[(&root, "root"), (SHARE, "share")], false);
    let is_found = sought.words().is_empty() || sought.words() == "rec";
    let items = is_found.then(|| Ok(serde_json::from_str(&own).unwrap()));
    Some(Answer::Conversations(Ok(Page {
        items: items.into_iter().collect(),
        size: 20,
        more: false,
        next: None,
        page: None,
        total: None,
    })))
}

/// The same from a service that is older than the client.
fn lacks(request: &Request) -> Option<Answer> {
    match request {
        Request::Conversations(sought, _) if !sought.is_all() => Some(Answer::Conversations(Err(
            Error::Lacks(Lack::FindConversations),
        ))),
        _ => one(request),
    }
}

fn write(window: &mut Shown, text: &str) {
    let written = Command::Write(Field::Chats, text.to_owned());
    window.app_mut().app.ask(written);
    support::rest(window);
}

/// By the keyboard alone, from the field to the chat.
#[test]
fn a_person_types_a_part_of_a_name_and_opens_what_is_found() {
    let mut window = over(one, (390.0, TextSize::default()));
    let field = Id::View(InView::FindChat);
    go_to(&mut window, &field);
    for letter in ["t", "a", "p", "e"] {
        window.text(letter);
    }
    support::rest(&mut window);
    assert_eq!(support::state(&window).chats_typed(), "tape");
    assert!(support::says(&window, "tape"), "it shows what is typed");
    let none = declared(&window, Region::NoChats).unwrap();
    assert!(
        none.starts_with("Nothing was found for \u{201c}tape\u{201d}"),
        "{none}"
    );
    support::shows(&window, &Id::Region(Region::NoChats));
    press(&mut window, Key::Escape);
    assert_eq!(support::state(&window).chats_typed(), "");
    assert_eq!(window.app().focus(), Some(&field), "to type something else");
    window.text("rec");
    support::rest(&mut window);
    press(&mut window, Key::Enter);
    let shown = support::state(&window).location();
    assert!(matches!(shown, Location::Session { .. }), "{shown}");
}

/// What stands over the list keeps apart, and the field keeps the room for its own words, at each width and size of the text. A
/// new chat is a mark alone where its words would take that room.
#[test]
fn the_field_has_its_room_at_every_width_and_size() {
    for text in [TextSize::default(), TextSize::Largest] {
        for width in [320.0, 390.0, 640.0, 1280.0_f32] {
            let mut window = over(one, (width, text));
            write(&mut window, "nothing like it");
            let case = format!("{width}, {text:?}");
            let is_beside = support::state(&window).lists_chats_beside();
            let [find, clear, new] = if is_beside {
                [InPane::FindChat, InPane::ClearChats, InPane::NewChat].map(Id::Pane)
            } else {
                [InView::FindChat, InView::ClearChats, InView::NewChat].map(Id::View)
            };
            let [find, clear, new] = [find, clear, new].map(|id| support::whole(&window, &id));
            assert!(find.right < clear.left && clear.right < new.left, "{case}");
            assert!(new.right <= width, "{case}");
            let em = window.app().app.theme().em(1.0);
            // Some ten letters show of what is typed, in the largest text on the narrowest phone.
            assert!(find.width() > 6.0 * em, "{case}: {find:?}");
            let is_said = support::says(&window, "New chat");
            assert_eq!(is_said, find.width() >= 20.0 * em, "{case}: {find:?}");
            support::apart(&window, &case);
        }
    }
}

/// The mark that empties the field goes with what it empties, and the focus goes back to the field, not into the list.
#[test]
fn what_narrows_the_list_is_taken_away_by_a_press_beside_it() {
    for width in [390.0, 1280.0] {
        let mut window = over(one, (width, TextSize::default()));
        write(&mut window, "tape");
        let is_beside = support::state(&window).lists_chats_beside();
        let [find, clear] = if is_beside {
            [InPane::FindChat, InPane::ClearChats].map(Id::Pane)
        } else {
            [InView::FindChat, InView::ClearChats].map(Id::View)
        };
        go_to(&mut window, &clear);
        press(&mut window, Key::Enter);
        assert_eq!(support::state(&window).chats_typed(), "");
        assert!(support::is_gone(&window, &clear), "{width}");
        assert_eq!(window.app().focus(), Some(&find), "{width}");
    }
}

/// Over the whole list, which would be taken for what was found.
#[test]
fn a_service_that_finds_none_is_told_of_over_all_of_the_chats() {
    for width in [390.0, 1280.0] {
        let mut window = over(lacks, (width, TextSize::default()));
        write(&mut window, "tape");
        let why = declared(&window, Region::Unsought).unwrap();
        assert!(why.starts_with("This server can't find a chat"), "{why}");
        let why = support::shows(&window, &Id::Region(Region::Unsought));
        let row = support::painted(&window, "Records").unwrap();
        assert!(why.bottom < row.top, "{width}");
    }
}

/// The tree is all there is in it, with what a choice does.
#[test]
fn the_context_is_chosen_in_the_tree_and_the_dialog_says_what_a_choice_brings() {
    use crate::organize::{SHARE, id, opened};
    use mikoshi_state::focus::InDialog;
    use mikoshi_state::tree::RowKey;
    let mut window = opened("/chats", (390.0, 720.0), TextSize::default());
    window.app_mut().app.ask(Command::Begin(Task::LookWithin));
    support::rest(&mut window);
    let subject = declared(&window, Region::Subject).unwrap();
    assert!(subject.contains("all contexts beneath it"), "{subject}");
    support::shows(&window, &Id::Region(Region::Subject));
    let row = |context| Id::Dialog(InDialog::Row(RowKey::Context(context)));
    go_to(&mut window, &row(ContextId::ROOT));
    press(&mut window, Key::Down);
    assert_eq!(window.app().focus(), Some(&row(id(SHARE))));
    press(&mut window, Key::Enter);
    let state = support::state(&window);
    assert!(state.dialog().is_none());
    assert_eq!(state.chats_within().map(|it| it.id), Some(id(SHARE)));
}
