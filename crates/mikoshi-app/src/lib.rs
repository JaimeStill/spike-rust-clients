//! The Mikoshi client on a desktop: a thin window onto the service (0006).
//!
//! The entrypoint, `main`, owns the process: it reads where the person's folders are and which service to reach,
//! hands them to the [composition root](root), and exits with the code its run returns. The root declares every
//! piece and what it needs, and the [lifecycle] coordinator starts them in layers and shuts them down in reverse.
//!
//! # What it owns, derives, and keeps (C14)
//!
//! It owns no fact of its own: the person's choices are the settings file's, through `mikoshi-state`; what is
//! shown is the state's; the sets are the catalog's. It owns only the claim on being the one copy (a socket in the
//! state folder) while it runs, and the order things start and stop in.
//!
//! # Its interface (C15)
//!
//! - **Queries:** [`Lifecycle::layers`](lifecycle::Lifecycle::layers), the order the subsystems start in.
//! - **Commands:** [`root::run`], which runs the app once; [`root::keep_settings`], which waits for the last
//!   choices to be written; and the [`Order`](reactors::Order)s the Reactors send the window.
//! - **Events:** none of its own; the run's [`Outcome`](root::Outcome) says how it ended. The window passes the
//!   themes' [`Look`](native_components::Look) Events on to the state.
//! - **Reactors:** the [`CatalogWatcher`](reactors::CatalogWatcher), woken by a change in the sets' folders, and
//!   the [`Instance`](instance::Instance), woken by a second launch, which brings the window to the front.
//!
//! The settings have no Reactor of their own. The state writes behind each choice, one write at a time, and folds
//! the choices made meanwhile into the next, which is the debounce a Reactor would add; the `state` subsystem's
//! shutdown waits for the last write. A Reactor there would take a tested path that stores a person's work apart
//! for no gain.

//! # Known gaps, for the slice that touches each
//!
//! - **Windows' end of session** (`WM_QUERYENDSESSION`, `WM_ENDSESSION`) isn't answered yet: M4's.
//! - **The phones' lifecycle** (Android's `onStop`, iOS's `sceneDidEnterBackground`, both before the system may end
//!   the app) isn't answered yet: M4's.
//! - **Failures a person never sees:** shutdown failures are dropped when the window also failed or a start was
//!   refused, and every failure goes to standard error, which a desktop launch doesn't show (review L3).
//! - **The screen comes from `native-demo`:** an app crate on another, with `Feed` choosing between made-up and live
//!   answers in each method; dated to go when the demo is replaced, and not to be copied (review L8).
//! - **The claim is tested on Linux alone:** the lock is the standard library's on every system, and the handover
//!   needs local sockets, so elsewhere a second launch waits for the lock and then says Mikoshi is running (C10).
//! - **Layers start one subsystem at a time,** in the order the needs give; starting a layer's subsystems at once,
//!   as the Go coordinator does, waits for a start that is slow enough to matter.

pub mod instance;
pub mod lifecycle;
pub mod reactors;
pub mod root;
