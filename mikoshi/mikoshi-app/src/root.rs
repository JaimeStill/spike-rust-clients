//! The composition root: it declares every piece of the app and what each needs, and hands the declaration to the
//! [lifecycle](native_lifecycle::lifecycle) coordinator, which runs it. Nothing beneath it constructs a dependency.
//!
//! **Owns** the composition. **Derives** each piece from the [`Entry`] the entrypoint hands it, and keeps none of
//! them after [`run`] returns.
//!
//! Cold, it makes only handles: nothing reads a disk or starts a thread before the run. The subsystems, with what
//! each needs:
//!
//! | Subsystem | Needs | Starts by | Shuts down by |
//! |---|---|---|---|
//! | `instance` | | claiming the one copy, or handing over; what is wrong with the claim is its value | taking no more handovers; the claim goes with the process |
//! | `client` | | making the network client | |
//! | `runtime` | | starting the threads | cancelling what still runs |
//! | `themes` | | reading the catalog of sets | |
//! | `disk` | reads `client` and `instance` | opening the folders for the client's service | |
//! | `state` | reads `disk`, `runtime` | opening the state's app on them | writing the person's last choices |
//! | `catalog` | `instance` | watching the sets' folders (a Reactor) | stopping |
//! | `scheme` | `instance` | following the scheme the system prefers (a Reactor), where nothing stands in for it | stopping |
//!
//! The window is the edge, called `window`, run once all have started: it reads the state's app and the themes, and gives the app
//! back when it closes, so that `state` shuts down first and writes what the person chose. Where the app needs the
//! window to wake it, it gets a [`Waker`] handle the root makes and the window fills when it opens, since the
//! window's own waker exists only once the event loop runs, after every subsystem has started.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use mikoshi_domain::content::pdf::{Pdfs, Program};
use mikoshi_domain::content::recording::Recordings;
use mikoshi_domain::content::recording::video::Helper;
use mikoshi_domain::time::Zone;
use mikoshi_screens::screen::Command as ScreenCommand;
use mikoshi_state::app::App;
use mikoshi_state::disk::{Disk, Left};
use mikoshi_state::location::Location;
use mikoshi_state::state::Start as Opening;
use native_catalog::{Source, Themes};

/// The client's own screen, over the state's app on the service.
type Screen = mikoshi_screens::Screen<App>;
use native_catalog::Resolving;
use native_components::tokens::Scheme;
use native_core::request::Access;
use native_egui::Waker;
use native_frame::Effect;
use native_http::client::Client;
use native_http::folders::Folders;
use native_http::runtime::Runtime;
use native_surface::{Backend, Color, Input};
use native_view::{Page, Pressing, Ui};

use crate::claim;
use crate::reactors::{CatalogWatcher, Order, SchemeWatcher};
use native_lifecycle::instance::{Instance, Launch, Trouble};
use native_lifecycle::lifecycle::{
    Ended, Failure, Late, Lifecycle, Need, Part, Shutdown, Start, Subsystem,
};
use native_lifecycle::orders::{Inbox, orders};
use native_open::opener::Opener;

/// This experiment's own Mikoshi: the one service the app may write to, until a person's keys and consent exist.
/// A development address, which a shipped program must not fall back on.
pub const OWN: &str = "http://127.0.0.1:18080/api";

/// What the app may do at the service at `address`: change things only at this experiment's own, as it is written
/// here, and only read anywhere else, by the SDK's read-only mode. `only_reads` asks for that mode there too; nothing
/// asks for more than the address allows.
pub fn access_to(address: &str, only_reads: bool) -> Access {
    if address == OWN && !only_reads {
        Access::ReadWrite
    } else {
        Access::ReadOnly
    }
}

/// How long the person's last choices have to reach the disk once the window has closed.
pub const KEEPING: Duration = Duration::from_secs(5);
/// How long a launch waits for a running copy to come to the front, or to end once it has closed: longer than
/// all that copy's subsystems have to shut down, one after the other: [`KEEPING`], and the common limit for each of the
/// two that stop a thread, `catalog` and `instance`.
const PATIENCE: Duration = Duration::from_secs(10);
/// How often the sets' folders are looked at.
const WATCHING: Duration = Duration::from_secs(1);

