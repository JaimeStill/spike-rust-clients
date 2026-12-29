//! What a test needs to give the orders in which answers and a person's next act meet, and to know that they came so.

use std::net::TcpStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use mikoshi_domain::time::Zone;
use mikoshi_fixture::server::{Connection, Received, SOON, Service, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Request, Wait};
use mikoshi_state::service::Options;
use mikoshi_state::state::{Start, State};
use native_core::request::Access;
use native_http::client::Client;

/// What a test holds back at the service until it lets go: writes, or reads.
#[derive(Default)]
pub struct Gate {
    held: Mutex<Held>,
    changes: Condvar,
}

/// Each by [`WRITES`] and [`READS`].
#[derive(Default)]
struct Held {
    is_shut: [bool; 2],
    /// How many stand before it.
    stand: [usize; 2],
    /// How many went through while it was shut, for none stands there for ever.
    slipped: [usize; 2],
}

pub const WRITES: usize = 0;
pub const READS: usize = 1;

impl Gate {
    pub fn shut(&self) {
        self.held.lock().unwrap().is_shut = [true; 2];
    }

    /// Lets go of those of one kind, once so many of them stand there and none of any kind has slipped through.
    pub fn open(&self, which: usize, stand: usize) {
        let held = self.held.lock().unwrap();
        let is_missing = |held: &mut Held| held.stand[which] < stand;
        let waited = self.changes.wait_timeout_while(held, SOON, is_missing);
        let (mut held, waited) = waited.unwrap();
        assert!(
            !waited.timed_out(),
            "{} of {stand} are held",
            held.stand[which]
        );
        assert_eq!(held.slipped, [0, 0]);
        held.is_shut[which] = false;
        self.changes.notify_all();
    }

    pub fn pass(&self, request: &Received) {
        let which = usize::from(request.line.starts_with("GET"));
        let mut held = self.held.lock().unwrap();
        held.stand[which] += 1;
        self.changes.notify_all();
        let is_shut = |held: &mut Held| held.is_shut[which];
        let waited = self.changes.wait_timeout_while(held, SOON, is_shut);
        let (mut held, waited) = waited.unwrap();
        held.stand[which] -= 1;
        held.slipped[which] += usize::from(waited.timed_out());
    }

    pub fn is_shut(&self, which: usize) -> bool {
        self.held.lock().unwrap().is_shut[which]
    }

    pub fn slipped(&self) -> [usize; 2] {
        self.held.lock().unwrap().slipped
    }
}

type Answers = Box<dyn Fn(&Received, &mut TcpStream) -> bool + Send + Sync>;

struct Route {
    store: Store,
    special: Answers,
    arrived: Mutex<Vec<Received>>,
}

/// One service for all that a test goes through, where each has a [`Table`] of its own. A service for each would hold
/// thousands of the machine's ports for a minute, and a few such tests at once all of them.
pub struct Shared {
    service: Service,
    routes: Arc<Mutex<Vec<Weak<Route>>>>,
}

/// A store behind a path of its own, so that nothing late from elsewhere reaches it. It ends as this is let go of.
pub struct Table {
    client: Client,
    route: Arc<Route>,
}

impl Shared {
    pub fn new() -> Self {
        let routes: Arc<Mutex<Vec<Weak<Route>>>> = Arc::default();
        let known = Arc::clone(&routes);
        let answer = move |request: &Received, stream: &mut TcpStream| {
            let (method, target) = request.line.split_once(' ').unwrap();
            let (number, rest) = target[1..].split_once('/').unwrap();
            let number: usize = number.parse().unwrap();
            let Some(route) = known.lock().unwrap()[number].upgrade() else {
                return Connection::Closes;
            };
            let mut request = request.clone();
            request.line = format!("{method} /{rest}");
            route.arrived.lock().unwrap().push(request.clone());
            if (route.special)(&request, stream) {
                return Connection::Closes;
            }
            route.store.answer_any(&request, stream)
        };
        let service = Service::tearing(|_| None, answer);
        Self { service, routes }
    }

    /// One before `store`, where `special` says whether it answered a request itself.
    pub fn table(
        &self,
        store: &Store,
        special: impl Fn(&Received, &mut TcpStream) -> bool + Send + Sync + 'static,
    ) -> Table {
        let route = Arc::new(Route {
            store: store.clone(),
            special: Box::new(special),
            arrived: Mutex::default(),
        });
        let mut routes = self.routes.lock().unwrap();
        let url = format!("http://{}/{}/api", self.service.address(), routes.len());
        routes.push(Arc::downgrade(&route));
        let options = native_http::client::Options::default();
        let client = Client::new(&url, Access::ReadWrite, options).unwrap();
        Table { client, route }
    }
}

