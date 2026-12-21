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
//! - **Events:** none of its own; the run's [`Outcome`](root::Outcome) says how it ended.
//! - **Reactors:** the [`CatalogWatcher`](reactors::CatalogWatcher), woken by a change in the sets' folders, and
//!   the [`Instance`](instance::Instance), woken by a second launch, which brings the window to the front.

pub mod instance;
pub mod lifecycle;
pub mod reactors;
pub mod root;
