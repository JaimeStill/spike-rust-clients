//! Notes of unfinished work go to the next program, and never to two.

#[cfg(test)]
mod support;

use std::fs;
use std::time::{Duration, Instant};

use native_sdk::error::Error;
use native_sdk::records::Records;
use support::saving::names;
use support::{SOON, folder, poll_once, runtime};

type Opened = (Records, Vec<(u64, String)>);

#[test]
fn what_was_left_goes_to_the_next_one_alone() {
    let folder = folder("records");
    let runtime = runtime();
    let open = || -> Opened { Records::open(&folder).unwrap() };
    let (first, left) = open();
    assert_eq!(left, []);
    for (id, text) in [(0, "a"), (1, "b"), (7, "c")] {
        runtime.block_on(first.put(id, &text)).unwrap();
    }
    runtime.block_on(first.put(1, &"b again")).unwrap();
    runtime.block_on(first.remove(0)).unwrap();
    runtime.block_on(first.remove(0)).unwrap();

    let (second, left) = open();
    assert_eq!(left, [], "the first still runs");
    let clone = first.clone();
    drop(first);
    assert_eq!(open().1, [], "a clone of it does");
    drop(clone);
    let (third, left) = open();
    let texts = [(0, "b again".to_owned()), (1, "c".to_owned())];
    assert_eq!(left, texts);
    assert_eq!(open().1, []);
    drop((second, third));
    assert_eq!(open().1, texts);
}

#[test]
fn a_note_that_cannot_be_read_stays_for_who_can() {
    let folder = folder("records-odd");
    let left = folder.join("1-1");
    fs::create_dir(&left).unwrap();
    fs::write(left.join("0.json"), "{\"newer\":1}").unwrap();
    fs::write(left.join("1.json"), "\"a\"").unwrap();
    let open = || -> Opened { Records::open(&folder).unwrap() };
    assert_eq!(open().1, [(0, "a".to_owned())]);
    assert_eq!(open().1, [(0, "a".to_owned())]);
    assert!(left.join("0.json").exists());
    assert!(!left.join("1.json").exists());
}

#[test]
fn many_that_open_at_once_share_what_was_left() {
    let folder = folder("records-raced");
    for number in 0..20 {
        let left = folder.join(format!("1-{number}"));
        fs::create_dir(&left).unwrap();
        fs::write(left.join("0.json"), format!("\"{number}\"")).unwrap();
    }
    let opened: Vec<Opened> = std::thread::scope(|scope| {
        let each = (0..8).map(|_| scope.spawn(|| Records::open(&folder).unwrap()));
        let each: Vec<_> = each.collect();
        each.into_iter().map(|it| it.join().unwrap()).collect()
    });
    let taken = opened.iter().flat_map(|(_, left)| left);
    let mut taken: Vec<u32> = taken.map(|(_, text)| text.parse().unwrap()).collect();
    taken.sort_unstable();
    assert!(taken.into_iter().eq(0..20));
}

/// A folder that is made and not locked yet looks like one that was left. The moment is too short for threads that
/// race to meet it, so this holds the gate that another would hold then.
#[test]
fn one_opens_after_the_other() {
    let folder = folder("records-gate");
    let gate = fs::File::create(folder.join("gate")).unwrap();
    gate.lock().unwrap();
    let (opened, is_open) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| opened.send(Records::open::<String>(&folder).is_ok()));
        let early = is_open.recv_timeout(Duration::from_millis(200));
        let made = fs::read_dir(&folder).unwrap().count();
        gate.unlock().unwrap();
        assert!(early.is_err(), "it waits");
        assert_eq!(made, 1, "and has made nothing");
        assert_eq!(is_open.recv(), Ok(true));
    });
}

/// A note is written under another name first. One that a crash left so far is no note, though it may be whole.
#[test]
fn what_a_crash_left_half_written_is_no_note() {
    let folder = folder("records-torn");
    let left = folder.join("1-1");
    fs::create_dir(&left).unwrap();
    fs::write(left.join("0.json"), "\"old\"").unwrap();
    fs::write(left.join(".0.json.1-5.part"), "\"new\"").unwrap();
    let (_records, found): Opened = Records::open(&folder).unwrap();
    assert_eq!(found, [(0, "old".to_owned())]);
    assert!(!left.exists(), "{:?}", names(&left));
}

/// Cancelling doesn't stop a write that has begun, and until it ends the notes aren't anybody else's.
#[test]
fn a_write_that_outlives_its_owner_ends_before_the_next_one_reads() {
    let folder = folder("records-late");
    let runtime = runtime();
    for round in 0..20 {
        let (records, _): Opened = Records::open(&folder).unwrap();
        runtime.block_on(records.put(0, &"old")).unwrap();
        let begun = poll_once(&runtime, records.put(0, &format!("new {round}")));
        drop(records);
        let since = Instant::now();
        let mut found = Vec::new();
        while begun.is_pending() && found.is_empty() && since.elapsed() < SOON {
            let (next, left): Opened = Records::open(&folder).unwrap();
            for (id, _) in &left {
                runtime.block_on(next.remove(*id)).unwrap();
            }
            found = left;
        }
        assert_eq!(found, [(0, format!("new {round}"))]);
    }
}

#[test]
fn one_that_is_stuck_holds_nobody_up() {
    let folder = folder("records-stuck");
    let gate = fs::File::create(folder.join("gate")).unwrap();
    gate.lock().unwrap();
    let (opened, is_open) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| opened.send(Records::open::<String>(&folder).map(|_| ())));
        let given_up = is_open.recv_timeout(SOON);
        gate.unlock().unwrap();
        assert_eq!(given_up, Ok(Err(Error::Timeout)));
    });
}
