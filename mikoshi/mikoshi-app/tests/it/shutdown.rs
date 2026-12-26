//! Through the coordinator, with the real keeper: what the person chose last reaches the disk however the window
//! ends, whether it closes, fails, or panics; and a window that never gives the state back is a failure, not a quiet
//! end.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mikoshi_app::reactors::Order;
use mikoshi_app::root::{Keeper, Opened, Shell, Threads, leave};
use mikoshi_fixture::server::Service as Server;
use mikoshi_state::app::App;
use mikoshi_state::command::Command;
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::settings::{self, Scheme, SetName, Setting};
use native_catalog::Themes;
use native_components::tokens::Scheme as Shade;
use native_frame::App as _;
use native_http::client::Client;
use native_http::folders::Folders;
use native_lifecycle::lifecycle::{
    Ended, Failure, Late, Lifecycle, Part, Shutdown, Start, Subsystem,
};
use native_lifecycle::orders::orders;

/// How the window ends.
#[derive(Clone, Copy, Debug)]
enum Ends {
    Closes,
    Fails,
    Panics,
    /// It keeps the state, as a system that never drops the window's program would.
    KeepsTheState,
}

/// The test's client, for the fixture's service.
struct Network(Client, Late<Client>);

impl Start for Network {
    fn start(&mut self) -> Result<(), Failure> {
        self.1.put(self.0.clone());
        Ok(())
    }
}

pub(crate) fn folders(name: &str) -> Folders {
    _ = fs::remove_dir_all(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name));
    left_in(name)
}

/// The folders of `name`, as whoever had them before left them.
fn left_in(name: &str) -> Folders {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    Folders {
        settings: folder.join("settings"),
        state: folder.join("state"),
        cache: folder.join("cache"),
        data: folder.join("data"),
    }
}

/// The state's part of the root, which opens where it was left, for a window to run in, and the state's app.
pub(crate) fn composed(
    folders: &Folders,
    server: &Server,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> (Lifecycle<'static>, Late<App>) {
    let mut lifecycle = Lifecycle::default();
    let client = lifecycle.late("client");
    let runtime = lifecycle.late("runtime");
    let disk = lifecycle.late("disk");
    let state = lifecycle.late::<App>("state");
    let add = |lifecycle: &mut Lifecycle<'static>, name, part| {
        lifecycle.add(Subsystem {
            name,
            needs: Vec::new(),
            part,
        });
    };
    add(
        &mut lifecycle,
        "client",
        Part::start(Network(server.client(), client.clone())),
    );
    add(
        &mut lifecycle,
        "runtime",
        Part::both(Threads::new(runtime.clone())),
    );
    let opened = Opened::new(folders.clone(), client.for_("disk"), None, disk.clone());
    add(&mut lifecycle, "disk", Part::start(opened));
    let keeper = Keeper::new(
        disk.for_("state"),
        runtime.for_("state"),
        (None, None),
        wake,
        state.clone(),
    );
    add(&mut lifecycle, "state", Part::both(keeper));
    (lifecycle, state)
}

/// Runs that at `at`, and a window that goes to the signals, chooses a palette and a dark scheme, then ends so.
fn run(
    folders: &Folders,
    server: &Server,
    ends: Ends,
    at: &Location,
) -> std::thread::Result<Ended<Result<(), String>>> {
    let wake = Arc::new(|| {});
    let (lifecycle, state) = composed(folders, server, wake.clone());
    let lent = state.for_("window");
    let window = || {
        let mut app = lent.take();
        if app.state().location() != *at {
            return Err(format!("it opened at {}", app.state().location()));
        }
        assert_eq!(app.run(Command::Open(Location::Signals)), Ok(()));
        let forest = Setting::Palette(SetName::new("everforest"));
        assert_eq!(
            app.run(Command::Settings(settings::Command::Set(forest))),
            Ok(())
        );
        assert_eq!(
            app.run(Command::Settings(settings::Command::Set(Setting::Scheme(
                Scheme::Dark
            )))),
            Ok(())
        );
        let themes = Themes::read(Vec::new()).unwrap_or_else(|it| panic!("the shipped sets: {it}"));
        let (_, inbox) = orders(wake);
        let shell = Shell::new((app, themes, Shade::Light), inbox, state.clone());
        match ends {
            Ends::Closes => Ok(()),
            Ends::Fails => Err("the event loop failed".to_owned()),
            Ends::Panics => panic!("a frame panicked"),
            Ends::KeepsTheState => {
                std::mem::forget(shell);
                Ok(())
            }
        }
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        lifecycle.run("window", window)
    }))
}

