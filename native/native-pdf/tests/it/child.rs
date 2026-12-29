//! The process that is started for each piece of work: that it can do what it likes, and is always gone after.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::time::{Duration, Instant};

#[cfg(any(target_os = "linux", target_os = "macos"))]
use native_pdf::Ask;
use native_pdf::{Error, Program};

use crate::support::{Kept, ask, plain, program};

/// Many times what any of this takes.
const LONG: Duration = Duration::from_secs(60);

/// A program that does wrong, by the script of this name in `tests/children/`.
#[cfg(unix)]
fn wrong(name: &str) -> Program {
    Program::at(format!(
        "{}/tests/children/{name}.sh",
        env!("CARGO_MANIFEST_DIR")
    ))
}

/// The processes that this thread started and that aren't gone, those among them that ended and weren't waited for. Other
/// tests, on other threads of this process, have their own. The kernel lists them where it was built with
/// `CONFIG_PROC_CHILDREN`, as those of the common distributions are.
#[cfg(target_os = "linux")]
fn own_children() -> Vec<u32> {
    let all = std::fs::read_to_string("/proc/thread-self/children").unwrap();
    let ids = all.split_whitespace().map(|id| id.parse().unwrap());
    ids.collect()
}

/// The processes that another process started and that aren't gone.
#[cfg(target_os = "linux")]
fn children(of: u32) -> Vec<u32> {
    let parent = |id: u32| -> Option<u32> {
        let stat = std::fs::read_to_string(format!("/proc/{id}/stat")).ok()?;
        // Its name stands before, in brackets, and may have any letters.
        let after = stat.rsplit_once(')')?.1;
        after.split_whitespace().nth(1)?.parse().ok()
    };
    let all = std::fs::read_dir("/proc").unwrap().flatten();
    let ids = all.filter_map(|it| it.file_name().to_str()?.parse().ok());
    ids.filter(|id| parent(*id) == Some(of)).collect()
}

/// A page that is never done.
fn endless() -> Kept {
    use crate::support::{SMALL, one, stream};
    let says = "/PatternType 1/PaintType 1/TilingType 1/BBox[0 0 600 600]/XStep 0.1/YStep 0.1/Resources<<>>";
    let page = format!("{SMALL}/Resources<</Pattern<</P 5 0 R>>>>");
    let draws = stream("", b"/Pattern cs /P scn 0 0 200 100 re f");
    Kept::of(&one(&page, draws, vec![stream(says, b"0 0 1 1 re f")]))
}

#[test]
fn one_that_is_not_there_says_so() {
    let came = Program::at("/no/such/program").sizes(Kept::of(&plain()).open(), || true);
    assert!(matches!(came, Err(Error::Failed(_))), "{came:?}");
}

#[test]
fn a_page_that_nobody_wants_is_not_begun() {
    // It would fail if it were started.
    let program = Program::at("/no/such/program");
    let came = program.draw(Kept::of(&plain()).open(), ask(9), || false);
    assert_eq!(came, Err(Error::Unwanted));
}

/// Whether the test asks for sizes or for a page, what comes back is an error that says which.
#[cfg(unix)]
#[test]
fn one_that_does_wrong_ends_in_an_error() {
    let file = Kept::of(&plain());
    let makes_no_sense = Error::Failed("what draws it gave no answer that makes sense".to_owned());
    for (name, expected) in [
        ("silent", Error::TooSlow),
        ("dies", makes_no_sense.clone()),
        ("killed", Error::TooHeavy(native_pdf::HEAVIEST)),
        ("nonsense", makes_no_sense.clone()),
        ("boasts", makes_no_sense.clone()),
        ("another", makes_no_sense.clone()),
        ("elsewhere", makes_no_sense.clone()),
        ("floods", makes_no_sense),
    ] {
        let program = wrong(name);
        let program = if name == "silent" {
            program.within(Duration::from_millis(300))
        } else {
            program
        };
        let sizes = program.sizes(file.open(), || true);
        assert_eq!(sizes, Err(expected.clone()), "{name}");
        let page = program.draw(file.open(), ask(9), || true);
        assert_eq!(page, Err(expected), "{name}");
        #[cfg(target_os = "linux")]
        assert_eq!(own_children(), Vec::<u32>::new(), "{name} is left behind");
    }
}

/// The largest file is more than a pipe holds, so a process that never reads would hold up whoever writes to it.
#[cfg(unix)]
#[test]
fn one_that_never_reads_holds_up_nobody() {
    let mut file = plain();
    file.resize(8 << 20, b' ');
    let program = wrong("silent").within(Duration::from_millis(300));
    let began = Instant::now();
    let came = program.sizes(Kept::of(&file).open(), || true);
    assert_eq!(came, Err(Error::TooSlow));
    assert!(began.elapsed() < LONG);
}

#[cfg(target_os = "linux")]
#[test]
fn it_is_gone_once_nobody_waits_for_it() {
    let file = endless();
    let asked = std::cell::Cell::new(0);
    let came = program().draw(file.open(), ask(200), || {
        asked.set(asked.get() + 1);
        if asked.get() == 2 {
            assert_eq!(own_children().len(), 1, "it was started");
        }
        asked.get() < 3
    });
    assert_eq!(came, Err(Error::Unwanted));
    assert_eq!(own_children(), Vec::<u32>::new());
}

