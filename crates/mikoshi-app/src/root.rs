//! The composition root: it declares every piece of the app and what each needs, and hands the declaration to the
//! [lifecycle](crate::lifecycle) coordinator, which runs it. Nothing beneath it constructs a dependency.
//!
//! **Owns** the composition. **Derives** each piece from the [`Entry`] the entrypoint hands it, and keeps none of
//! them after [`run`] returns.
//!
//! Cold, it makes only handles: nothing reads a disk or starts a thread before the run. The subsystems, with what
//! each needs:
//!
//! | Subsystem | Needs | Starts by | Shuts down by |
//! |---|---|---|---|
//! | `instance` | | claiming the one copy, or handing over | letting go of the claim |
//! | `client` | | making the network client | |
//! | `runtime` | | starting the threads | cancelling what still runs |
//! | `themes` | | reading the catalog of sets | |
//! | `disk` | `instance`, `client` | opening the folders for the client's service | |
//! | `state` | `disk`, `runtime` | opening the state's app on them | writing the person's last choices |
//! | `catalog` | `instance` | watching the sets' folders (a Reactor) | stopping |
//!
//! The window is the edge, run once all have started: it takes the state's app and the themes, and gives the app
//! back when it closes, so that `state` shuts down first and writes what the person chose. Where the app needs the
//! window to wake it, it gets a [`Waker`] handle the root makes and the window fills when it opens, since the
//! window's own waker exists only once the event loop runs, after every subsystem has started.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use mikoshi_state::app::App;
use mikoshi_state::disk::{Disk, Left};
use mikoshi_state::state::Start as Opening;
use native_components::Themes;
use native_components::tokens::Source;
use native_demo::client::Client as Screen;
use native_egui::Waker;
use native_sdk::client::{Access, Client};
use native_sdk::folders::Folders;
use native_sdk::runtime::Runtime;
use native_toolkit::{Backend, Input, Page, Ui};

use crate::instance::Instance;
use crate::lifecycle::{Ended, Failure, Late, Lifecycle, Part, Shutdown, Start, Subsystem};
use crate::reactors::{CatalogWatcher, Order, Orders};

/// How long the person's last choices have to reach the disk once the window has closed.
pub const KEEPING: Duration = Duration::from_secs(5);
/// How often the sets' folders are looked at.
const WATCHING: Duration = Duration::from_secs(1);

/// What the entrypoint hands the root: the process's own facts, which it alone reads.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The person's folders for the app.
    pub folders: Folders,
    /// The address of the service, such as `http://127.0.0.1:18080/api`.
    pub service: String,
    /// Where the system's sets and the person's are, lowest precedence first.
    pub sets: Vec<(Source, PathBuf)>,
    /// Whether the system's scheme is dark.
    pub dark: bool,
}

/// How a run ended, for the entrypoint's exit code.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The window closed, and everything shut down.
    Closed,
    /// Another copy runs, and took this launch.
    HandedOver,
    /// It couldn't run, and says why.
    Failed(String),
}

/// Runs the app that `entry` describes, and returns when it has closed and shut down.
pub fn run(entry: Entry) -> Outcome {
    let waker: Arc<OnceLock<Waker>> = Arc::new(OnceLock::new());
    let wake: Arc<dyn Fn() + Send + Sync> = {
        let waker = Arc::clone(&waker);
        Arc::new(move || {
            if let Some(waker) = waker.get() {
                waker.wake();
            }
        })
    };
    let raise = {
        let waker = Arc::clone(&waker);
        move || {
            if let Some(waker) = waker.get() {
                waker.raise();
            }
        }
    };
    let (to, orders) = mpsc::channel();
    let client = Late::new("client");
    let runtime = Late::new("runtime");
    let themes = Late::new("themes");
    let disk = Late::new("disk");
    let state = Late::new("state");
    let watched = entry
        .sets
        .iter()
        .map(|(_, folder)| folder.clone())
        .collect();
    let mut lifecycle = Lifecycle::default();
    let mut add = |name, needs: &[&'static str], part| {
        lifecycle.add(Subsystem {
            name,
            needs: needs.to_vec(),
            part,
        });
    };
    let instance = Instance::new(entry.folders.state.join("instance"), raise);
    add("instance", &[], Part::both(instance));
    let network = Network {
        service: entry.service.clone(),
        out: client.clone(),
    };
    add("client", &[], Part::start(network));
    add(
        "runtime",
        &[],
        Part::both(Threads {
            out: runtime.clone(),
        }),
    );
    let sets = Sets {
        sets: entry.sets.clone(),
        out: themes.clone(),
    };
    add("themes", &[], Part::start(sets));
    let opened = Opened {
        folders: entry.folders.clone(),
        client,
        out: disk.clone(),
    };
    add("disk", &["instance", "client"], Part::start(opened));
    let keeper = Keeper {
        disk,
        runtime,
        wake: Arc::clone(&wake),
        out: state.clone(),
    };
    add("state", &["disk", "runtime"], Part::both(keeper));
    let watcher = CatalogWatcher::new(watched, WATCHING, Orders { to, wake });
    add("catalog", &["instance"], Part::both(watcher));
    let window = || open(&state, &themes, entry.dark, &waker, orders);
    match lifecycle.run(window) {
        Ended::Ran(Ok(()), failures) if failures.is_empty() => Outcome::Closed,
        Ended::Ran(Ok(()), failures) => Outcome::Failed(said(&failures)),
        Ended::Ran(Err(why), _) => Outcome::Failed(why),
        Ended::NotStarted(_, Failure::HandedOver, _) => Outcome::HandedOver,
        Ended::NotStarted(name, failure, _) => Outcome::Failed(format!("{name}: {failure}")),
    }
}

