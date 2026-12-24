//! Of all launches one copy runs, and the others hand over to it only when it answers; what they say to it is believed
//! only as far as it is what a launch says.
//!
//! The handover speaks over a Unix socket, so these run on Unix alone. Off Unix the lock still keeps one copy, but a
//! later launch can't hand over: a named pipe for Windows is M4's, with these tests run there.
#![cfg(unix)]

use std::fs;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use native_lifecycle::lifecycle::{Failure, Shutdown, Start};

use crate::support::{PATIENT, folder, instance, launch, soon};

#[test]
fn a_launch_that_hands_over_passes_its_activation_token_to_the_running_copy() {
    let folder = folder("i0");
    let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = Arc::clone(&heard);
    let raise = move |token| {
        kept.lock().unwrap().push(token);
        true
    };
    let (mut running, _) = launch(&folder, None, raise, PATIENT);
    assert_eq!(running.start(), Ok(()));
    for token in [Some("kwin-1234_TIME5678"), None, Some("not a token")] {
        let (mut later, _) = launch(&folder, token, |_| true, PATIENT);
        assert_eq!(later.start(), Err(Failure::HandedOver));
    }
    assert_eq!(running.shutdown(soon()), Ok(()));
    let heard = heard.lock().unwrap().clone();
    // One with a space isn't a token, and is passed over rather than sent in part.
    assert_eq!(heard, [Some("kwin-1234_TIME5678".to_owned()), None, None]);
}

#[test]
fn of_launches_at_once_exactly_one_runs_and_the_rest_hand_over_to_it() {
    let folder = folder("i1");
    for round in 0..20 {
        let raised = Arc::new(AtomicUsize::new(0));
        let (at_once, all_started) = (Arc::new(Barrier::new(6)), Arc::new(Barrier::new(6)));
        let launches: Vec<_> = (0..6)
            .map(|_| {
                let folder = folder.clone();
                let (at_once, all_started) = (Arc::clone(&at_once), Arc::clone(&all_started));
                let raised = Arc::clone(&raised);
                std::thread::spawn(move || {
                    let raise = move || {
                        raised.fetch_add(1, Ordering::AcqRel);
                        true
                    };
                    let (mut copy, _) = instance(&folder, raise, PATIENT);
                    at_once.wait();
                    let started = copy.start();
                    // The one that runs keeps running until every other launch has ended.
                    all_started.wait();
                    let stopped = copy.shutdown(soon());
                    // So that the next round's launches find it free.
                    copy.release_within_a_test();
                    (started, stopped)
                })
            })
            .collect();
        let mut started: Vec<_> = launches.into_iter().map(|it| it.join().unwrap()).collect();
        started.sort_by_key(|(it, _)| it.is_err());
        let ran = started.iter().filter(|(it, _)| it.is_ok()).count();
        let handed = started
            .iter()
            .filter(|(it, _)| *it == Err(Failure::HandedOver))
            .count();
        assert_eq!((ran, handed), (1, 5), "round {round}: {started:?}");
        assert_eq!(raised.load(Ordering::Acquire), 5);
        assert_eq!(started[0].1, Ok(()));
    }
}

#[test]
fn a_copy_that_never_answers_is_told_of_and_is_not_a_handover() {
    let folder = folder("i3");
    let is_open = Arc::new(AtomicBool::new(false));
    let open = Arc::clone(&is_open);
    let (mut running, _) = instance(&folder, move || open.load(Ordering::Acquire), PATIENT);
    assert_eq!(running.start(), Ok(()));
    let short = Duration::from_millis(300);
    let (mut later, _) = instance(&folder, || true, short);
    assert_eq!(later.start(), Err(Failure::Unanswered(short)));
    // Once its window is open, it answers.
    is_open.store(true, Ordering::Release);
    let (mut later, _) = instance(&folder, || true, PATIENT);
    assert_eq!(later.start(), Err(Failure::HandedOver));
    assert_eq!(running.shutdown(soon()), Ok(()));
}