/// It begins as each child of ours does (`native_lifecycle::child::begin`), which also closes what was left open to it.
#[cfg(target_os = "linux")]
#[test]
fn it_is_the_first_to_be_ended_where_memory_runs_short() {
    let file = endless();
    let begun = Instant::now();
    let is_first = std::cell::Cell::new(false);
    let came = program().draw(file.open(), ask(200), || {
        let score = |id| std::fs::read_to_string(format!("/proc/{id}/oom_score_adj"));
        let mut own = own_children().into_iter().map(score);
        is_first.set(own.any(|it| it.is_ok_and(|it| it == "1000\n")));
        !is_first.get() && begun.elapsed() < LONG
    });
    assert!(is_first.get(), "{came:?}");
}

/// The kernel says of a process whether a filter holds it, and what its limit of memory is.
#[cfg(target_os = "linux")]
#[test]
fn it_is_held_to_its_work_and_its_memory_by_the_kernel() {
    let file = endless();
    let begun = Instant::now();
    let is_held = std::cell::Cell::new(false);
    let came = program().draw(file.open(), ask(200), || {
        let says = |id, what, line: &str| {
            let said = std::fs::read_to_string(format!("/proc/{id}/{what}")).unwrap_or_default();
            let words = |it: &str| it.split_whitespace().collect::<Vec<_>>().join(" ");
            said.lines().any(|it| words(it) == line)
        };
        let most = native_pdf::HEAVIEST + (128 << 20);
        let limit = format!("Max data size {most} {most} bytes");
        let mut own = own_children().into_iter();
        is_held.set(own.any(|id| says(id, "status", "Seccomp: 2") && says(id, "limits", &limit)));
        !is_held.get() && begun.elapsed() < LONG
    });
    assert!(is_held.get(), "{came:?}");
}

/// Why there are no sizes and no page of the file where the system doesn't confine the program: under a filter that refuses to
/// add another, as a kernel without filters answers.
#[cfg(target_os = "linux")]
fn unconfined(file: &Kept, page: Ask) -> [Option<Error>; 2] {
    use seccompiler::{BpfProgram, SeccompAction, SeccompFilter};
    std::thread::scope(|threads| {
        // It holds this thread, and what that starts.
        let held = threads.spawn(|| {
            let refused = [(libc::SYS_seccomp, vec![])].into();
            let no = SeccompAction::Errno(libc::EINVAL.unsigned_abs());
            let arch = std::env::consts::ARCH.try_into().unwrap();
            let filter = SeccompFilter::new(refused, SeccompAction::Allow, no, arch).unwrap();
            seccompiler::apply_filter(&BpfProgram::try_from(filter).unwrap()).unwrap();
            [
                program().sizes(file.open(), || true).err(),
                program().draw(file.open(), page, || true).err(),
            ]
        });
        held.join().unwrap()
    })
}

/// The same within a sandbox that allows everything: a process that is in one can't be put into another.
#[cfg(target_os = "macos")]
fn unconfined(file: &Kept, page: Ask) -> [Option<Error>; 2] {
    use std::os::unix::fs::PermissionsExt as _;
    let own = env!("CARGO_BIN_EXE_native-pdf");
    let script = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sandboxed.sh");
    let within = "/usr/bin/sandbox-exec -p '(version 1)(allow default)'";
    std::fs::write(
        &script,
        format!("#!/bin/sh\nexec {within} '{own}' \"$@\"\n"),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let program = Program::at(script);
    [
        program.sizes(file.open(), || true).err(),
        program.draw(file.open(), page, || true).err(),
    ]
}

/// What a stranger made isn't read by a process that could do what the person can.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn where_the_system_does_not_confine_it_no_file_is_opened() {
    let file = Kept::of(&plain());
    let page = ask(200);
    assert!(program().draw(file.open(), page, || true).is_ok());
    assert_eq!(
        unconfined(&file, page),
        [const { Some(Error::Unconfined) }; 2]
    );
    let said = Error::Unconfined.to_string();
    assert_eq!(said, "It can't be opened safely on this system.");
    assert!(!Error::Unconfined.may_pass(), "another try does no better");
}

/// A panic is one way out of the work that no line of it chose.
#[cfg(target_os = "linux")]
#[test]
fn it_is_gone_though_who_waited_panicked() {
    let file = endless();
    let asked = std::cell::Cell::new(0);
    let came = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        program().draw(file.open(), ask(200), || {
            asked.set(asked.get() + 1);
            assert!(asked.get() < 3, "as a test that fails");
            true
        })
    }));
    assert!(came.is_err());
    assert_eq!(own_children(), Vec::<u32>::new());
}