fn said(failures: &[(&'static str, Failure)]) -> String {
    let lines: Vec<String> = failures
        .iter()
        .map(|(name, it)| format!("{name}: {it}"))
        .collect();
    lines.join("; ")
}

/// The network client, which `start` makes: it reads the system's trust store.
struct Network {
    service: String,
    out: Late<Client>,
}

impl Start for Network {
    fn start(&mut self) -> Result<(), Failure> {
        // Plain `http://` reaches this machine alone, as the client's options have it.
        let options = native_sdk::client::Options::default();
        let client = Client::new(&self.service, Access::ReadWrite, options);
        self.out
            .put(client.map_err(|it| Failure::Failed(it.to_string()))?);
        Ok(())
    }
}

/// The threads the client's futures run on.
struct Threads {
    out: Late<Arc<Runtime>>,
}

impl Start for Threads {
    fn start(&mut self) -> Result<(), Failure> {
        let runtime = Runtime::new().map_err(|it| Failure::Failed(it.to_string()))?;
        self.out.put(Arc::new(runtime));
        Ok(())
    }
}

impl Shutdown for Threads {
    /// Lets go of the threads, which cancels what still runs once the state has let go of them too.
    fn shutdown(&mut self) -> Result<(), Failure> {
        drop(self.out.take_if_there());
        Ok(())
    }
}

/// The catalog of sets.
struct Sets {
    sets: Vec<(Source, PathBuf)>,
    out: Late<Themes>,
}

impl Start for Sets {
    fn start(&mut self) -> Result<(), Failure> {
        let themes =
            Themes::read(self.sets.clone()).map_err(|it| Failure::Failed(it.to_string()))?;
        self.out.put(themes);
        Ok(())
    }
}

/// What the app keeps on this machine, opened for the client's service.
struct Opened {
    folders: Folders,
    client: Late<Client>,
    out: Late<(Disk, Left)>,
}

impl Start for Opened {
    fn start(&mut self) -> Result<(), Failure> {
        let client = self.client.with("disk", |client| client.clone());
        self.out.put(Disk::open(&self.folders, client));
        Ok(())
    }
}

/// The state's app, on the disk and the runtime. Its shutdown writes what the person chose last.
struct Keeper {
    disk: Late<(Disk, Left)>,
    runtime: Late<Arc<Runtime>>,
    wake: Arc<dyn Fn() + Send + Sync>,
    out: Late<App>,
}

impl Start for Keeper {
    fn start(&mut self) -> Result<(), Failure> {
        let (disk, left) = self.disk.take("state");
        let runtime = self.runtime.with("state", |runtime| Arc::clone(runtime));
        let opening = Opening {
            left,
            ..Opening::default()
        };
        let wake = Arc::clone(&self.wake);
        let options = mikoshi_state::service::Options::default();
        self.out
            .put(App::new(disk, runtime, opening, options, move || wake()));
        Ok(())
    }
}

impl Shutdown for Keeper {
    fn shutdown(&mut self) -> Result<(), Failure> {
        let Some(mut app) = self.out.take_if_there() else {
            return Ok(());
        };
        if keep_settings(&mut app, KEEPING) {
            Ok(())
        } else {
            Err(Failure::Failed(
                "what you chose last couldn't be kept in time".to_owned(),
            ))
        }
    }
}

/// The edge: opens the window on the state's app and the themes, and gives the app back once it closes.
fn open(
    state: &Late<App>,
    themes: &Late<Themes>,
    dark: bool,
    waker: &Arc<OnceLock<Waker>>,
    orders: Receiver<Order>,
) -> Result<(), String> {
    let app = state.take("window");
    let themes = themes.take("window");
    let window = native_egui::Options {
        title: "Mikoshi",
        size: (1280.0, 720.0),
        is_still: false,
    };
    let kept = Arc::clone(waker);
    let shell = native_egui::open(window, move |adapter, waker| {
        _ = kept.set(waker);
        Shell {
            screen: Screen::live(app, themes, dark, adapter),
            orders,
        }
    })
    .map_err(|it| it.to_string())?;
    if let Some(app) = shell.and_then(|shell| shell.screen.into_app()) {
        state.put(app);
    }
    Ok(())
}

/// Waits for the person's choices to reach the disk, for `limit` at most, and says whether they did or were
/// refused there, which the app has told already. It blocks, so it is for shutting down.
pub fn keep_settings(app: &mut App, limit: Duration) -> bool {
    app.wait_until(limit, |state| !state.is_keeping_settings());
    !app.state().is_keeping_settings()
}

/// The screen, and the orders the Reactors send it, which it runs at the start of a frame, on its own thread.
struct Shell {
    screen: Screen,
    orders: Receiver<Order>,
}

impl native_toolkit::App for Shell {
    type Id = <Screen as native_toolkit::App>::Id;
    type Command = <Screen as native_toolkit::App>::Command;

    fn begin(&mut self, input: &Input, backend: &mut dyn Backend) {
        for order in self.orders.try_iter() {
            match order {
                Order::ReadSets => self.screen.read_sets(),
            }
        }
        self.screen.begin(input, backend);
    }

    fn page(&self) -> Page<'_, Self::Id, Self::Command> {
        self.screen.page()
    }

    fn run(&mut self, command: Self::Command, backend: &mut dyn Backend) {
        self.screen.run(command, backend);
    }

    fn show(&mut self, ui: &mut Ui<'_, Self::Id>) {
        self.screen.show(ui);
    }

    fn take_focus(&mut self) -> Option<Self::Id> {
        self.screen.take_focus()
    }

    fn focus_is(&mut self, id: &Self::Id) {
        self.screen.focus_is(id);
    }
}
