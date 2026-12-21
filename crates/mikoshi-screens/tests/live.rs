//! The screen over the state's app, as `mikoshi-app` composes it, on a stand-in service: what the service answers
//! in its own time reaches the screen by the frames alone, with nothing pressed.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use mikoshi_fixture::answers::{PDF, ROOT, SHARE, context, item, page, root};
use mikoshi_fixture::server::{Service as Server, runtime};
use mikoshi_screens::Screen;
use mikoshi_screens::screen::Id;
use mikoshi_state::app::App;
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::InView;
use mikoshi_state::state::Start;
use native_components::Themes;
use native_own::Window;
use native_sdk::folders::Folders;
use native_toolkit::App as _;
use native_toolkit::contract::{Driver, Watched};

/// Ten times what the answers take on a loaded machine.
const LIMIT: Duration = Duration::from_secs(10);

fn answer(request: &mikoshi_fixture::server::Received) -> (u16, String) {
    let (line, _) = request.line.split_once('?').unwrap_or((&request.line, ""));
    let parts: Vec<&str> = line.split('/').collect();
    let body = match parts[..] {
        ["GET ", "api", "contexts", ROOT, "path"] => format!("[{}]", root()),
        ["GET ", "api", "contexts", ROOT, "children"] => page(&[context(SHARE, ROOT, "share")]),
        ["GET ", "api", "contexts", _, "items"] => page(&[item(PDF, "ghost-tape.pdf")]),
        _ => return (404, String::new()),
    };
    (200, body)
}

fn folders() -> Folders {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("live");
    _ = std::fs::remove_dir_all(&folder);
    Folders {
        settings: folder.join("s"),
        state: folder.join("t"),
        cache: folder.join("c"),
        data: folder.join("d"),
    }
}

/// The name the screen gives the item's link, once it shows one.
fn shown(window: &Window<Screen<App>>) -> Option<String> {
    let item = PDF.parse().unwrap_or_else(|it| panic!("{it}"));
    let link = Id::View(InView::Item(item));
    window.app().page().find(&link).map(|it| it.name)
}

#[test]
fn what_the_service_answers_reaches_the_screen_by_the_frames_alone() {
    // The service holds every answer until the window is open, so that the screen's own first settle finds none,
    // and only the window's frames can take them in.
    let open = Arc::new(AtomicBool::new(false));
    let is_open = Arc::clone(&open);
    let server = Server::routed(move |request| {
        while !is_open.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        answer(request)
    });
    let (disk, left) = Disk::open(&folders(), server.client());
    let (rung, ring) = mpsc::channel();
    let start = Start {
        left,
        ..Start::default()
    };
    let options = mikoshi_state::service::Options::default();
    let app = App::new(disk, Arc::new(runtime()), start, options, move || {
        _ = rung.send(());
    });
    let themes = Themes::read(Vec::new()).unwrap_or_else(|it| panic!("the shipped sets: {it}"));
    let mut window = Window::open(
        (1280.0, 720.0),
        Watched::new(Screen::new(app, themes, false)),
    );
    open.store(true, Ordering::Release);
    while shown(&window).is_none() {
        // The app rings when an answer has come; only a frame takes it in.
        assert!(ring.recv_timeout(LIMIT).is_ok(), "no answer was shown");
        window.frame();
    }
    assert_eq!(shown(&window).as_deref(), Some("ghost-tape.pdf"));
}
