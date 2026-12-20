//! The whole client, by commands alone, against this experiment's own Mikoshi and no other:
//!
//! ```sh
//! mise run stack:status
//! cargo nextest run -p mikoshi-state --test live --run-ignored only
//! ```
//!
//! It changes only the contexts it makes, which it removes again. It needs the demo tree.

#[cfg(test)]
mod support;

use mikoshi_domain::contexts::{Move, Name, NewContext};
use mikoshi_domain::id::ContextId;
use mikoshi_state::command::{Change, Command, Field, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InHeader};
use mikoshi_state::kit::router::{Key, Press};
use mikoshi_state::location::Location;
use mikoshi_state::tree::{RowKey, TreeId};
use mikoshi_state::view::View;
use native_sdk::client::Access;
use support::live::{Cleanup, app, finish, run};

#[test]
#[ignore = "it needs this experiment's own Mikoshi running"]
fn the_demo_tree_is_walked_listed_and_searched() {
    let mut app = app(Access::ReadOnly);
    let mut seen = 0;
    while let Some(next) = {
        let rows = app.state().tree(TreeId::Side).unwrap().rows();
        rows.get(seen).map(|row| row.key)
    } {
        match next {
            RowKey::Context(id) => {
                run(&mut app, Command::Open(Location::Context(id)));
                assert!(app.state().path().shown().is_some());
                let View::Context(view) = app.state().view() else {
                    panic!("{:?}", app.state().view());
                };
                assert!(view.covered().shown().is_some());
                let expand = Command::Expand(TreeId::Side, id);
                if app.state().check(&expand).is_ok() {
                    run(&mut app, expand);
                }
                seen += 1;
            }
            RowKey::More(id) => _ = run(&mut app, Command::ReadMore(TreeId::Side, id)),
            RowKey::Unreadable(..) => panic!("{next:?}"),
        }
    }
    println!("{seen} contexts");
    assert!(seen > 1);
    run(&mut app, Command::Open(Location::HOME));
    run(&mut app, Command::Write(Field::Search, "ghost".into()));
    app.take_focus();
    app.focus_is(Focus::Header(InHeader::Search));
    assert_eq!(app.press(&Press::from(Key::Enter)), Some(Ok(())));
    finish(&mut app);
    let View::Search(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let found = view.asked().unwrap().found.shown().unwrap();
    println!("{} matches", found.matches.found.len());
    assert!(!found.matches.found.is_empty());
}

#[test]
#[ignore = "it needs this experiment's own Mikoshi running"]
fn a_context_is_made_renamed_moved_taken_back_and_deleted() {
    let mut app = app(Access::ReadWrite);
    let made = format!("mikoshi-state-test-{}", std::process::id());
    run(&mut app, Command::Begin(Task::CreateContext));
    run(&mut app, Command::Write(Field::Name, made.clone()));
    let confirm = Focus::Dialog(InDialog::Confirm);
    assert_eq!(app.click(&confirm), Some(Ok(())));
    assert_eq!(finish(&mut app), [format!("Created {made}.")]);
    let top = app.state().selected();
    assert_ne!(top, ContextId::ROOT);
    let _cleanup = Cleanup(top);

    let child = |text: &str| {
        Command::Change(Change::CreateContext(NewContext {
            parent: top,
            name: Name::new(text).unwrap(),
            filter: None,
        }))
    };
    run(&mut app, child("a"));
    let a = app.state().selected();
    run(&mut app, child("b"));
    let b = app.state().selected();
    let rename = Change::RenameContext(b, Name::new("c").unwrap());
    assert_eq!(run(&mut app, Command::Change(rename)), ["Renamed b to c."]);
    let to = Move {
        parent: a,
        name: None,
    };
    run(&mut app, Command::Change(Change::MoveContext(b, to)));
    assert_eq!(app.state().search_prompt(), format!("Search {made}/a/c"));
    run(&mut app, Command::Undo);
    run(&mut app, Command::Undo);
    assert_eq!(app.state().search_prompt(), format!("Search {made}/b"));

    run(&mut app, Command::Open(Location::Context(top)));
    run(&mut app, Command::Begin(Task::DeleteContext));
    assert_eq!(app.click(&confirm), Some(Ok(())));
    finish(&mut app);
    let Some(Dialog::DeleteContext { descendants, .. }) = app.state().dialog() else {
        panic!("{:?}", app.state().dialog());
    };
    assert_eq!(*descendants, 2);
    assert_eq!(app.click(&confirm), Some(Ok(())));
    assert_eq!(finish(&mut app), ["Deleted the context."]);
    assert_eq!(app.state().location(), Location::HOME);
}
