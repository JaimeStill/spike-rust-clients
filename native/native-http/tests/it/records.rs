//! Notes of unfinished work go to the next program, and never to two.

use std::fs;
use std::time::{Duration, Instant};

use crate::support::saving::names;
use crate::support::{SOON, folder, poll_once, runtime};
use native_core::error::Error;
use native_http::records::Records;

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

/// Both wait at the gate, which this holds until they do, or are about to.
#[test]
fn of_two_that_open_at_once_one_gets_all_that_was_left() {
    let folder = folder("records-raced");
    let gate = fs::File::create(folder.join("gate")).unwrap();
    gate.lock().unwrap();
    for number in 0..20 {
        let left = folder.join(format!("1-{number}"));
        fs::create_dir(&left).unwrap();
        fs::write(left.join("0.json"), format!("\"{number}\"")).unwrap();
    }
    let (begun, begins) = std::sync::mpsc::channel();
    let opened: [Opened; 2] = std::thread::scope(|scope| {
        let each = [(); 2].map(|()| {
            let begun = begun.clone();
            scope.spawn(|| {
                begun.send(()).unwrap();
                drop(begun);
                Records::open(&folder).unwrap()
            })
        });
        for _ in 0..2 {
            begins.recv().unwrap();
        }
        gate.unlock().unwrap();
        each.map(|it| it.join().unwrap())
    });
    let mut taken = opened.map(|(_records, left)| {
        let texts = left.into_iter().map(|(_, text)| text.parse().unwrap());
        let mut texts: Vec<u32> = texts.collect();
        texts.sort_unstable();
        texts
    });
    taken.sort_unstable();
    assert_eq!(taken, [vec![], (0..20).collect()]);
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
fn one_that_is_stuck_holds_nobody_up_for_longer_than_a_few_seconds() {
    let folder = folder("records-stuck");
    let gate = fs::File::create(folder.join("gate")).unwrap();
    gate.lock().unwrap();
    let (opened, is_open) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| opened.send(Records::open::<String>(&folder).map(|_| ())));
        let given_up = is_open.recv_timeout(SOON * 4);
        gate.unlock().unwrap();
        assert_eq!(given_up, Ok(Err(Error::Timeout)));
    });
}
