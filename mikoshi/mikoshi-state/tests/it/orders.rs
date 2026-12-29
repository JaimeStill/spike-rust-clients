//! Every order in which answers and what a person does next can meet, with the service's gate in the test's hand.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use mikoshi_fixture::answers::{SHARE, TOUR, problem};
use mikoshi_fixture::pages::USUAL;
use mikoshi_fixture::server::{Received, respond};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::{Change, Command, NoticeKey};
use mikoshi_state::location::Location;

use crate::support::orders::{Counted, Gate, READS, Shared, Table, WRITES};
use crate::support::service::{create, id};

/// The names of the contexts that the service was asked to make, in order.
fn asked_to_make(table: &Table) -> Vec<String> {
    let requests = table.arrived().into_iter();
    let writes = requests.filter(|it| !it.line.starts_with("GET"));
    let name = |request: Received| {
        assert_eq!(request.line, "POST /api/contexts");
        let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        body["name"].as_str().unwrap().to_owned()
    };
    writes.map(name).collect()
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

/// `store` behind `gate`, where this becomes of the first create.
fn behind(shared: &Shared, gate: &Arc<Gate>, store: &Store, fate: Fate) -> Table {
    let gate = Arc::clone(gate);
    let contexts = store.contexts.clone();
    let creates = AtomicUsize::new(0);
    shared.table(store, move |request, stream| {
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
    let shared = Shared::new();
    for (fate, order, next, frames) in meetings() {
        let what = format!("{fate:?}: {order:?} with {next:?} and {frames:?}");
        let gate = Arc::new(Gate::default());
        let store = Store::usual();
        let table = behind(&shared, &gate, &store, fate);
        let mut app = Counted::new(&table, &format!("/contexts/{SHARE}"));
        app.at_rest();
        gate.shut();
        table.arrived();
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
        // Nothing waits here at rest, no pause either, which `at_rest` would let be.
        assert!(app.waits.is_empty(), "{:?}: {what}", app.waits);
        assert_eq!(asked_to_make(&table), names, "{what}");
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