/// What the entrypoint hands the root: the process's own facts, which it alone reads.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The person's folders for the app.
    pub folders: Folders,
    /// The address of the service, such as `http://127.0.0.1:18080/api`.
    pub service: String,
    /// What the app may do there, which travels with the address: [`access_to`] says which.
    pub access: Access,
    /// Where what the person downloads goes, if the system says.
    pub downloads: Option<PathBuf>,
    /// Where the system's sets and the person's are, lowest precedence first.
    pub sets: Vec<(Source, PathBuf)>,
    /// Where the system's font files and the person's are, beside the system's own fonts.
    pub fonts: Vec<PathBuf>,
    /// What stands in for the scheme the system prefers, which is asked where this is `None`.
    pub scheme: Option<Scheme>,
    /// Where the app opens, or `None` for where it was left. A launch that hands over to a running copy takes that one nowhere.
    pub location: Option<Location>,
    /// The host's request that the app stop, which the entrypoint traps.
    pub stop: Stop,
    /// The token the launcher gave this launch to take the focus with (`XDG_ACTIVATION_TOKEN`), which a launch
    /// that hands over passes on to the running copy.
    pub token: Option<String>,
}

/// The host's way of asking the app to stop, such as a signal at log-out, which the entrypoint traps: it is
/// answered as the person closing the window, so that everything shuts down through the coordinator and what the
/// person chose is written.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<Asked>);

#[derive(Debug, Default)]
struct Asked {
    is_asked: AtomicBool,
    window: OnceLock<Waker>,
}

impl Stop {
    /// Asks the app to stop: the window closes, or doesn't open. It never blocks, so a signal's thread may call it.
    pub fn ask(&self) {
        self.0.is_asked.store(true, Ordering::Release);
        if let Some(window) = self.0.window.get() {
            window.close();
        }
    }

    /// Whether it was asked to.
    pub fn is_asked(&self) -> bool {
        self.0.is_asked.load(Ordering::Acquire)
    }

    /// Notes the window once it opens, and closes it at once if the request came first.
    fn opened(&self, waker: Waker) {
        let waker = self.0.window.get_or_init(|| waker);
        if self.is_asked() {
            waker.close();
        }
    }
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
    let is_open = Arc::new(AtomicBool::new(false));
    // A launch handed over while the window is open brings it to the front; before it opens, or once it has
    // closed, the launch waits instead, so that it neither vanishes nor runs beside this one.
    let raise = {
        let (waker, is_open) = (Arc::clone(&waker), Arc::clone(&is_open));
        move |token| match waker.get() {
            Some(waker) if is_open.load(Ordering::Acquire) => {
                waker.raise(token);
                true
            }
            _ => false,
        }
    };
    let (to, inbox) = orders(Arc::clone(&wake));
    let mut lifecycle = Lifecycle::default();
    let client = lifecycle.late("client");
    let runtime = lifecycle.late("runtime");
    let themes = lifecycle.late("themes");
    let disk = lifecycle.late("disk");
    let state = lifecycle.late("state");
    let told = lifecycle.late("instance");
    let watched = entry
        .sets
        .iter()
        .map(|(_, folder)| folder.clone())
        .collect();
    // Only a need that orders without a value is named here; a reader declares its need of a value by its handle.
    let mut add = |name, needs: &[&'static str], part| {
        lifecycle.add(Subsystem {
            name,
            needs: needs.to_vec(),
            part,
        });
    };
    let launch = Launch {
        folder: entry.folders.state.clone(),
        token: entry.token.clone(),
    };
    let instance = Instance::new(launch, raise, PATIENCE, told.clone());
    add("instance", &[], Part::both(instance));
    let network = Network {
        service: entry.service.clone(),
        access: entry.access,
        out: client.clone(),
    };
    add("client", &[], Part::start(network));
    add("runtime", &[], Part::both(Threads::new(runtime.clone())));
    let sets = Sets {
        sets: entry.sets.clone(),
        out: themes.clone(),
    };
    add("themes", &[], Part::start(sets));
    let opened = Opened::new(
        entry.folders.clone(),
        client.for_("disk"),
        Some(told.for_("disk")),
        disk.clone(),
    );
    add("disk", &[], Part::start(opened));
    let keeper = Keeper::new(
        disk.for_("state"),
        runtime.for_("state"),
        (entry.location, entry.downloads),
        wake,
        state.clone(),
    );
    add("state", &[], Part::both(keeper));
    let watcher = CatalogWatcher::new(watched, WATCHING, to.clone());
    add("catalog", &["instance"], Part::both(watcher));
    if entry.scheme.is_none() {
        add("scheme", &["instance"], Part::both(SchemeWatcher::new(to)));
    }
    let scheme = entry.scheme.unwrap_or_default();
    let (lent, sets) = (state.for_("window"), themes.for_("window"));
    let front = Front {
        waker,
        is_open,
        stop: entry.stop.clone(),
    };
    let window = || open(&lent, &state, (&sets, scheme), &entry.fonts, &front, inbox);
    match lifecycle.run("window", window) {
        Ended::Ran(Ok(()), failures) if failures.is_empty() => Outcome::Closed,
        Ended::Ran(Ok(()), failures) => Outcome::Failed(said(&failures)),
        Ended::Ran(Err(why), _) => Outcome::Failed(why),
        Ended::NotStarted(_, Failure::HandedOver, _) => Outcome::HandedOver,
        Ended::NotStarted(name, failure, _) => {
            Outcome::Failed(format!("{name}: {}", claim::why(&failure)))
        }
    }
}

