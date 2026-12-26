//! A recording as its one owner holds it, and what it tells. What plays here does so by nobody's clock.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use mikoshi_domain::content::recording::{Bell, Ear, Event, Now, Plays, Recording, State};
use mikoshi_fixture::speaker::Fault;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

/// Stands as the test says, and notes that it was let go of.
struct Made {
    state: Arc<Mutex<State>>,
    is_gone: Arc<AtomicBool>,
}

impl Drop for Made {
    fn drop(&mut self) {
        self.is_gone.store(true, Ordering::SeqCst);
    }
}

impl Plays for Made {
    fn play(&mut self) {
        *self.state.lock().unwrap() = State::Playing;
    }

    fn pause(&mut self) {
        *self.state.lock().unwrap() = State::Paused;
    }

    fn seek(&mut self, _: Duration) {}

    fn volume(&mut self, _: f32) {}

    fn now(&mut self) -> Now {
        Now {
            state: self.state.lock().unwrap().clone(),
            place: Duration::ZERO,
            length: None,
            volume: 1.0,
            is_waiting: false,
            film: None,
            lacks: None,
        }
    }
}

struct Bench {
    recording: Recording,
    ear: Ear,
    bell: Bell,
    state: Arc<Mutex<State>>,
    is_gone: Arc<AtomicBool>,
}

fn bench() -> Bench {
    let (state, is_gone) = (Arc::new(Mutex::new(State::Paused)), Arc::default());
    let made = Made {
        state: Arc::clone(&state),
        is_gone: Arc::clone(&is_gone),
    };
    let mut own = Bell::default();
    let recording = Recording::new(|bell| {
        own = bell;
        Ok(made)
    });
    let recording = recording.unwrap();
    Bench {
        ear: recording.ear(),
        recording,
        bell: own,
        state,
        is_gone,
    }
}

/// What it has told by now, where that is anything.
fn told(ear: &Ear) -> Option<Event> {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(ear.told()).poll(&mut context) {
        Poll::Ready(event) => Some(event),
        Poll::Pending => None,
    }
}

/// An end and a fault are told once each time that it comes to them, whether a bell rang for it or somebody looked first. Any
/// other ring says that there is something to look at.
#[test]
fn an_end_and_a_fault_are_told_once_and_any_other_ring_is_a_move() {
    let Bench {
        recording,
        ear,
        bell,
        state,
        ..
    } = bench();
    assert_eq!(told(&ear), None);
    recording.play();
    bell.ring();
    assert_eq!((told(&ear), told(&ear)), (Some(Event::Moved), None));

    let fault = Fault::NoServer.into();
    for (stands, event) in [
        (State::Ended, Event::Ended),
        (State::Failed(Clone::clone(&fault)), Event::Failed(fault)),
    ] {
        for is_rung in [true, false] {
            recording.play();
            *state.lock().unwrap() = stands.clone();
            if is_rung {
                bell.ring();
            } else {
                assert_eq!(recording.now().state, stands);
            }
            let case = format!("{stands:?}, rung: {is_rung}");
            assert_eq!(told(&ear), Some(event.clone()), "{case}");
            assert_eq!(recording.now().state, stands);
            assert_eq!(told(&ear), None, "{case}: once");
        }
    }
}

/// Who listens doesn't hold it, so it ends as its owner lets go. After that nothing is told.
#[test]
fn it_ends_with_its_owner_whoever_listens() {
    let bench = bench();
    drop(bench.recording);
    assert!(bench.is_gone.load(Ordering::SeqCst));
    bench.bell.ring();
    assert_eq!(told(&bench.ear), None);
}
