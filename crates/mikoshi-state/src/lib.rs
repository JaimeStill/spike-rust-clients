//! What a Mikoshi client shows, and every command a person can give it, without a UI.
//!
//! # The pieces
//!
//! - A [`Command`](command::Command) is plain data that says what a person wants.
//! - [`State`](state::State) is everything the client shows. It runs a command, or says why it can't with a
//!   [`Refusal`](command::Refusal), and takes the [`Answer`](request::Answer)s to the
//!   [`Request`](request::Request)s it waits for. It sends nothing itself.
//! - What gives many answers is a [`Listen`](request::Listen): the service's events, and the answer to a chat
//!   message. The state [hears](state::State::hear) each piece, which no open dialog keeps out. An event only
//!   says what changed, and the state reads that again.
//! - An [`Upload`](uploads::Upload), a [`Save`](state::Save), and the [content](view::ContentView) that shows are
//!   listened to as well, so none of them holds back a change or another of its kind.
//! - A [`Disk`](disk::Disk) is what the client keeps on this machine: the [`settings`], and the
//!   uploads to go on with after a restart.
//! - [`Service`](service::Service) answers a request from Mikoshi, and sends again what is safe to.
//! - [`App`](app::App) owns a state, and has the service answer what the state waits for and listens to.
//! - [`Focus`](focus::Focus) names every control there is. A state says what each one is and which command it
//!   sends, so a click, a key, a menu, and a screen reader send the same one.
//! - [`kit`] holds what knows nothing of Mikoshi: the router, the jobs, the streams, and the small
//!   parts of a view's state.
//!
//! # Under a UI
//!
//! An `App` lives on the UI thread, and only that thread changes its state, so a frame reads
//! [`App::state`](app::App::state) by reference, with no lock and no copy. Work that ends calls the `wake` it
//! was given, on another thread, and the next frame takes the answers in. With egui:
//!
//! ```ignore
//! let context = creation.egui_ctx.clone();
//! let wake = move || context.request_repaint();
//! let (disk, left) = Disk::open(&folders, client);
//! let start = Start { left, ..Start::default() };
//! let mut app = App::new(disk, runtime, start, Options::default(), wake);
//!
//! // Each frame, and each wake, drawn or not, so that uploads go on while the window is hidden:
//! for report in app.settle() { announce(report.to_string()); }
//! for news in app.take_news() { announce(news); }
//! app.focus_is(page.focus());
//! for press in page.presses(ui) { app.press(&press); }
//! if let Some(control) = app.state().control(&focus) { /* draw it; when clicked: */ app.click(&focus); }
//! if let Some(focus) = app.take_focus() { page.request_focus(focus); }
//! ```
//!
//! A system's own dialog, such as the one for files, isn't the state's. [`App::take_pick`](app::App::take_pick) says when one is
//! wanted, and its answer comes back as a command that carries all of it.
//!
//! # Without one
//!
//! - **A test or a command line** gives [`App::run`](app::App::run) commands, and waits with
//!   [`App::finish`](app::App::finish), whose reports say what was done. A command line still needs a way to
//!   write each command as text. [`Location::read`](location::Location::read) is that for going places.
//!   One that needs no state asks the [`Service`](service::Service).
//! - **A command palette** lists the controls of [`State::controls`](state::State::controls), each with its
//!   label, its command, and the reason it can't be used now.
//! - **A capture** builds any state with [`State::settle_with`](state::State::settle_with), which answers
//!   what the state waits for from a function. Every state made that way is one a person could reach. It loops
//!   while what is waited for changes, so a function that fails a read for good, while the listening holds,
//!   answers each calm retry at once: fail it once, as `tests/telling.rs` does.
//!
//! Known, for later (review of m3-telling):
//!
//! - L6: `Begin(Task::Upload)` reads, so a client that only reads opens the upload dialog with every control in
//!   it refused; decide it with the screen's uploads.
//! - In a client that only reads, `Cancel` of an upload left from before is offered, and would send a delete
//!   that is refused if the upload reached the service; classify it by what it has there.
//! - L8: `Live::Ended`, the listening broken down for good, tells nothing; it is not the service out of reach.
//! - Going on with uploads when the listening is back is skipped in a client that only reads; no test reaches it,
//!   since such a client never starts one to fail.

pub mod app;
pub mod chat;
pub mod command;
pub mod dialog;
pub mod disk;
pub mod filter;
pub mod focus;
pub mod kit;
pub mod location;
pub mod request;
pub mod service;
pub mod settings;
pub mod state;
pub mod tree;
pub mod uploads;
pub mod view;
