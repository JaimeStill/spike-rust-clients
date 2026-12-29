//! What a Mikoshi client shows, and every command a person can give it, without a UI.
//!
//! # The pieces
//!
//! - A [`Command`](command::Command) is plain data that says what a person wants.
//! - [`State`](state::State) is everything the client shows: one store of modules, each with its own data. It runs
//!   a command, or says why it can't with a [`Refusal`](command::Refusal), and takes the
//!   [`Answer`](request::Answer)s to the [`Request`](request::Request)s it waits for. It sends nothing itself.
//!   What happened leaves by its outbox, [`State::events`](state::State::events), and by nothing else.
//! - [`settings`] is the first closed module: its own data, which nothing outside it writes, its own `Command`,
//!   `Request`, and `Event`, and `check`, `apply`, `effects`, `answer`, and `events`. [`uploads`] is closed too,
//!   by another interface: a method for each command, a check for each of the four that a person gives an upload, what it
//!   listens to and writes, and what each operation returns for the shell to do. It is handed the turns, and whether the
//!   client only reads. The shell, `State`, owns focus, dialogs, the turns, and notices, and delegates to both. The others
//!   are still files of `State`.
//! - What gives many answers is a [`Listen`](request::Listen): the service's events, and the answer to a chat
//!   message. The state [hears](state::State::hear) each piece, which no open dialog keeps out. An event only
//!   says what changed, and the state reads that again.
//! - [`signals`] is what the signal-flow view shows, by a read of its own that lasts as long as the view.
//! - An [`Upload`](uploads::Upload), a [`Save`](state::Save), and the [content](view::ContentView) that shows are
//!   listened to as well, so none of them holds back a change or another of its kind.
//! - **An exception to "it sends nothing itself":** a [recording](mikoshi_domain::content::recording::Recording) that is open is held by the
//!   view, and [`Command::Recording`](command::Command::Recording) has the state tell it what a person wishes, by a call that is over
//!   at once and does nothing itself. Whether it plays and where it is, that recording alone knows, and the state keeps no
//!   copy: to give the wish back as a value, it would have to keep it too, until the recording has it. What makes the recording is a
//!   trait's, so a test plays one to nobody. This is no way for anything that waits, or fails.
//! - A [`Disk`](disk::Disk) is what the client keeps on this machine: the [`settings`], and, for
//!   each service, where it was left and the uploads to go on with after a restart.
//! - [`Service`](service::Service) answers a request from Mikoshi, and sends a read again that got no answer.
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
//! let start = Start { left, zone: Zone::system(), ..Start::in_zone(Zone::UTC) };
//! let mut app = App::new(disk, runtime, start, Options::default(), wake);
//!
//! // Each frame, and each wake, drawn or not, so that uploads go on while the window is hidden:
//! app.settle();
//! for event in app.events() {
//!     match event {
//!         Event::FocusRequested(focus) => toolkit.focus(focus),
//!         Event::FocusReturned { from, to } => toolkit.give_back(from, to),
//!         Event::PickWanted(pick) => ask_the_system(pick),
//!         told => announce(told.to_string()),
//!     }
//! }
//! // What the window knows comes in as commands, which no dialog covers.
//! if app.state().is_wide() != (width >= WIDE) { app.run(Command::SetWide(width >= WIDE)); }
//! // And as another page of a PDF comes into view, or its width has settled: app.run(Command::SeePages(sight, now)).
//! for press in toolkit.presses(ui) { app.press(&toolkit.focus(), &press); }
//! if let Some(control) = app.state().control(&focus) { /* draw it; when clicked: */ app.click(&focus); }
//! ```
//!
//! The UI owns the focus, as the DOM does on the web, and the state keeps none (C14). The state asks for it by
//! [`FocusRequested`](state::Event::FocusRequested), which the UI does at once or not at all, as `focus()` does; a
//! press carries where the focus is. The page declares the rest: what an overlay focuses as it opens
//! ([`State::first_control`](state::State::first_control)), giving the focus back as it closes; where the focus
//! goes from a control that is gone; that the view's controls are new ones in each [visit](state::State::visits);
//! and the command a control sends as the focus lands on it, such as a tree's row that becomes the current one. A
//! system's own dialog, such as the one for files, isn't the state's: a [`PickWanted`](state::Event::PickWanted)
//! says when one is wanted, and its answer comes back as a command that carries all of it.
//!
//! # Without one
//!
//! - **A test or a command line** gives [`App::run`](app::App::run) commands, and waits with
//!   [`App::finish`](app::App::finish), which returns the outbox's events: what was done. A command line still needs a way to
//!   write each command as text. [`Location::read`](location::Location::read) is that for going places.
//!   One that needs no state asks the [`Service`](service::Service).
//! - **A command palette** lists the controls of [`State::controls`](state::State::controls), each with its
//!   label, its command, and the reason it can't be used now.
//! - **A capture** builds any state with [`State::settle_with`](state::State::settle_with), which answers
//!   what the state waits for from a function. Every state made that way is one a person could reach.
//!
//! Known, for later (review of m3-telling):
//!
//! - In a client that only reads, `Cancel` of an upload left from before is offered, and would send a delete
//!   that is refused if the upload reached the service; classify it by what it has there.
//! - Mid-session, the banner comes only once the listening is lost, after its reconnect attempts, about 15 s;
//!   the feed could tell of its first failed attempt (review of m3-telling, round 2).
//! - L8: `Live::Ended`, the listening broken down for good, tells nothing; it is not the service out of reach.
//! - Going on with uploads when the listening is back is skipped in a client that only reads; no test reaches it,
//!   since such a client never starts one to fail.

pub mod adding;
pub mod agents;
pub mod always;
pub mod app;
pub mod area;
pub mod chat;
pub mod command;
pub mod conversations;
pub mod decisions;
pub mod details;
pub mod dialog;
pub mod disk;
mod doubt;
pub mod drafts;
pub mod filter;
pub mod focus;
pub mod handed;
pub mod kept_answers;
pub mod kit;
pub mod location;
pub mod numbers;
pub mod picker;
pub mod removal;
pub mod request;
mod reread;
pub mod rules;
pub mod said;
pub mod service;
pub mod settings;
pub mod signals;
pub mod state;
pub mod tree;
pub mod uploads;
pub mod view;
