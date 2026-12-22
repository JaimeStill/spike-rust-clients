//! This experiment's own Mikoshi, and an app on it.

use native_fixture::server::once;
use std::sync::Arc;
use std::time::Duration;

use mikoshi_domain::contexts::Contexts;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_fixture::server::runtime;
use mikoshi_state::app::App;
use mikoshi_state::command::Command;
use mikoshi_state::disk::Disk;
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;
use native_core::request::Access;
use native_http::cache::Cache;
use native_http::client::Client;

/// Its address is fixed, so that no test can write to another.
const OWN: &str = "http://127.0.0.1:18080/api";
const LONG: Duration = Duration::from_secs(30);

pub fn client(access: Access) -> Client {
    Client::new(OWN, access, native_http::client::Options::default()).unwrap()
}

pub fn app(access: Access) -> App {
    let runtime = Arc::new(runtime());
    let folder = concat!(env!("CARGO_TARGET_TMPDIR"), "/live-content");
    let mut disk = Disk::none(client(access));
    disk.cache = Some(Cache::new(folder, 1 << 28));
    let start = Start::default();
    let mut app = App::new(disk, runtime, start, Options::default(), || {});
    finish(&mut app);
    app
}

pub fn finish(app: &mut App) -> Vec<String> {
    let taken = super::finished(app, LONG);
    assert!(app.state().waits_for().is_empty());
    taken.told
}

pub fn run(app: &mut App, command: Command) -> Vec<String> {
    assert_eq!(app.run(command), Ok(()));
    finish(app)
}

/// Deletes the context a test made, with what is in it, when it ends early.
pub struct Cleanup(pub ContextId);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let contexts = Contexts::new(client(Access::ReadWrite));
        runtime().block_on(async {
            if let Err(Error::Unconfirmed { descendants }) =
                contexts.delete(self.0, 0, &once()).await
            {
                _ = contexts.delete(self.0, descendants, &once()).await;
            }
        });
    }
}
