//! Every order in which answers and what a person does next can meet, with the service's gate in the test's hand.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex};

use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::{SHARE, TOUR};
use mikoshi_fixture::server::{Received, SOON, Service, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::Command;
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Request, Wait};
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;

use crate::support::service::{create, id, lines};

/// What a test holds back at the service until it lets go: writes, or reads.
#[derive(Default)]
struct Gate {
    shut: Mutex<[bool; 2]>,
    opens: Condvar,
}

const WRITES: usize = 0;
const READS: usize = 1;

impl Gate {
    fn shut(&self) {
        *self.shut.lock().unwrap() = [true; 2];
    }

    fn open(&self, which: usize) {
        self.shut.lock().unwrap()[which] = false;
        self.opens.notify_all();
    }

    fn pass(&self, request: &Received) {
        let which = if request.line.starts_with("GET") {
            READS
        } else {
            WRITES
        };
        let shut = self.shut.lock().unwrap();
        let is_shut = |shut: &mut [bool; 2]| shut[which];
        let waited = self.opens.wait_timeout_while(shut, SOON, is_shut);
        drop(waited.unwrap());
    }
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
            Options::default(),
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

fn next_acts() -> [Command; 3] {
    [
        Command::Reload,
        Command::Open(Location::Context(id(TOUR))),
        Command::Change(create("another")),
    ]
}

/// Several answers can come between two frames. Taking in the first once started the others again, whose work had ended but
/// whose answers weren't taken in yet: a create went out twice, and an upload's note was written again after it was removed.
///
/// Every order is gone through, with a frame and without one after each step, and each step is over before the next one.
#[test]
fn no_work_is_done_twice_in_any_order_of_its_answer_a_read_s_and_the_next_act() {
    let frames = [[false, false], [false, true], [true, false], [true, true]];
    for (order, next, frames) in MEETINGS.into_iter().flat_map(|order| {
        next_acts()
            .into_iter()
            .flat_map(move |next| frames.map(|it| (order, next.clone(), it)))
    }) {
        let gate = Arc::new(Gate::default());
        let at_service = Arc::clone(&gate);
        let service = Store::usual().serve(move |request, _| {
            at_service.pass(request);
            false
        });
        let mut app = Counted::new(&service);
        app.at_rest();
        gate.shut();
        service.arrived();
        let mut creates = 1;
        let mut held = [true; 2];
        let mut is_taken = false;
        app.act(|app| app.run(Command::Change(create("one"))))
            .unwrap();
        app.act(|app| app.run(Command::Reload)).unwrap();
        assert!(app.waits.len() > 2, "{:?}", app.waits);
        for (step, frame) in order.iter().zip(frames.into_iter().chain([true])) {
            match step {
                Meets::Written => held[WRITES] = false,
                Meets::Read => held[READS] = false,
                Meets::Next => {
                    let ran = app.act(|app| app.run(next.clone()));
                    if matches!(next, Command::Change(_)) {
                        // One change is sent at a time.
                        assert_eq!(ran.is_ok(), is_taken, "{order:?} with {frames:?}");
                        creates += usize::from(is_taken);
                    }
                }
            }
            for which in [WRITES, READS].into_iter().filter(|it| !held[*it]) {
                gate.open(which);
            }
            let is_held =
                |wait: &&Wait| held[usize::from(!matches!(wait.request, Request::Change(..)))];
            let still = app.waits.iter().filter(is_held).count();
            app.all_ended_but(still);
            if frame {
                app.act(App::settle);
                is_taken |= !held[WRITES];
            }
        }
        app.at_rest();
        let what = format!("{order:?} with {next:?} and {frames:?}");
        assert_eq!(
            lines(&service),
            vec!["POST /api/contexts"; creates],
            "{what}"
        );
        let (done, asked) = app.done();
        assert_eq!(done, asked, "{what}");
    }
}
