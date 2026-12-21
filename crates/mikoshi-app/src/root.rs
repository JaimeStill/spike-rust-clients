//! The composition root: it declares every piece of the app and what each needs, and hands the declaration to the
//! [lifecycle](crate::lifecycle) coordinator, which runs it. Nothing beneath it constructs a dependency.
//!
//! **Owns** the composition. **Derives** each piece from the [`Entry`] the entrypoint hands it, and keeps none of
//! them after [`run`] returns.
//!
//! The order it declares: the claim on being the one copy, then the Reactor that watches the sets, and last the
//! window, which is the edge: inside it the network client, the runtime, the disk and the settings it holds, the
//! state's app on them, the themes, and the screen. When the window closes, what the person chose is written
//! before anything shuts down.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use mikoshi_state::app::App;
use mikoshi_state::disk::Disk;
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
use crate::lifecycle::{Ended, Failure, Lifecycle, Part, Subsystem};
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
    let wake = {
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
    let watched = entry
        .sets
        .iter()
        .map(|(_, folder)| folder.clone())
        .collect();
    let mut lifecycle = Lifecycle::default();
    lifecycle.add(Subsystem {
        name: "instance",
        needs: Vec::new(),
        part: Part::both(Instance::new(entry.folders.state.join("instance"), raise)),
    });
    lifecycle.add(Subsystem {
        name: "catalog",
        needs: vec!["instance"],
        part: Part::both(CatalogWatcher::new(
            watched,
            WATCHING,
            Orders {
                to,
                wake: wake.clone(),
            },
        )),
    });
    let window = move || open(&entry, &waker, wake, orders);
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

/// The edge: opens the window on the service, and keeps what the person chose once it closes.
fn open(
    entry: &Entry,
    waker: &Arc<OnceLock<Waker>>,
    wake: Arc<dyn Fn() + Send + Sync>,
    orders: Receiver<Order>,
) -> Result<(), String> {
    // Plain `http://` reaches this machine alone, as the client's options have it.
    let options = native_sdk::client::Options::default();
    let client =
        Client::new(&entry.service, Access::ReadWrite, options).map_err(|it| it.to_string())?;
    let runtime = Arc::new(Runtime::new().map_err(|it| it.to_string())?);
    let (disk, left) = Disk::open(&entry.folders, client);
    let opening = Opening {
        left,
        ..Opening::default()
    };
    let app = App::new(
        disk,
        runtime,
        opening,
        mikoshi_state::service::Options::default(),
        move || wake(),
    );
    let themes = Themes::read(entry.sets.clone()).map_err(|it| it.to_string())?;
    let dark = entry.dark;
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
    let app = shell.and_then(|shell| shell.screen.into_app());
    if let Some(mut app) = app
        && !keep_settings(&mut app, KEEPING)
    {
        return Err("what you chose last couldn't be kept in time".to_owned());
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
