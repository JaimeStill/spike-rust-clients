//! The service on loopback for the runner, with a small tree behind it.

use std::sync::Arc;
use std::time::Duration;

use mikoshi_domain::contexts::{Name, NewContext};
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_fixture::answers::{
    self, PDF, ROOT, SHARE, TOUR, hit, occurrence, page, problem, root,
};
use mikoshi_fixture::server::{Received, SOON, Service, respond, runtime};
use mikoshi_state::app::{App, Options};
use mikoshi_state::command::Change;
use mikoshi_state::location::Location;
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

/// Share in the root, and tour in share with the one item.
pub fn usual(request: &Received) -> (u16, String) {
    let share = || answers::context(SHARE, ROOT, "share");
    let tour = || answers::context(TOUR, SHARE, "tour");
    let held = || answers::item(PDF, "a.pdf").replace(SHARE, TOUR);
    let line = request.line.as_str();
    let (line, _) = line.split_once('?').unwrap_or((line, ""));
    let parts: Vec<&str> = line.split('/').collect();
    let body = match parts[..] {
        ["GET ", "api", "contexts", ROOT, "path"] => format!("[{}]", root()),
        ["GET ", "api", "contexts", SHARE, "path"] => format!("[{},{}]", root(), share()),
        ["GET ", "api", "contexts", TOUR, "path"] => {
            format!("[{},{},{}]", root(), share(), tour())
        }
        ["GET ", "api", "contexts", ROOT, "children"] => page(&[share()]),
        ["GET ", "api", "contexts", SHARE, "children"] => page(&[tour()]),
        ["GET ", "api", "contexts", _, "children"] => page(&[]),
        ["GET ", "api", "contexts", _, "items"] => page(&[held(), held()]),
        ["GET ", "api", "contexts", _, "search"] => {
            let hits = [hit("a ghost", &[occurrence(PDF, "text")])];
            answers::answer(&hits, r#"{"ran":true}"#)
        }
        ["GET ", "api", "contexts", SHARE] | ["PUT ", "api", "contexts", SHARE] => share(),
        ["GET ", "api", "contexts", TOUR] => tour(),
        ["PUT ", "api", "contexts", TOUR] => {
            let (_, name) = request.body.split_once(r#""name":""#).unwrap();
            answers::context(TOUR, SHARE, name.trim_end_matches(r#""}"#))
        }
        ["POST ", "api", "contexts", TOUR, "move"] => answers::context(TOUR, ROOT, "tour"),
        ["GET ", "api", "items", PDF] => held(),
        ["POST ", "api", "contexts"] => return (201, tour()),
        ["DELETE ", ..] => return (204, String::new()),
        _ => return problem(404, "no such thing", ""),
    };
    (200, body)
}

/// The service, with an answer of `special`'s own where it gives one, and none where that is `Some(None)`.
pub fn service(
    special: impl Fn(&Received) -> Option<Option<(u16, String)>> + Send + Sync + 'static,
) -> Service {
    Service::handled(move |request, stream| {
        if let Some((status, body)) = special(request).unwrap_or_else(|| Some(usual(request))) {
            respond(stream, status, &body);
        }
    })
}

pub fn opened(service: &Service, path: &str) -> App {
    let start = Start {
        location: Location::read(path),
        ..Start::default()
    };
    let options = Options {
        pauses: vec![Duration::from_millis(1); 2],
    };
    let mut app = App::new(
        &service.client(),
        Arc::new(runtime()),
        start,
        options,
        || {},
    );
    assert_eq!(app.finish(SOON), []);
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
