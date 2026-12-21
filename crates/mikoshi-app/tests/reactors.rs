//! The catalog's Reactor asks for the sets to be read again when a file in their folders changes, and only then.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use mikoshi_app::lifecycle::{Shutdown, Start};
use mikoshi_app::reactors::{CatalogWatcher, Order, Orders};

/// Far longer than a look takes.
const BOUND: Duration = Duration::from_secs(10);

#[test]
fn a_set_added_to_a_folder_asks_for_the_sets_to_be_read_again() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("watched");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let (to, orders) = mpsc::channel();
    let wake = Arc::new(|| {});
    // It would look once an hour: only a nudge has it look within the test.
    let mut watcher = CatalogWatcher::new(
        vec![folder.clone()],
        Duration::from_secs(3600),
        Orders { to, wake },
    );
    assert_eq!(watcher.start(), Ok(()));
    watcher.nudge();
    fs::write(folder.join("mine.toml"), "format = 1\n").unwrap();
    watcher.nudge();
    assert_eq!(orders.recv_timeout(BOUND), Ok(Order::ReadSets));
    // Nothing changed since: a nudge sends nothing. A wait that proves nothing more was sent can pass falsely; the
    // order above shows how soon one would come.
    watcher.nudge();
    assert_eq!(
        orders.recv_timeout(Duration::from_millis(200)),
        Err(RecvTimeoutError::Timeout)
    );
    fs::remove_file(folder.join("mine.toml")).unwrap();
    watcher.nudge();
    assert_eq!(
        orders.recv_timeout(BOUND),
        Ok(Order::ReadSets),
        "a set removed"
    );
    assert_eq!(watcher.shutdown(), Ok(()));
}