/// The desktop mostly answers while the window and its graphics start, and the first frame's letters are blended for what the
/// program says then.
#[test]
fn a_window_opens_on_the_ground_of_the_scheme_that_the_system_has_said_by_then() {
    let ground = |said: &[Shade]| {
        let folders = folders("shutdown-scheme");
        let server = Server::routed(|_| (404, String::new()));
        let wake = Arc::new(|| {});
        let (lifecycle, state) = composed(&folders, &server, wake.clone());
        let lent = state.for_("window");
        let window = || {
            let themes =
                Themes::read(Vec::new()).unwrap_or_else(|it| panic!("the shipped sets: {it}"));
            let (to, inbox) = orders(wake);
            for shade in said {
                assert!(to.send(Order::Prefer(*shade)));
            }
            let shell = Shell::new((lent.take(), themes, Shade::Light), inbox, state.clone());
            shell.ground()
        };
        match lifecycle.run("window", window) {
            Ended::Ran(ground, _) => ground,
            _ => panic!("it didn't start"),
        }
    };
    let light = ground(&[]);
    assert_eq!(ground(&[Shade::Dark, Shade::Light]), light);
    assert_ne!(ground(&[Shade::Dark]), light);
}

fn kept(folders: &Folders, server: &Server) -> (Scheme, SetName, Location) {
    let (_, left) = Disk::open(folders, server.client());
    (left.settings.scheme, left.settings.palette, left.place)
}

/// Says so if it is dropped. On Linux `exit` drops what its thread holds, before the libraries' own ends run, and `_exit`
/// doesn't. Windows drops it either way.
struct Told;

impl Drop for Told {
    fn drop(&mut self) {
        eprintln!("{AT_THE_END}");
    }
}

const AT_THE_END: &str = "something ran as the process ended";

