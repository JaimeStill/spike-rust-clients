//! Every order in which answers and what a person does next can meet, with the service's gate in the test's hand.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::{SHARE, TOUR, problem};
use mikoshi_fixture::pages::USUAL;
use mikoshi_fixture::server::{Received, SOON, Service, respond, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::{Change, Command, NoticeKey};
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Request, Wait};
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;

use crate::support::service::{create, id};

/// What a test holds back at the service until it lets go: writes, or reads.
#[derive(Default)]
struct Gate {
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

const WRITES: usize = 0;
const READS: usize = 1;

impl Gate {
    fn shut(&self) {
        self.held.lock().unwrap().is_shut = [true; 2];
    }

    /// Lets go of those of one kind, once so many of them stand there and none of any kind has slipped through.
    fn open(&self, which: usize, stand: usize) {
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

    fn pass(&self, request: &Received) {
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

    fn slipped(&self) -> [usize; 2] {
        self.held.lock().unwrap().slipped
    }
}

/// The names of the contexts that the service was asked to make, in order.
fn asked_to_make(service: &Service) -> Vec<String> {
    let requests = service.arrived().into_iter();
    let writes = requests.filter(|it| !it.line.starts_with("GET"));
    let name = |request: Received| {
        assert_eq!(request.line, "POST /api/contexts");
        let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        body["name"].as_str().unwrap().to_owned()
    };
    writes.map(name).collect()
}

/// An app whose work is counted. Each piece wakes it once when it ends, however that is, and no stream is open that could.
struct Counted {
    app: App,
    wakes: Receiver<()>,
    woken: usize,
    /// What the state asked for, and what of it still waits.
    asked: usize,
    waits: Vec<Wait>,
}

impl Counted {
    fn new(service: &Service) -> Self {
        let (woke, wakes) = channel();
        let start = Start {
            location: Location::read(&format!("/contexts/{SHARE}")),
            is_live: false,
            ..Start::in_zone(Zone::UTC)
        };
        let app = App::new(
            Disk::none(service.client()),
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
    fn act<T>(&mut self, act: impl FnOnce(&mut App) -> T) -> T {
        let done = act(&mut self.app);
        let waits = self.app.state().waits_for();
        self.asked += waits.iter().filter(|it| !self.waits.contains(it)).count();
        self.waits = waits;
        done
    }

    /// How many of a kind the state waits for from the service.
    fn waiting(&self, which: usize) -> usize {
        let kind = |wait: &Wait| match wait.request {
            Request::Change(..) => Some(WRITES),
            // Where the person is goes to the disk.
            Request::Place(_) => None,
            _ => Some(READS),
        };
        let is_of = |wait: &&Wait| kind(wait) == Some(which);
        self.waits.iter().filter(is_of).count()
    }

    /// Waits until all has ended but what is held back.
    fn all_ended_but(&mut self, held: usize) {
        while self.woken < self.asked - held {
            self.wakes.recv_timeout(SOON).unwrap();
            self.woken += 1;
        }
    }

    fn at_rest(&mut self) {
        while !self.waits.is_empty() {
            self.all_ended_but(0);
            self.act(App::settle);
        }
    }

    /// How many pieces of work there were, and how many the state asked for. The last piece lets go of the wake.
    fn done(mut self) -> (usize, usize) {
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

/// What can meet while a create and the reads are out.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meets {
    /// The service answers the create.
    Written,
    /// It answers the reads.
    Read,
    /// The person goes on, by one of [`next_acts`].
    Next,
}

const MEETINGS: [[Meets; 3]; 6] = {
    use Meets::{Next, Read, Written};
    [
        [Written, Read, Next],
        [Written, Next, Read],
        [Read, Written, Next],
        [Read, Next, Written],
        [Next, Written, Read],
        [Next, Read, Written],
    ]
};

fn next_acts() -> [Command; 4] {
    [
        Command::Reload,
        Command::Open(Location::Context(id(TOUR))),
        Command::Change(create("one")),
        Command::Change(create("another")),
    ]
}

/// What becomes of the create.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fate {
    Made,
    /// The service has no time for it.
    Refused,
    /// The connection breaks before anything was made.
    Lost,
    /// It breaks once the context is made, and nobody hears of that.
    MadeUnheard,
}

impl Fate {
    /// What the person is told of it.
    fn is_told(self) -> Option<&'static str> {
        match self {
            Self::Made => None,
            Self::Refused => Some("T: busy."),
            Self::Lost => Some(
                "Creating one: No answer came, so it may have been done. The connection to the service failed.",
            ),
            Self::MadeUnheard => Some(
                "Creating one: No answer came, but there is a context called one there now. It may be the one just made.",
            ),
        }
    }
}

const FATES: [Fate; 4] = [Fate::Made, Fate::Refused, Fate::Lost, Fate::MadeUnheard];

/// The service of `store` behind `gate`, where this becomes of the first create.
fn behind(gate: &Arc<Gate>, store: &Store, fate: Fate) -> Service {
    let gate = Arc::clone(gate);
    let contexts = store.contexts.clone();
    let creates = AtomicUsize::new(0);
    store.serve(move |request, stream| {
        gate.pass(request);
        if request.line.starts_with("GET") || creates.fetch_add(1, Ordering::SeqCst) > 0 {
            return false;
        }
        match fate {
            Fate::Made => return false,
            Fate::Refused => {
                let (status, body) = problem(503, "busy", "");
                respond(stream, status, &body);
            }
            Fate::Lost => {}
            Fate::MadeUnheard => _ = contexts.answer(request, USUAL).unwrap(),
        }
        true
    })
}

/// How many contexts of each name the service holds: made once at the most, since it takes no second one of a name there.
fn made(store: &Store) -> [usize; 2] {
    let below = store.contexts.children(SHARE).unwrap();
    ["one", "another"].map(|name| below.iter().filter(|it| it.name == name).count())
}

/// Every way that they can meet, with a frame and without one after each of the first two.
fn meetings() -> Vec<(Fate, [Meets; 3], Command, [bool; 2])> {
    let mut all = Vec::new();
    for fate in FATES {
        for order in MEETINGS {
            for next in next_acts() {
                let frames = [[false, false], [false, true], [true, false], [true, true]];
                all.extend(frames.map(|frames| (fate, order, next.clone(), frames)));
            }
        }
    }
    all
}

/// Several answers can come between two frames. Taking in the first once started the others again, whose work had ended but
/// whose answers weren't taken in yet, and a create went out twice.
///
/// Whatever becomes of a create, only the person sends it again. Every order is gone through, and each step is over before
/// the next one. Not gone through are the order among the reads, and that of the answers to the next act itself.
#[test]
fn no_work_is_done_twice_in_any_order_of_its_answer_a_read_s_and_the_next_act() {
    for (fate, order, next, frames) in meetings() {
        let what = format!("{fate:?}: {order:?} with {next:?} and {frames:?}");
        let gate = Arc::new(Gate::default());
        let store = Store::usual();
        let service = behind(&gate, &store, fate);
        let mut app = Counted::new(&service);
        app.at_rest();
        gate.shut();
        service.arrived();
        let mut names = vec!["one"];
        let mut held = [true; 2];
        let mut is_taken = false;
        app.act(|app| app.run(Command::Change(create("one"))))
            .unwrap();
        app.act(|app| app.run(Command::Reload)).unwrap();
        assert!(app.waits.len() > 2, "{:?}", app.waits);
        for (step, frame) in order.iter().zip(frames.into_iter().chain([true])) {
            let opens = match step {
                Meets::Written => Some(WRITES),
                Meets::Read => Some(READS),
                Meets::Next => None,
            };
            if let Some(which) = opens {
                gate.open(which, app.waiting(which));
                held[which] = false;
            } else {
                let ran = app.act(|app| app.run(next.clone()));
                // One change is sent at a time.
                let name = match &next {
                    Command::Change(Change::CreateContext(new)) => Some(new.name.as_str()),
                    _ => None,
                };
                let is_refused = name.is_some() && !is_taken;
                assert_eq!(ran.is_err(), is_refused, "{ran:?}: {what}");
                names.extend(name.filter(|_| !is_refused));
            }
            let kinds = [WRITES, READS].into_iter().filter(|it| held[*it]);
            let still = kinds.map(|it| app.waiting(it)).sum();
            app.all_ended_but(still);
            if frame {
                app.act(App::settle);
                is_taken |= !held[WRITES];
            }
        }
        app.at_rest();
        assert_eq!(asked_to_make(&service), names, "{what}");
        let is_made = matches!(fate, Fate::Made | Fate::MadeUnheard);
        let ones = usize::from(is_made || names[1..].contains(&"one"));
        let others = usize::from(names.contains(&"another"));
        assert_eq!(made(&store), [ones, others], "{what}");
        if names.len() == 1 {
            // It stays until the person does something about it, whatever was read or done since.
            let key = NoticeKey::Failed(create("one"));
            let notice = app.app.state().notices().get(&key);
            assert_eq!(notice.map(|it| it.text.as_str()), fate.is_told(), "{what}");
        }
        assert_eq!(gate.slipped(), [0, 0], "{what}");
        let (done, asked) = app.done();
        assert_eq!(done, asked, "{what}");
    }
}
