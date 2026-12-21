//! The app on this experiment's own Mikoshi lists its contexts through the client, the runtime, and the state's
//! app, as the window shows them.

use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use mikoshi_domain::id::ContextId;
use mikoshi_fixture::server::runtime;
use mikoshi_state::app::App;
use mikoshi_state::disk::Disk;
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;
use mikoshi_state::tree::{Rest, Shows, TreeId};
use native_sdk::client::{Access, Client};

/// Its address is fixed, so that no test can reach another.
const OWN: &str = "http://127.0.0.1:18080/api";

fn is_up() -> bool {
    let address = SocketAddr::from(([127, 0, 0, 1], 18080));
    TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_ok()
}

#[test]
fn the_app_lists_the_contexts_of_the_running_service() {
    if !is_up() {
        // Nextest has no skip decided while running, so this one passes and says why.
        eprintln!(
            "skipped: this experiment's own Mikoshi isn't running; `mise run stack:up` starts it"
        );
        return;
    }
    let client = Client::new(
        OWN,
        Access::ReadOnly,
        native_sdk::client::Options::default(),
    )
    .unwrap();
    let start = Start {
        is_live: false,
        ..Start::default()
    };
    let mut app = App::new(
        Disk::none(client),
        Arc::new(runtime()),
        start,
        Options::default(),
        || {},
    );
    app.finish(Duration::from_secs(30));
    let tree = app.state().tree(TreeId::Side).unwrap();
    // Those beneath the root, by name: a row that says a read failed or goes on is no context.
    let names: Vec<&str> = tree
        .rows()
        .filter(|row| row.level == 2)
        .filter_map(|row| match row.shows {
            Shows::Context { name, .. } => Some(name),
            _ => None,
        })
        .collect();
    println!("beneath the root: {names:?}");
    assert!(!names.is_empty(), "{:?}", tree.rest(ContextId::ROOT));
    let rest = tree.rest(ContextId::ROOT);
    assert!(matches!(rest, Some(Rest::End | Rest::More(_))), "{rest:?}");
}
