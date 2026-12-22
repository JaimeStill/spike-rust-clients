//! Heavy work is done one piece at a time, and none that nobody waits for any more is begun.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use native_http::runtime::{Bench, Runtime};

#[test]
fn one_piece_is_done_at_a_time_and_one_that_was_dropped_never_begins() {
    let runtime = Runtime::new().unwrap();
    let bench = Bench::default();
    let (begun, begins) = mpsc::channel();
    let (go_on, waits) = mpsc::channel::<()>();
    let first = runtime.spawn({
        let bench = bench.clone();
        async move {
            let work = move || {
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
            let add = move || Ok(count.fetch_add(name, Ordering::SeqCst));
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