fn said(failures: &[(&'static str, Failure)]) -> String {
    let lines: Vec<String> = failures
        .iter()
        .map(|(name, it)| format!("{name}: {}", claim::why(it)))
        .collect();
    lines.join("; ")
}

/// The network client, which `start` makes: it reads the system's trust store.
struct Network {
    service: String,
    access: Access,
    out: Late<Client>,
}

impl Start for Network {
    fn start(&mut self) -> Result<(), Failure> {
        // Plain `http://` reaches this machine alone, as the client's options have it.
        let options = native_http::client::Options::default();
        let client = Client::new(&self.service, self.access, options);
        self.out
            .put(client.map_err(|it| Failure::Failed(it.in_log().to_string()))?);
        Ok(())
    }
}

/// The threads the client's futures run on.
pub struct Threads {
    out: Late<Arc<Runtime>>,
}

impl Threads {
    /// The subsystem that starts the threads, and puts them in `out`.
    pub fn new(out: Late<Arc<Runtime>>) -> Self {
        Self { out }
    }
}

impl Start for Threads {
    fn start(&mut self) -> Result<(), Failure> {
        let runtime = Runtime::new().map_err(|it| Failure::Failed(it.in_log().to_string()))?;
        self.out.put(Arc::new(runtime));
        Ok(())
    }
}

impl Shutdown for Threads {
    /// Lets go of the threads, which cancels what still runs once the state has let go of them too. It never waits.
    fn shutdown(&mut self, _by: Instant) -> Result<(), Failure> {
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
pub struct Opened {
    folders: Folders,
    client: Need<Client>,
    told: Option<Need<Option<Trouble>>>,
    out: Late<(Disk, Left)>,
}

impl Opened {
    /// The subsystem that opens `folders` for the service of `client`, and puts the disk in `out`, with what
    /// `told` has for the person among what it found.
    pub fn new(
        folders: Folders,
        client: Need<Client>,
        told: Option<Need<Option<Trouble>>>,
        out: Late<(Disk, Left)>,
    ) -> Self {
        Self {
            folders,
            client,
            told,
            out,
        }
    }
}

impl Start for Opened {
    fn start(&mut self) -> Result<(), Failure> {
        let client = self.client.get();
        let (disk, mut left) = Disk::open(&self.folders, client);
        if let Some(told) = &self.told {
            left.news.extend(told.take().as_ref().map(claim::told));
        }
        self.out.put((disk, left));
        Ok(())
    }
}

/// The state's app, on the disk and the runtime, in the time zone the machine is set to, read as it starts. It lends the app to the window, which gives it back however it
/// ends (see [`Shell`]); its shutdown writes what the person chose last.
pub struct Keeper {
    disk: Need<(Disk, Left)>,
    runtime: Need<Arc<Runtime>>,
    location: Option<Location>,
    downloads: Option<PathBuf>,
    wake: Arc<dyn Fn() + Send + Sync>,
    out: Late<App>,
}

impl Keeper {
    /// The subsystem that opens the state's app on `disk` and `runtime` at `location`, or
    /// where it was left, woken by `wake`, and puts it in `out`. What a person downloads goes to `downloads`.
    pub fn new(
        disk: Need<(Disk, Left)>,
        runtime: Need<Arc<Runtime>>,
        (location, downloads): (Option<Location>, Option<PathBuf>),
        wake: Arc<dyn Fn() + Send + Sync>,
        out: Late<App>,
    ) -> Self {
        Self {
            disk,
            runtime,
            location,
            downloads,
            wake,
            out,
        }
    }
}

impl Start for Keeper {
    fn start(&mut self) -> Result<(), Failure> {
        let (disk, left) = self.disk.take();
        let runtime = self.runtime.get();
        // Told at launch, and every write refused before it is filled in, not only by the service's client.
        let is_read_only = disk.client().access() == Access::ReadOnly;
        let location = self.location.clone();
        let location = location.unwrap_or_else(|| left.place.clone());
        let opener = Opener::here();
        let opening = Opening {
            left,
            is_read_only,
            location,
            downloads: self.downloads.take(),
            opens_copies: opener.is_some(),
            zone: Zone::system(),
            is_wide: true,
            is_live: true,
        };
        let wake = Arc::clone(&self.wake);
        let options = mikoshi_state::service::Options {
            // This very program, which is asked for a page before all else in its `main`.
            pdfs: Some(Pdfs::new(Program::own())),
            opener,
            // It looks for the sound server only as something is first played.
            recordings: Some(
                Recordings::new(|| native_sound::System::new("Mikoshi"))
                    // The program that stands beside this one, where it does.
                    .watched_by(Helper::beside()),
            ),
            ..Default::default()
        };
        self.out
            .put(App::new(disk, runtime, opening, options, move || wake()));
        Ok(())
    }
}

impl Shutdown for Keeper {
    /// Writes what the person chose last. An app the window never gave back is late, never a quiet end: what was chosen in
    /// it may be lost, and it still runs. So is one that still writes a choice when its time is over, and it is kept, since
    /// dropping it would cancel the write.
    fn shutdown(&mut self, by: Instant) -> Result<(), Failure> {
        let Some(mut app) = self.out.take_if_there() else {
            return Err(Failure::Late(
                "the window didn't give the state back, so what you chose last may not be kept"
                    .to_owned(),
            ));
        };
        if keep_last(&mut app, by.saturating_duration_since(Instant::now())) {
            return Ok(());
        }
        self.out.put(app);
        Err(Failure::Late(
            "what you chose last couldn't be kept in time".to_owned(),
        ))
    }

    /// Longer than the common one, since it writes what the person chose.
    fn limit(&self) -> Duration {
        KEEPING
    }
}

/// The edge: opens the window on the state's app and the themes, in the scheme the system is taken to prefer until it
/// says. The window's [`Shell`] gives the app back when
/// it is dropped, however the window ends.
fn open(
    lent: &Need<App>,
    state: &Late<App>,
    (themes, scheme): (&Need<Themes>, Scheme),
    fonts: &[PathBuf],
    front: &Front,
    inbox: Inbox<Order>,
) -> Result<(), String> {
    let app = lent.take();
    let themes = themes.take();
    let fonts = Resolving::start("mikoshi", fonts.to_vec(), themes.stacks());
    if front.stop.is_asked() {
        // Asked to stop while starting: the app goes back to its keeper, which writes what it holds.
        state.put(app);
        return Ok(());
    }
    let window = native_egui::Options {
        title: mikoshi_screens::screen::TITLE,
        size: (1280.0, 720.0),
        is_still: false,
        fonts,
    };
    let (kept, is_open) = (Arc::clone(&front.waker), Arc::clone(&front.is_open));
    let (home, stop) = (state.clone(), front.stop.clone());
    let shell = native_egui::open(window, move |_adapter, waker| {
        _ = kept.set(waker.clone());
        stop.opened(waker);
        is_open.store(true, Ordering::Release);
        Shell::new((app, themes, scheme), inbox, home)
    });
    front.is_open.store(false, Ordering::Release);
    drop(shell.map_err(|it| it.to_string())?);
    Ok(())
}

/// The window as a later launch reaches it: its waker, once it has opened, and whether it is open now.
struct Front {
    waker: Arc<OnceLock<Waker>>,
    is_open: Arc<AtomicBool>,
    stop: Stop,
}

/// Waits for the person's choices, and where they are, to reach the disk, for `limit` at most, and says whether the
/// choices did or were refused there, which the app has told already. Nobody is told of a place that was late, as
/// of one that couldn't be written. It blocks, so it is for shutting down.
pub fn keep_last(app: &mut App, limit: Duration) -> bool {
    app.wait_until(limit, |state| !state.is_keeping());
    !app.state().is_keeping_choices()
}

/// The screen, and the orders the Reactors send it, which it runs at the start of a frame, on its own thread.
/// Dropped, however the window ends (closed, failed, or unwinding from a panic), it gives the state's app back
/// to its keeper, so that the keeper's shutdown can write what the person chose.
pub struct Shell {
    screen: Option<Screen>,
    /// The orders that had come before it was made.
    early: Vec<Order>,
    inbox: Inbox<Order>,
    home: Late<App>,
}

impl Shell {
    /// The window's program: the screen of an app and the themes, its orders from `inbox`, and `home`, where its app goes back.
    /// It is in the scheme that the system has said by now to prefer, else in the one given, so that the first frame's
    /// [ground](native_frame::App::ground) is right wherever the system was quicker than the window.
    pub fn new(
        (app, themes, scheme): (App, Themes, Scheme),
        inbox: Inbox<Order>,
        home: Late<App>,
    ) -> Self {
        let early = inbox.take();
        let said = early.iter().rev().find_map(|order| match order {
            Order::Prefer(scheme) => Some(*scheme),
            Order::ReadSets => None,
        });
        Self {
            screen: Some(Screen::new(app, themes, said.unwrap_or(scheme))),
            early,
            inbox,
            home,
        }
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        if let Some(app) = self.screen.take().map(Screen::into_feed) {
            self.home.put(app);
        }
    }
}

impl native_frame::App for Shell {
    type Id = <Screen as native_frame::App>::Id;
    type Command = <Screen as native_frame::App>::Command;

    fn ground(&self) -> Option<Color> {
        self.screen.as_ref().and_then(Screen::ground)
    }

    fn begin(&mut self, input: &Input, pressing: Pressing, backend: &mut dyn Backend) {
        // An order is run as a key or a click is, through `run`.
        let orders = std::mem::take(&mut self.early);
        for order in orders.into_iter().chain(self.inbox.take()) {
            let command = match order {
                Order::ReadSets => ScreenCommand::ReadSets,
                Order::Prefer(scheme) => ScreenCommand::Prefer(scheme),
            };
            self.run(command, backend);
        }
        if let Some(screen) = &mut self.screen {
            screen.begin(input, pressing, backend);
        }
    }

    fn page(&self) -> Page<'_, Self::Id, Self::Command> {
        self.screen.as_ref().map(Screen::page).unwrap_or_default()
    }

    fn run(&mut self, command: Self::Command, backend: &mut dyn Backend) {
        if let Some(screen) = &mut self.screen {
            screen.run(command, backend);
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Self::Id>) {
        if let Some(screen) = &mut self.screen {
            screen.show(ui);
            // Where `main` says why it ended, too.
            for fault in screen.take_faults() {
                eprintln!("mikoshi: {fault}");
            }
        }
    }

    fn events(&mut self) -> Vec<Effect<Self::Id>> {
        self.screen.as_mut().map(Screen::events).unwrap_or_default()
    }
}

/// Ends the process now, with `status`, and runs none of what a library registered for its end. To return from `main`
/// does. It is the one way out once the app has run, whatever ended it.
///
/// Threads may still run by then: the client's are let go of and not waited for, and those that a late subsystem needs go
/// on by design. aws-lc frees at the end what its random numbers come from, and a thread that asks for its first ones
/// just after, as for a new TLS connection, aborts the process (<https://github.com/aws/aws-lc/issues/3818>). To wait for
/// the threads instead isn't sure: one may be looking up a name, or be stuck, and can't be ended from outside.
///
/// So whatever has to be done by the end is a subsystem's, in its shutdown, and nothing waits for the process's.
///
/// The call is C's `_exit`. `std::process::exit` won't do, since on Unix it is C's `exit`, which runs those handlers. It
/// comes from signal-hook, which the app has for its signals, because that offers `_exit` as a safe function on every system.
#[expect(clippy::disallowed_methods, reason = "this is the one way out")]
pub fn leave(status: i32) -> ! {
    signal_hook::low_level::exit(status)
}
