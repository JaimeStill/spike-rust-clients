//! Exactly one copy runs, whatever launches come and when: a later one hands over to the running copy only when
//! that copy answers, waits for one that is starting or closing, and is told when it never answers.
//!
//! The handover speaks over a Unix socket, so these run on Unix alone. Off Unix the lock still keeps one copy, but a
//! later launch can't hand over: a named pipe for Windows is M4's, with these tests run there.
#![cfg(unix)]

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use native_lifecycle::instance::{Instance, Launch};
use native_lifecycle::lifecycle::{
    Ended, Failure, Late, Lifecycle, Need, Part, Shutdown, Start, Subsystem,
};

/// Far longer than a handover takes.
const PATIENT: Duration = Duration::from_secs(10);

/// A socket's path has to be short, so the folder is under the target's own, by a short name.
/// Names are short: a Unix socket's path has a limit of about 107 bytes, and the target folder's own path takes most.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    _ = fs::remove_dir_all(&folder);
    folder
}

/// A moment to have shut down by, which none of these comes near.
fn soon() -> Instant {
    Instant::now() + PATIENT
}

fn told() -> Late<Vec<String>> {
    Lifecycle::default().late("instance")
}

fn instance(
    folder: &std::path::Path,
    raise: impl Fn() -> bool + Send + Sync + 'static,
    patience: Duration,
) -> (Instance, Late<Vec<String>>) {
    launch(folder, None, move |_| raise(), patience)
}

fn launch(
    folder: &std::path::Path,
    token: Option<&str>,
    raise: impl Fn(Option<String>) -> bool + Send + Sync + 'static,
    patience: Duration,
) -> (Instance, Late<Vec<String>>) {
    let told = told();
    let launch = Launch {
        program: "Ledger".to_owned(),
        folder: folder.to_path_buf(),
        token: token.map(str::to_owned),
    };
    (Instance::new(launch, raise, patience, told.clone()), told)
}

#[cfg(unix)]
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
                    (started, copy.shutdown(soon()))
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
fn a_launch_waits_for_a_copy_that_is_closing_and_runs_once_it_lets_go() {
    let folder = folder("i2");
    // A copy whose window has closed: it no longer answers, and is writing what the person chose.
    let (mut closing, _) = instance(&folder, || false, PATIENT);
    assert_eq!(closing.start(), Ok(()));
    let next = std::thread::spawn({
        let folder = folder.clone();
        move || {
            let (mut next, _) = instance(&folder, || true, PATIENT);
            (next.start(), next.shutdown(soon()))
        }
    });
    // Let it try against the closing copy before that one lets go; it passes either way, as long as it runs.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(closing.shutdown(soon()), Ok(()));
    assert_eq!(next.join().unwrap(), (Ok(()), Ok(())));
}

#[test]
fn a_copy_that_never_answers_is_told_of_and_is_not_a_handover() {
    let folder = folder("i3");
    let is_open = Arc::new(AtomicBool::new(false));
    let open = Arc::clone(&is_open);
    let (mut running, _) = instance(&folder, move || open.load(Ordering::Acquire), PATIENT);
    assert_eq!(running.start(), Ok(()));
    let (mut later, _) = instance(&folder, || true, Duration::from_millis(300));
    let Err(Failure::Failed(said)) = later.start() else {
        panic!("a silent copy took the launch");
    };
    assert!(
        said.contains("Ledger is already running, and didn't come to the front"),
        "{said}"
    );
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
fn a_claim_that_cannot_be_made_runs_without_it_and_tells_the_person() {
    let folder = folder("i5");
    // A file where the folder would be, so nothing can be made in it.
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&folder)
        .unwrap();
    let (mut copy, told) = instance(&folder, || true, PATIENT);
    assert_eq!(copy.start(), Ok(()));
    let told = told.take_if_there().unwrap();
    assert!(
        told[0].contains("Ledger couldn't make sure it runs only once"),
        "{told:?}"
    );
    assert_eq!(copy.shutdown(soon()), Ok(()));
}

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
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

/// One that writes a person's work, in the folder that the claim guards, and has ended by the time it is asked, or not.
struct Writer {
    _claimed: Need<Vec<String>>,
    is_late: bool,
}

impl Start for Writer {
    fn start(&mut self) -> Result<(), Failure> {
        Ok(())
    }
}

impl Shutdown for Writer {
    fn shutdown(&mut self, _by: Instant) -> Result<(), Failure> {
        if self.is_late {
            return Err(Failure::Late("it still writes".to_owned()));
        }
        Ok(())
    }
}

#[test]
fn the_claim_is_let_go_only_once_what_writes_has_ended() {
    for (name, is_late) in [("i9", false), ("i10", true)] {
        let folder = folder(name);
        let mut lifecycle = Lifecycle::default();
        let told = lifecycle.late("instance");
        let launch = Launch {
            program: "Ledger".to_owned(),
            folder: folder.clone(),
            token: None,
        };
        // Its need of the claim is the value it reads, as the app's disk reads it.
        let writer = Writer {
            _claimed: told.for_("writer"),
            is_late,
        };
        let claim = Instance::new(launch, |_| false, PATIENT, told);
        for (name, part) in [
            ("writer", Part::both(writer)),
            ("instance", Part::both(claim)),
        ] {
            lifecycle.add(Subsystem {
                name,
                needs: Vec::new(),
                part,
            });
        }
        let late = is_late.then(|| ("writer", Failure::Late("it still writes".to_owned())));
        let ended = lifecycle.run("edge", || ());
        assert_eq!(ended, Ended::Ran((), late.into_iter().collect()));
        // The run is over, and this process isn't: another copy would write beside the late one.
        let (mut next, _) = instance(&folder, || true, Duration::from_millis(50));
        let is_refused = matches!(next.start(), Err(Failure::Failed(_)));
        assert_eq!(is_refused, is_late);
    }
}

#[test]
fn a_listener_that_hangs_is_late_and_the_next_launch_runs_all_the_same() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    let folder = folder("i11");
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
    let (mut next, told) = instance(&folder, || true, PATIENT);
    assert_eq!(next.start(), Ok(()));
    assert_eq!(told.take_if_there(), Some(Vec::new()));
    assert_eq!(next.shutdown(soon()), Ok(()));
    drop(frees);
}