impl Table {
    /// What has arrived since this was asked last, in order.
    pub fn arrived(&self) -> Vec<Received> {
        std::mem::take(&mut self.route.arrived.lock().unwrap())
    }
}

/// An app whose work is counted. Each piece of work wakes it once when it ends, however that is. So does each piece that a stream
/// gives where the one before was taken in, which the test [says](Self::heard); the end of a stream may or may not.
pub struct Counted {
    pub app: App,
    wakes: Receiver<()>,
    woken: usize,
    /// What the state asked for, and what of it still waits.
    asked: usize,
    pub waits: Vec<Wait>,
}

impl Counted {
    /// One that is at `path`.
    pub fn new(table: &Table, path: &str) -> Self {
        let (woke, wakes) = channel();
        let start = Start {
            location: Location::read(path),
            is_live: false,
            ..Start::in_zone(Zone::UTC)
        };
        let app = App::new(
            Disk::none(table.client.clone()),
            Arc::new(runtime()),
            start,
            // A look at what became of a change isn't put off here.
            Options {
                calm: Duration::ZERO,
                ..Options::default()
            },
            move || _ = woke.send(()),
        );
        let waits = app.state().waits_for();
        Self {
            app,
            wakes,
            woken: 0,
            asked: waits.len(),
            waits,
        }
    }

    /// Does something to the app, and counts what the state asks for since.
    pub fn act<T>(&mut self, act: impl FnOnce(&mut App) -> T) -> T {
        let done = act(&mut self.app);
        let waits = self.app.state().waits_for();
        self.asked += waits.iter().filter(|it| !self.waits.contains(it)).count();
        self.waits = waits;
        done
    }

    /// How many of a kind the state waits for from the service.
    pub fn waiting(&self, which: usize) -> usize {
        let kind = |wait: &Wait| match wait.request {
            Request::Change(..) => Some(WRITES),
            // Where the person is goes to the disk.
            Request::Place(_) => None,
            // Its time is a second, longer than any of this takes.
            Request::Pause(_) => None,
            _ => Some(READS),
        };
        let is_of = |wait: &&Wait| kind(wait) == Some(which);
        self.waits.iter().filter(is_of).count()
    }

    /// Waits until all has ended but what is held back.
    pub fn all_ended_but(&mut self, held: usize) {
        while self.woken < self.asked - held {
            let came = self.wakes.recv_timeout(SOON);
            assert!(
                came.is_ok(),
                "{} of {} ended, with {held} held back: {:?}",
                self.woken,
                self.asked,
                self.waits
            );
            self.woken += 1;
        }
    }

    /// Has all come and be taken in but what time ends, and the reads where `gate` holds those back.
    pub fn at_rest_behind(&mut self, gate: &Gate) {
        loop {
            let pauses = pauses(self.app.state());
            let held = if gate.is_shut(READS) {
                self.waiting(READS)
            } else {
                0
            };
            if self.waits.len() == held + pauses {
                return;
            }
            self.all_ended_but(held + pauses);
            self.act(App::settle);
        }
    }

    pub fn at_rest(&mut self) {
        self.at_rest_behind(&Gate::default());
    }

    /// Says that a stream gives a piece more.
    pub fn heard(&mut self) {
        self.asked += 1;
    }

    /// Goes on until `is_so`, whatever wakes it. What is counted isn't known any more after this.
    pub fn until(&mut self, is_so: impl Fn(&State) -> bool) {
        self.app.wait_until(SOON, &is_so);
        assert!(is_so(self.app.state()), "it never comes");
    }

    /// How many pieces of work there were, and how many the state asked for. The last piece lets go of the wake.
    pub fn done(mut self) -> (usize, usize) {
        drop(self.app);
        loop {
            match self.wakes.recv_timeout(SOON) {
                Ok(()) => self.woken += 1,
                Err(RecvTimeoutError::Disconnected) => return (self.woken, self.asked),
                Err(RecvTimeoutError::Timeout) => panic!("some work never ends"),
            }
        }
    }
}

/// How many waits only time ends.
pub fn pauses(state: &State) -> usize {
    let waits = state.waits_for().into_iter();
    waits
        .filter(|it| matches!(it.request, Request::Pause(_)))
        .count()
}
