//! A thread is waited for until it has ended, however it ends, and no longer than until the moment given.

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use native_lifecycle::lifecycle::Failure;
use native_lifecycle::worker::Worker;

/// Far longer than any of these takes to end.
const BOUND: Duration = Duration::from_secs(10);

#[test]
fn a_thread_that_is_parked_is_woken_and_ends_when_it_is_asked_to() {
    let (tells, told) = channel();
    let worker = Worker::start("parked", move |over| {
        while !over.is_so() {
            // It asked already, so only being woken has it ask again.
            _ = tells.send("parks");
            std::thread::park();
        }
        _ = tells.send("ended");
    });
    assert_eq!(told.recv_timeout(BOUND), Ok("parks"));
    let worker = worker.unwrap();
    assert_eq!(worker.stop(Instant::now() + BOUND, || ()), Ok(()));
    // It had ended by the time the stop returned, and not only been asked to.
    assert_eq!(told.try_iter().last(), Some("ended"));
}

#[test]
fn a_thread_that_waits_for_something_else_is_woken_by_what_the_stop_is_given() {
    let (tells, told) = channel();
    let (wakes, woken) = channel::<()>();
    let worker = Worker::start("elsewhere", move |over| {
        while !over.is_so() {
            _ = tells.send(());
            _ = woken.recv();
        }
    });
    assert_eq!(told.recv_timeout(BOUND), Ok(()));
    let wake = move || drop(wakes);
    let worker = worker.unwrap();
    assert_eq!(worker.stop(Instant::now() + BOUND, wake), Ok(()));
}

#[test]
fn a_thread_that_panicked_has_ended() {
    let worker = Worker::start("panics", |_| panic!("a fault of its own"));
    assert_eq!(worker.unwrap().stop(Instant::now() + BOUND, || ()), Ok(()));
}

#[test]
fn a_thread_that_hangs_is_late_by_its_name_and_not_waited_for_any_longer() {
    let (frees, freed) = channel::<()>();
    let worker = Worker::start("hangs", move |_| _ = freed.recv());
    let late = worker
        .unwrap()
        .stop(Instant::now() + Duration::from_millis(20), || ());
    let said = "hangs didn't stop in time".to_owned();
    assert_eq!(late, Err(Failure::Late(said)));
    drop(frees);
}
