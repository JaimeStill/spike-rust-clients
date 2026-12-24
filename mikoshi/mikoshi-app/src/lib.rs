//! The Mikoshi client on a desktop: a thin window onto the service (0006).
//!
//! The entrypoint, `main`, owns the process: it reads where the person's folders are and which service to reach,
//! hands them to the [composition root](root), and exits with the code its run returns. The root declares every
//! piece and what it needs, and the [lifecycle](native_lifecycle::lifecycle) coordinator starts them in layers and shuts them down in reverse.
//!
//! # What it owns, derives, and keeps (C14)
//!
//! It owns no fact of its own: the person's choices are the settings file's, through `mikoshi-state`; what is
//! shown is the state's; the sets are the catalog's. It owns only the claim on being the one copy (a lock in the
//! state folder) until it ends, and the order things start and stop in.
//!
//! # Its interface (C15)
//!
//! - **Queries:** [`Lifecycle::layers`](native_lifecycle::lifecycle::Lifecycle::layers), the order the subsystems start in.
//! - **Commands:** [`root::run`], which runs the app once; [`root::keep_last`], which waits for the last
//!   choices to be written; and the [`Order`](reactors::Order)s the Reactors send the window.
//! - **Events:** none of its own; the run's [`Outcome`](root::Outcome) says how it ended. The window passes the
//!   themes' `Look` Events on to the state.
//! - **Reactors:** the [`CatalogWatcher`](reactors::CatalogWatcher), woken by a change in the sets' folders, and
//!   the [`Instance`](native_lifecycle::instance::Instance), woken by a second launch, which brings the window to the front.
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
//! - **The claim is tested on Linux alone:** the lock is the standard library's on every system, and the handover
//!   needs local sockets, so elsewhere a second launch waits for the lock and then says Mikoshi is running (C10).
//! - **The first launch drops its own activation token:** neither eframe nor winit takes it for the new window, so
//!   a compositor that prevents focus stealing may open it unfocused; X11's `DESKTOP_STARTUP_ID` isn't read (review
//!   of m3-screens, 9).
//! - **A raise without a token on a hidden window** asks for attention through a frame, which a hidden window may
//!   not get; only a raise with a token is sent from the event loop.
//! - **Layers start one subsystem at a time,** in the order the needs give; starting a layer's subsystems at once,
//!   as the Go coordinator does, waits for a start that is slow enough to matter.

pub mod claim;
pub mod reactors;
pub mod root;
