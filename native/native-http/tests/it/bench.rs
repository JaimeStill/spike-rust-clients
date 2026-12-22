//! Heavy work is done one piece at a time, and none that nobody waits for any more is begun.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use native_http::runtime::{Bench, Runtime, Wanted};

#[test]
fn one_piece_is_done_at_a_time_and_one_that_was_dropped_never_begins() {
    let runtime = Runtime::new().unwrap();
    let bench = Bench::default();
    let (begun, begins) = mpsc::channel();
    let (go_on, waits) = mpsc::channel::<()>();
    let first = runtime.spawn({
        let bench = bench.clone();
        async move {
            let work = move |_: &Wanted| {
                begun.send(()).unwrap();
                waits.recv().unwrap();
                Ok(())
            };
            bench.run(work).await.unwrap();
        }
    });
    let most = Duration::from_secs(20);
    begins.recv_timeout(most).unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let counted = |name: usize| {
        let (bench, count) = (bench.clone(), count.clone());
        async move {
            let add = move |_: &Wanted| Ok(count.fetch_add(name, Ordering::SeqCst));
            bench.run(add).await.unwrap();
        }
    };
    // Its turn hasn't come after many times as long as it takes, and it is dropped.
    let dropped = runtime.block_on(async {
        let wait = tokio::time::timeout(Duration::from_millis(200), counted(100));
        wait.await.is_err()
    });
    assert!(dropped, "two at a time");
    go_on.send(()).unwrap();
    runtime.block_on(counted(1));
    assert_eq!(count.load(Ordering::SeqCst), 1);
    drop(first);
}

#[test]
fn work_that_has_begun_learns_that_nobody_waits_for_it_any_more() {
    let runtime = Runtime::new().unwrap();
    let bench = Bench::default();
    let most = Duration::from_secs(20);
    let (begun, begins) = mpsc::channel();
    let (ended, ends) = mpsc::channel();
    let waits = runtime.spawn({
        let bench = bench.clone();
        async move {
            let work = move |wanted: &Wanted| {
                begun.send(wanted.is_so()).unwrap();
                let since = Instant::now();
                while wanted.is_so() && since.elapsed() < most {
                    std::thread::sleep(Duration::from_millis(1));
                }
                ended.send(wanted.is_so()).unwrap();
                Ok(())
            };
            bench.run(work).await.unwrap();
        }
    });
    assert_eq!(begins.recv_timeout(most), Ok(true));
    drop(waits);
    assert_eq!(ends.recv_timeout(2 * most), Ok(false));
    let next = bench.run(|wanted| Ok(wanted.is_so()));
    assert_eq!(runtime.block_on(next), Ok(true));
}