#[test]
fn a_socket_that_a_crashed_copy_left_is_taken_over() {
    let folder = folder("i4");
    fs::create_dir_all(&folder).unwrap();
    // What a copy that crashed leaves: a socket nobody listens at, and a lock nobody holds.
    drop(std::os::unix::net::UnixListener::bind(folder.join("instance.sock")).unwrap());
    let (mut next, _) = instance(&folder, || true, PATIENT);
    assert_eq!(next.start(), Ok(()));
    let (mut second, _) = instance(&folder, || true, PATIENT);
    assert_eq!(second.start(), Err(Failure::HandedOver));
    assert_eq!(next.shutdown(soon()), Ok(()));
}

#[test]
fn what_is_not_a_token_is_never_passed_on_and_the_raise_goes_without_it() {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let folder = folder("i6");
    let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = Arc::clone(&heard);
    let raise = move |token| {
        kept.lock().unwrap().push(token);
        true
    };
    let (mut running, _) = launch(&folder, None, raise, PATIENT);
    assert_eq!(running.start(), Ok(()));
    let long = format!("raise {}\n", "a".repeat(257));
    let sent: [&[u8]; 6] = [
        b"raise \0\n",
        b"raise a b\n",
        b"raise \x1b[2J\n",
        b"raise \n",
        b"raise \xff\xfe\n",
        long.as_bytes(),
    ];
    for said in sent {
        let mut stream = UnixStream::connect(folder.join("instance.sock")).unwrap();
        stream.write_all(said).unwrap();
        let mut answer = Vec::new();
        _ = stream.read_to_end(&mut answer);
        // The longest is cut before its new line, and so isn't a handover at all.
        let expected: &[u8] = if said.len() > 200 { b"" } else { b"!" };
        assert_eq!(answer, expected, "{said:?}");
    }
    assert_eq!(running.shutdown(soon()), Ok(()));
    assert_eq!(*heard.lock().unwrap(), [None, None, None, None, None]);
}

#[test]
fn a_handover_that_drips_is_cut_and_a_real_launch_still_hands_over() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    let folder = folder("i7");
    let (mut running, _) = instance(&folder, || true, PATIENT);
    assert_eq!(running.start(), Ok(()));
    let socket = folder.join("instance.sock");
    // A byte every half second, inside any one read's limit, for longer than any launch waits.
    let dripping = std::thread::spawn(move || {
        let mut stream = UnixStream::connect(socket).unwrap();
        for byte in b"raise ".iter().chain(&[b'a'; 200]) {
            if stream.write_all(&[*byte]).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    std::thread::sleep(Duration::from_millis(100));
    let began = Instant::now();
    // Ten times the whole message's limit.
    let (mut later, _) = instance(&folder, || true, Duration::from_secs(20));
    assert_eq!(
        later.start(),
        Err(Failure::HandedOver),
        "after {:?}",
        began.elapsed()
    );
    assert_eq!(running.shutdown(soon()), Ok(()));
    dripping.join().unwrap();
}

#[test]
fn only_the_person_may_write_the_socket() {
    use std::os::unix::fs::PermissionsExt;
    let folder = folder("i8");
    let (mut running, _) = instance(&folder, || true, PATIENT);
    assert_eq!(running.start(), Ok(()));
    let mode = fs::metadata(folder.join("instance.sock"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(running.shutdown(soon()), Ok(()));
}

#[test]
fn a_listener_that_hangs_is_late_and_the_next_launch_runs_all_the_same() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    let folder = folder("ib");
    let (hangs, is_hung) = channel();
    let (frees, freed) = channel::<()>();
    let (hangs, freed) = (Mutex::new(hangs), Mutex::new(freed));
    // A raise that never returns, against what it promises.
    let raise = move || {
        _ = hangs.lock().unwrap().send(());
        _ = freed.lock().unwrap().recv();
        false
    };
    let (mut running, _) = instance(&folder, raise, PATIENT);
    assert_eq!(running.start(), Ok(()));
    let mut stream = UnixStream::connect(folder.join("instance.sock")).unwrap();
    stream.write_all(b"raise\n").unwrap();
    assert_eq!(is_hung.recv_timeout(PATIENT), Ok(()));
    let late = running.shutdown(Instant::now() + Duration::from_millis(20));
    assert!(matches!(late, Err(Failure::Late(_))), "{late:?}");
    running.release_within_a_test();
    let (mut next, told) = instance(&folder, || true, PATIENT);
    assert_eq!(next.start(), Ok(()));
    assert!(matches!(told.take_if_there(), Some(None)));
    assert_eq!(next.shutdown(soon()), Ok(()));
    drop(frees);
}