/// Runs `work`, of the test `name`, in a process of its own, which leaves as the app does: that end is part of what is
/// tested, since the client's threads may still run then.
pub(crate) fn in_its_own_process(name: &str, work: fn()) {
    const CHILD: &str = "MIKOSHI_TEST_CHILD";
    /// No end but its own has it, nor has a child that found no test by that name.
    const LEFT: i32 = 7;
    thread_local!(static TOLD: Told = const { Told });
    if std::env::var_os(CHILD).is_some() {
        work();
        TOLD.with(|_| {});
        leave(LEFT);
    }
    let child = std::process::Command::new(std::env::current_exe().unwrap_or_default())
        .args(["--exact", name, "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap_or_else(|it| panic!("{it}"));
    let said = String::from_utf8_lossy(&child.stderr);
    assert_eq!(child.status.code(), Some(LEFT), "{said}");
    assert!(
        !cfg!(target_os = "linux") || !said.contains(AT_THE_END),
        "{said}"
    );
}

#[test]
fn the_last_choices_are_kept_however_the_window_ends() {
    let name = "shutdown::the_last_choices_are_kept_however_the_window_ends";
    in_its_own_process(name, keep_the_last_choices);
    // That process is gone, by the app's own way out, and a new one reads what it chose just before.
    let server = Server::routed(|_| (404, String::new()));
    let (scheme, palette, _) = kept(&left_in(LAST), &server);
    assert_eq!(
        (scheme, palette),
        (Scheme::Dark, SetName::new("everforest"))
    );
}

/// The folders that the process of the last choices uses last.
const LAST: &str = "shutdown-last";

fn keep_the_last_choices() {
    let server = Server::routed(|_| (404, String::new()));
    let chosen = (Scheme::Dark, SetName::new("everforest"), Location::Signals);
    for round in 0..5 {
        for ends in [Ends::Closes, Ends::Fails, Ends::Panics] {
            let folders = folders(&format!("shutdown-{ends:?}"));
            let ran = run(&folders, &server, ends, &Location::HOME);
            match (ends, ran) {
                (Ends::Closes, Ok(Ended::Ran(Ok(()), failures))) => assert_eq!(failures, []),
                (Ends::Fails, Ok(Ended::Ran(Err(_), failures))) => assert_eq!(failures, []),
                (Ends::Panics, Err(_)) => {}
                (ends, ran) => panic!("{ends:?}: {:?}", ran.map(|it| format!("{it:?}"))),
            }
            assert_eq!(kept(&folders, &server), chosen, "round {round}, {ends:?}");
            // The next one opens where this one was left.
            let ran = run(&folders, &server, Ends::Closes, &Location::Signals);
            assert!(
                matches!(&ran, Ok(Ended::Ran(Ok(()), failures)) if failures.is_empty()),
                "{:?}",
                ran.map(|it| format!("{it:?}"))
            );
        }
    }
    // Nothing between these choices and the process's end but the shutdown.
    let ran = run(&folders(LAST), &server, Ends::Closes, &Location::HOME);
    assert!(
        matches!(&ran, Ok(Ended::Ran(Ok(()), failures)) if failures.is_empty()),
        "{:?}",
        ran.map(|it| format!("{it:?}"))
    );
}

#[test]
fn a_window_that_keeps_the_state_is_a_failure_and_not_a_quiet_end() {
    let name = "shutdown::a_window_that_keeps_the_state_is_a_failure_and_not_a_quiet_end";
    in_its_own_process(name, keep_the_state);
}

fn keep_the_state() {
    let server = Server::routed(|_| (404, String::new()));
    let folders = folders("shutdown-kept");
    let Ok(Ended::Ran(Ok(()), failures)) =
        run(&folders, &server, Ends::KeepsTheState, &Location::HOME)
    else {
        panic!("the edge returned");
    };
    let [("state", Failure::Late(said))] = failures.as_slice() else {
        panic!("{failures:?}");
    };
    assert!(said.contains("didn't give the state back"), "{said}");
}

#[test]
fn another_service_opens_at_its_own_start_and_not_where_this_one_was_left() {
    let name = "shutdown::another_service_opens_at_its_own_start_and_not_where_this_one_was_left";
    in_its_own_process(name, open_another_service);
}

fn open_another_service() {
    let routes = |_: &_| (404, String::new());
    let (one, other) = (Server::routed(routes), Server::routed(routes));
    let folders = folders("shutdown-services");
    // Each round's window checks where it opened, and goes to the signals.
    for (server, at) in [
        (&one, Location::HOME),
        (&other, Location::HOME),
        (&one, Location::Signals),
    ] {
        let ran = run(&folders, server, Ends::Closes, &at);
        let Ok(Ended::Ran(ran, failures)) = ran else {
            panic!("it ended otherwise");
        };
        assert_eq!((ran, failures), (Ok(()), vec![]));
    }
}

#[test]
fn a_choice_still_being_written_when_the_time_is_over_is_late_and_not_cancelled() {
    let name =
        "shutdown::a_choice_still_being_written_when_the_time_is_over_is_late_and_not_cancelled";
    in_its_own_process(name, write_until_it_is_late);
}

fn write_until_it_is_late() {
    let server = Server::routed(|_| (404, String::new()));
    let folders = folders("shutdown-late");
    let mut lifecycle = Lifecycle::default();
    let (disk, runtime) = (lifecycle.late("disk"), lifecycle.late("runtime"));
    let state = lifecycle.late::<App>("state");
    disk.put(Disk::open(&folders, server.client()));
    let mut threads = Threads::new(runtime.clone());
    assert_eq!(threads.start(), Ok(()));
    let (disk, runtime) = (disk.for_("state"), runtime.for_("state"));
    let threads = runtime.get();
    let mut keeper = Keeper::new(disk, runtime, (None, None), Arc::new(|| {}), state.clone());
    assert_eq!(keeper.start(), Ok(()));
    let Some(mut app) = state.take_if_there() else {
        panic!("no state");
    };
    // Nothing is written while both of the runtime's threads are held, so lateness doesn't hang on the disk's speed.
    let (frees, freed) = channel::<()>();
    let (holds, held) = channel();
    let freed = Arc::new(Mutex::new(freed));
    let holding: Vec<_> = (0..2)
        .map(|_| {
            let (holds, freed) = (holds.clone(), Arc::clone(&freed));
            threads.spawn(async move {
                _ = holds.send(());
                _ = freed.lock().map(|it| it.recv());
            })
        })
        .collect();
    for _ in &holding {
        assert_eq!(held.recv_timeout(Duration::from_secs(10)), Ok(()));
    }
    let dark = Setting::Scheme(Scheme::Dark);
    let chosen = app.run(Command::Settings(settings::Command::Set(dark)));
    assert_eq!(chosen, Ok(()));
    state.put(app);
    let late = keeper.shutdown(Instant::now());
    assert!(matches!(late, Err(Failure::Late(_))), "{late:?}");
    // The write goes on: asked again, it ends.
    drop(frees);
    assert_eq!(keeper.shutdown(Instant::now() + keeper.limit()), Ok(()));
    assert_eq!(kept(&folders, &server).0, Scheme::Dark);
}
