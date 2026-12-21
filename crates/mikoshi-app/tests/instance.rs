//! A second launch hands over to the one running, which comes to the front; once that one shuts down, the next
//! launch runs, and so does one after a copy that crashed.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mikoshi_app::instance::Instance;
use mikoshi_app::lifecycle::{Failure, Shutdown, Start};

/// A socket's path has to be short, so it is under the target's own folder, by a short name.
fn place(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    _ = fs::remove_dir_all(&folder);
    folder.join("i")
}

/// Waits for `count` to reach `wanted`, for far longer than it takes.
fn until(count: &AtomicUsize, wanted: usize) -> usize {
    let deadline = Instant::now() + Duration::from_secs(10);
    while count.load(Ordering::Acquire) < wanted && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    count.load(Ordering::Acquire)
}

#[test]
fn a_second_launch_hands_over_and_the_first_comes_to_the_front() {
    let path = place("hand");
    let raised = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&raised);
    let mut first = Instance::new(&path, move || {
        seen.fetch_add(1, Ordering::AcqRel);
    });
    assert_eq!(first.start(), Ok(()));
    let mut second = Instance::new(&path, || panic!("the second never runs"));
    assert_eq!(second.start(), Err(Failure::HandedOver));
    assert_eq!(until(&raised, 1), 1);
    let mut third = Instance::new(&path, || panic!("the third never runs"));
    assert_eq!(third.start(), Err(Failure::HandedOver));
    assert_eq!(until(&raised, 2), 2);

    assert_eq!(first.shutdown(), Ok(()));
    assert!(!path.exists(), "the claim is let go of");
    let mut next = Instance::new(&path, || {});
    assert_eq!(
        next.start(),
        Ok(()),
        "once the first is gone, the next runs"
    );
    assert_eq!(next.shutdown(), Ok(()));
}

#[test]
fn a_claim_that_a_crashed_copy_left_is_taken_over() {
    let path = place("crash");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    // What a copy that crashed leaves: a socket nobody listens at.
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    let mut next = Instance::new(&path, || {});
    assert_eq!(next.start(), Ok(()));
    let mut second = Instance::new(&path, || {});
    assert_eq!(second.start(), Err(Failure::HandedOver));
    assert_eq!(next.shutdown(), Ok(()));
}
