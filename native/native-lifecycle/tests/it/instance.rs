//! The lock that keeps one copy, on every system: it is held until the process ends, a launch waits for it, and a copy
//! that can't have it says so. What a launch says to the running copy is `handover`'s.

use std::fs::{self, OpenOptions};
use std::process::{Command, exit};
use std::time::Duration;

use native_lifecycle::instance::{Instance, Launch, Trouble};
use native_lifecycle::lifecycle::{Ended, Failure, Lifecycle, Part, Shutdown, Start, Subsystem};

use crate::support::{PATIENT, folder, instance, soon};

/// Names the folder to the process that `the_claim_outlasts_the_run_and_goes_with_the_process` starts of itself.
const CHILD: &str = "NATIVE_LIFECYCLE_TEST_CLAIM";

/// A whole run on the claim in `folder`, after which another copy is refused while this process goes on.
fn run_and_be_refused(folder: &std::path::Path) -> bool {
    let mut lifecycle = Lifecycle::default();
    let told = lifecycle.late("instance");
    let launch = Launch {
        folder: folder.to_path_buf(),
        token: None,
    };
    lifecycle.add(Subsystem {
        name: "instance",
        needs: Vec::new(),
        part: Part::both(Instance::new(launch, |_| true, PATIENT, told)),
    });
    let ended = lifecycle.run("edge", || ());
    let short = Duration::from_millis(50);
    let (mut next, _) = instance(folder, || true, short);
    ended == Ended::Ran((), Vec::new()) && next.start() == Err(Failure::Unanswered(short))
}

#[test]
fn the_claim_outlasts_the_run_and_goes_with_the_process() {
    if let Some(folder) = std::env::var_os(CHILD) {
        let code = if run_and_be_refused(folder.as_ref()) {
            7
        } else {
            1
        };
        #[expect(
            clippy::disallowed_methods,
            reason = "no thread of this process asks aws-lc for random numbers"
        )]
        exit(code);
    }
    let folder = folder("i9");
    // This test again, in a process of its own.
    let name = "instance::the_claim_outlasts_the_run_and_goes_with_the_process";
    let child = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact"])
        .env(CHILD, &folder)
        .output()
        .unwrap();
    assert_eq!(child.status.code(), Some(7), "{child:?}");
    let (mut next, told) = instance(&folder, || true, PATIENT);
    assert_eq!(next.start(), Ok(()));
    assert!(matches!(told.take_if_there(), Some(None)));
}

#[test]
fn a_launch_waits_for_a_copy_that_is_closing_and_runs_once_that_lets_go() {
    let folder = folder("i2");
    // A copy that is closing: it doesn't answer.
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
    closing.release_within_a_test();
    assert_eq!(next.join().unwrap(), (Ok(()), Ok(())));
}

#[test]
fn a_claim_that_cannot_be_made_runs_without_it_and_says_so() {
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
    let trouble = told.take_if_there().unwrap();
    assert!(
        matches!(trouble, Some(Trouble::Unclaimed(_))),
        "{trouble:?}"
    );
    assert_eq!(copy.shutdown(soon()), Ok(()));
}
