//! Finding a chat, by commands alone, against this experiment's own Mikoshi. It makes its own contexts and chats, and removes
//! them by their ids. It asks no agent.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::live::{Cleanup, app, client, new_context, run};
use mikoshi_domain::chat::{SessionName, Sessions};
use mikoshi_domain::contexts::{Contexts, Name, NewContext};
use mikoshi_domain::id::{ContextId, SessionId};
use mikoshi_fixture::server::{SOON, runtime};
use mikoshi_state::app::App;
use mikoshi_state::command::{Command, Field, Task};
use mikoshi_state::location::Location;
use mikoshi_state::tree::TreeId;
use native_core::request::Access;
use native_fixture::server::once;

fn listed(app: &App) -> Vec<SessionId> {
    let entries = app.state().conversations().unwrap().entries().iter();
    entries.flatten().map(|it| it.session.id).collect()
}

fn find(app: &mut App, text: &str) -> (Vec<SessionId>, Vec<String>) {
    let told = run(app, Command::Write(Field::Chats, text.to_owned()));
    assert_eq!(app.state().chats_trouble(), None);
    (listed(app), told)
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_chat_is_found_by_its_name_and_its_contexts() {
    let mut first = app(Access::ReadOnly);
    run(&mut first, Command::Open(Location::Chats));
    run(&mut first, Command::Write(Field::Chats, "a".to_owned()));
    if let Some(why) = first.state().chats_trouble() {
        println!("LEFT OUT, as long as the service that runs is older: {why}");
        return;
    }
    let sessions = Sessions::new(client(Access::ReadWrite));
    let outer = new_context("Finding a chat");
    let _outer = Cleanup(outer);
    let new = NewContext {
        parent: outer,
        name: Name::new("Ärzte im Nordhafen").unwrap(),
        filter: None,
    };
    let contexts = Contexts::new(client(Access::ReadWrite));
    let inner = runtime().block_on(contexts.create(&new, &once())).unwrap();
    let inner = inner.id();
    let chat = |on: ContextId, name: &str| {
        runtime().block_on(async {
            let made = sessions.create(on, &once()).await.unwrap().id;
            let name = SessionName::new(name).unwrap();
            sessions.rename(on, made, &name, &once()).await.unwrap();
            made
        })
    };
    let ghosts = chat(outer, "Quarterly GHOSTS, 100% of them_all");
    let radio = chat(inner, "Radio");
    let many: Vec<_> = (0..25)
        .map(|it| chat(inner, &format!("Paged {it}")))
        .collect();

    let mut app = app(Access::ReadWrite);
    run(&mut app, Command::Open(Location::Chats));
    let (found, told) = find(&mut app, "ghosts  QUARTER");
    assert_eq!(found, [ghosts]);
    assert_eq!(told, ["One chat was found."]);
    // What a pattern of the database would take for anything is only itself.
    assert_eq!(find(&mut app, "100% them_all").0, [ghosts]);
    assert_eq!(find(&mut app, "10_%").0, []);
    // By the name of the context that it is in.
    assert_eq!(find(&mut app, "Ärzte radio").0, [radio]);
    // This one isn't the program's own: it depends on the database.
    println!(
        "other case beyond ASCII: {:?}",
        find(&mut app, "ÄRZTE radio")
    );

    let (first, told) = find(&mut app, "paged");
    println!("{} of the first page, {told:?}", first.len());
    assert!(first.len() < many.len());
    run(&mut app, Command::ReadMoreConversations);
    let mut all = listed(&app);
    all.sort_unstable();
    let mut many = many;
    many.sort_unstable();
    assert_eq!(all, many);

    find(&mut app, "");
    run(&mut app, Command::Begin(Task::LookWithin));
    run(&mut app, Command::LookWithin(Some(outer)));
    assert_eq!(find(&mut app, "radio").0, [radio], "beneath it too");
    run(&mut app, Command::Begin(Task::LookWithin));
    run(&mut app, Command::Expand(TreeId::Target, outer));
    run(&mut app, Command::LookWithin(Some(inner)));
    let (found, told) = find(&mut app, "ghosts");
    assert_eq!(
        (found.len(), told),
        (0, vec!["No chat was found.".to_owned()])
    );
    assert!(app.state().finds_no_chat());

    // Another deletes the context that was chosen.
    drop(Cleanup(inner));
    app.wait_until(SOON, |state| state.chats_within().is_none());
    println!("{:?}", app.state().chats_trouble());
    assert!(
        app.state()
            .chats_trouble()
            .is_some_and(|it| it.contains("Ärzte im Nordhafen is gone"))
    );
    app.wait_until(SOON, |state| {
        let shown = state.conversations().unwrap().entries();
        shown.iter().flatten().any(|it| it.session.id == ghosts)
    });
    assert_eq!(listed(&app), [ghosts]);
}
