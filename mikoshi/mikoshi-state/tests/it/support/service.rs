//! The service on loopback for the runner, with what one test scripts of it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use mikoshi_domain::contexts::{Name, NewContext};
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_fixture::answers::{PDF, ROOT, SHARE, TOUR, problem};
use mikoshi_fixture::contexts::Context;
use mikoshi_fixture::pages::USUAL;
use mikoshi_fixture::server::{Received, SOON, Service, respond, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::Change;
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;

pub fn id(text: &str) -> ContextId {
    text.parse().unwrap()
}

pub fn pdf() -> ItemId {
    PDF.parse().unwrap()
}

pub fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

/// The usual service, with an answer of `special`'s own where it gives one, and none where that is `Some(None)`.
pub fn service(
    special: impl Fn(&Received) -> Option<Option<(u16, String)>> + Send + Sync + 'static,
) -> Service {
    Store::usual().serve(move |request, stream| {
        let special = special(request);
        if let Some(Some((status, body))) = &special {
            respond(stream, *status, body);
        }
        special.is_some()
    })
}

pub fn opened(service: &Service, path: &str) -> App {
    let start = Start {
        location: Location::read(path),
        is_live: false,
        ..Start::default()
    };
    let options = Options {
        pauses: vec![Duration::from_millis(1); 2],
        ..Options::default()
    };
    let mut app = App::new(
        Disk::none(service.client()),
        Arc::new(runtime()),
        start,
        options,
        || {},
    );
    assert_eq!(super::finished(&mut app, SOON).told, [""; 0]);
    assert!(app.state().waits_for().is_empty());
    service.arrived();
    app
}

pub fn lines(service: &Service) -> Vec<String> {
    let lines = service.arrived().into_iter().map(|request| request.line);
    lines.filter(|line| !line.starts_with("GET")).collect()
}

pub fn create(text: &str) -> Change {
    Change::CreateContext(NewContext {
        parent: id(SHARE),
        name: name(text),
        filter: None,
    })
}

/// The usual service. With `others`, someone else renames the tour context to "theirs" right after the first
/// rename, and with `loses`, that one gets no answer.
pub fn shared(others: bool, loses: bool) -> Service {
    let renames = AtomicUsize::new(0);
    let store = Store::usual();
    let contexts = store.contexts.clone();
    store.serve(move |request, stream| {
        if !request.line.starts_with("PUT") || renames.fetch_add(1, Ordering::SeqCst) > 0 {
            return false;
        }
        let (status, body) = contexts.answer(request, USUAL).unwrap();
        if others {
            contexts.rename(TOUR, "theirs").unwrap();
        }
        if !loses {
            respond(stream, status, &body);
        }
        true
    })
}

/// The usual service with the tour context in the root. The first move of it gets no answer, and moves it only when
/// `works`. With `refuses`, everything after that is refused.
pub fn moving(works: bool, refuses: bool) -> Service {
    let moves = AtomicUsize::new(0);
    let store = Store::usual();
    let contexts = store.contexts.clone();
    contexts.put(Context::new(TOUR, ROOT, "tour"));
    store.serve(move |request, stream| {
        let is_move = request.line.starts_with("POST");
        if is_move && moves.fetch_add(1, Ordering::SeqCst) == 0 {
            if works {
                contexts.answer(request, USUAL).unwrap();
            }
            return true;
        }
        let is_refused = refuses && moves.load(Ordering::SeqCst) > 0;
        if is_refused {
            let (status, body) = problem(403, "no", "");
            respond(stream, status, &body);
        }
        is_refused
    })
}