/// The program is killed as it draws, so nothing of its own can end what it started.
#[cfg(target_os = "linux")]
#[test]
fn it_ends_when_the_program_that_started_it_is_killed() {
    use std::process::{Command, Stdio};
    let file = endless();
    let mut program = Command::new(env!("CARGO_BIN_EXE_native-pdf"))
        .args([file.0.as_os_str(), "0".as_ref(), "200".as_ref()])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    // One is started for the sizes before the page's, which alone is told how large, and never ends by itself.
    let is_page = |id: &u32| {
        let said = std::fs::read(format!("/proc/{id}/cmdline")).unwrap_or_default();
        said.ends_with(b"\x00200\x00100\0")
    };
    let page = loop {
        if let Some(page) = children(program.id()).into_iter().find(is_page) {
            break page;
        }
        assert!(began.elapsed() < LONG, "none is started for the page");
        std::thread::sleep(Duration::from_millis(1));
    };
    program.kill().unwrap();
    program.wait().unwrap();
    let is_there = || {
        let stat = std::fs::read_to_string(format!("/proc/{page}/stat")).unwrap_or_default();
        // One that ended, and that nobody has waited for yet, is a Z.
        !stat.is_empty() && !stat.contains(") Z ")
    };
    let ended = Instant::now();
    while is_there() {
        // It would be stopped at 10 seconds by nobody: its starter is gone.
        assert!(ended.elapsed() < LONG, "it was left behind");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The bench that pictures are decoded on takes a page too. One that is dropped as it is drawn makes way for the next.
#[test]
fn on_a_bench_a_page_that_is_dropped_makes_way_for_the_next() {
    use native_http::runtime::{Bench, Runtime, Wanted};
    let runtime = Runtime::new().unwrap();
    let bench = Bench::default();
    let (begun, begins) = std::sync::mpsc::channel();
    let file = endless();
    let open = file.open();
    let first = runtime.spawn({
        let bench = bench.clone();
        async move {
            let work = move |wanted: &Wanted| {
                begun.send(()).unwrap();
                Ok(program().draw(open, ask(200), || wanted.is_so()))
            };
            _ = bench.run(work).await;
        }
    });
    begins.recv_timeout(LONG).unwrap();
    drop(first);
    let small = Kept::of(&plain());
    let open = small.open();
    let next = bench.run(move |wanted| Ok(program().draw(open, ask(200), || wanted.is_so())));
    let began = Instant::now();
    assert!(runtime.block_on(next).unwrap().is_ok());
    assert!(
        began.elapsed() < native_pdf::SLOWEST,
        "it waited the first one out"
    );
}

/// Whoever opened the file may have read from it before.
#[test]
fn a_file_is_read_from_its_start_wherever_it_stands() {
    use std::io::{Seek as _, SeekFrom};
    let kept = Kept::of(&plain());
    let mut file = kept.open();
    file.seek(SeekFrom::End(0)).unwrap();
    assert_eq!(
        program().sizes(file, || true).map(|it| it.sizes.len()),
        Ok(1)
    );
}

/// Pages of one PDF are drawn from one open file, and one that is dropped may still be read for a while.
#[test]
fn a_file_is_read_whole_while_another_reads_it_too() {
    use std::io::{Seek as _, SeekFrom};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    // Much more than a pipe holds, so that it goes in many reads.
    let mut bytes = plain();
    bytes.resize(8 << 20, b' ');
    let kept = Kept::of(&bytes);
    let file = Arc::new(kept.open());
    let is_over = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut other = &*file;
            while !is_over.load(Ordering::Relaxed) {
                other.seek(SeekFrom::End(0)).unwrap();
            }
        });
        let came: Vec<_> = (0..5)
            .map(|_| program().draw(Arc::clone(&file), ask(20), || true))
            .collect();
        is_over.store(true, Ordering::Relaxed);
        assert!(came.iter().all(Result::is_ok), "{came:?}");
    });
}

/// The kernel says of its own files that they are 4096 bytes long, whatever they hold: so such a one is a file that got
/// shorter after it was measured.
#[cfg(target_os = "linux")]
#[test]
fn a_file_that_got_shorter_is_not_waited_for() {
    let file = std::fs::File::open("/sys/devices/system/cpu/online").unwrap();
    assert_eq!(file.metadata().unwrap().len(), 4096);
    let came = program().sizes(file, || true);
    let why = "the file couldn't be read whole".to_owned();
    assert_eq!(came, Err(Error::Failed(why)));
}

/// Its starter's environment may have a key in it, which nothing that a file could turn against us may see.
#[cfg(unix)]
#[test]
fn it_sees_nothing_of_its_starters_environment() {
    assert!(
        std::env::var_os("CARGO_MANIFEST_DIR").is_some(),
        "there is something to see"
    );
    let came = wrong("looks").draw(Kept::of(&plain()).open(), ask(1), || true);
    assert_eq!(came.map(|it| it.size()), Ok((1, 1)));
}

/// The decoder gives no side of less than a point. What takes its place may.
#[cfg(unix)]
#[test]
fn a_page_that_it_says_is_too_small_to_see_has_no_size() {
    let sizes = wrong("tiny").sizes(Kept::of(&plain()).open(), || true);
    let is_known = sizes.map(|it| it.sizes.iter().map(native_pdf::Size::is_known).collect());
    assert_eq!(is_known, Ok(vec![false]));
}
