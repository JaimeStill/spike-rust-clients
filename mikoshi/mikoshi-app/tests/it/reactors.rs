//! The catalog's Reactor asks for the sets to be read again when a file in their folders changes, and only then.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mikoshi_app::lifecycle::{Shutdown, Start};
use mikoshi_app::reactors::{CatalogWatcher, Order, SchemeWatcher, orders};
use native_components::tokens::Scheme;

/// Far longer than a look takes.
const BOUND: Duration = Duration::from_secs(10);

#[test]
fn a_set_added_to_a_folder_asks_for_the_sets_to_be_read_again() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("watched");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    // Each wake is an order sent, which the test waits on rather than on a clock.
    let (woken, wakes) = mpsc::channel();
    let woken = Mutex::new(woken);
    let (to, inbox) = orders(Arc::new(move || {
        _ = woken.lock().unwrap().send(());
    }));
    // It would look once an hour: only a nudge has it look within the test.
    let mut watcher = CatalogWatcher::new(vec![folder.clone()], Duration::from_secs(3600), to);
    assert_eq!(watcher.start(), Ok(()));
    // Written beside the folder and moved in, so that no look can find it half written: a look between a file's
    // making and its writing sees two changes, and rightly asks twice.
    let beside = folder.with_extension("new");
    fs::write(&beside, "format = 1\n").unwrap();
    fs::rename(&beside, folder.join("mine.toml")).unwrap();
    watcher.nudge();
    assert_eq!(wakes.recv_timeout(BOUND), Ok(()));
    assert_eq!(inbox.take(), [Order::ReadSets]);
    // Nothing changed since: a nudge sends nothing. A wait that proves nothing more was sent can pass falsely; the
    // order above shows how soon one would come.
    watcher.nudge();
    let quiet = wakes.recv_timeout(Duration::from_millis(200));
    assert_eq!(quiet, Err(RecvTimeoutError::Timeout));
    fs::remove_file(folder.join("mine.toml")).unwrap();
    watcher.nudge();
    assert_eq!(wakes.recv_timeout(BOUND), Ok(()), "a set removed");
    assert_eq!(inbox.take(), [Order::ReadSets]);
    assert_eq!(watcher.shutdown(), Ok(()));
}

#[test]
fn what_stands_in_for_the_system_s_scheme_is_told_once_as_the_system_would_tell_it() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let (to, inbox) = orders(Arc::new(|| {}));
        let mut watcher = SchemeWatcher::new(Some(scheme), to);
        assert_eq!(watcher.start(), Ok(()));
        assert_eq!(inbox.take(), [Order::Prefer(scheme)]);
        assert_eq!(watcher.shutdown(), Ok(()));
    }
}
