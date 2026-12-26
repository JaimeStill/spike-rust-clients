//! That the program that runs is confined, that it refuses where it can't be, and that none is left behind.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::Instant;

use native_video::{Answer, Outlook, Trouble};
use seccompiler::{BpfProgram, SeccompAction, SeccompFilter, apply_filter};

use crate::files::{helper, of, open, read};
use crate::support::{Nowhere, PATIENCE, ms, said};

/// The one process that this one started.
fn child() -> String {
    let tasks = std::fs::read_dir("/proc/self/task").unwrap();
    let children = tasks.map(|it| std::fs::read_to_string(it.unwrap().path().join("children")));
    let children: String = children.map(Result::unwrap_or_default).collect();
    children.split_whitespace().next().unwrap().to_owned()
}

#[test]
fn the_helper_that_plays_is_held_by_the_kernel() {
    let mut bench = open("steps.mp4", Nowhere).unwrap();
    bench.begins();
    let of = |name| std::fs::read_to_string(format!("/proc/{}/{name}", child())).unwrap();
    let status = of("status");
    let told = |key: &str| {
        let line = status.lines().find_map(|it| it.strip_prefix(key)).unwrap();
        line.trim().to_owned()
    };
    assert_eq!(
        (told("Seccomp:"), told("NoNewPrivs:")),
        ("2".to_owned(), "1".to_owned())
    );
    assert_eq!(of("oom_score_adj"), "1000\n", "it is ended before others");
    let limits = of("limits");
    for (name, most) in [("Max data size", "1073741824"), ("Max core file size", "0")] {
        let line = limits.lines().find_map(|it| it.strip_prefix(name)).unwrap();
        assert_eq!(line.split_whitespace().next(), Some(most), "{name}");
    }
    // What it loaded is on the list, and nothing that a person installed for something else.
    let maps = of("maps");
    assert!(maps.contains("libgstplayback.so"));
    for other in [
        "libgstpulse",
        "libgstsouphttpsrc",
        "libgstva",
        "libgstnvcodec",
    ] {
        assert!(!maps.contains(other), "{other}");
    }
}

#[test]
fn where_the_kernel_has_no_landlock_it_refuses_to_play() {
    // A thread that is told so of these calls, as by a kernel without them. What it starts is told the same.
    let calls = [libc::SYS_landlock_create_ruleset].map(|it| (it, vec![]));
    let none = SeccompAction::Errno(libc::ENOSYS.unsigned_abs());
    let arch = std::env::consts::ARCH.try_into().unwrap();
    let filter = SeccompFilter::new(calls.into(), SeccompAction::Allow, none, arch).unwrap();
    let refused = std::thread::spawn(move || {
        let filter: BpfProgram = filter.try_into().unwrap();
        apply_filter(&filter).unwrap();
        (open("steps.mp4", Nowhere).err(), helper().asks())
    });
    let why = Trouble::Unconfined;
    let refused = refused.join().unwrap();
    assert_eq!(refused, (Some(why.clone()), Answer::Never(why)));
}

/// By the same confinement as for a video. Every kind of the files here is found, which the other tests play.
#[test]
fn it_says_which_kinds_this_system_decodes() {
    let Answer::Plays(kinds) = helper().asks() else {
        panic!("it plays none");
    };
    for media_type in [
        "video/mp4",
        "video/webm",
        "video/x-matroska",
        "audio/mp4",
        "audio/aac",
    ] {
        assert_eq!(kinds.of(media_type), Outlook::Likely, "{media_type}");
    }
}

/// As it is said before there is one, and no package with it: the system may well have a reader, which isn't loaded.
#[test]
fn an_avi_isnt_played_and_nothing_is_said_to_be_missing() {
    let list = b"LIST\xC0\0\0\0hdrlavih\x38\0\0\0";
    let file = [&b"RIFF\0\x10\0\0AVI "[..], list, &[0; 4096]].concat();
    assert_eq!(of(&file, Nowhere).err(), Some(Trouble::NotPlayed));
}

#[test]
fn it_ends_by_itself_once_who_started_it_is_gone() {
    use std::io::{Seek as _, Write as _};
    // At once; in the middle of a word that nobody reads; and where it has sent all that it may, and waits to be asked.
    for (name, waits) in [("steps.webm", 0), ("steps.webm", 400), ("silent.mp4", 400)] {
        let mut file = said("");
        file.write_all(&read(name)).unwrap();
        file.rewind().unwrap();
        let (ours, theirs) = UnixStream::pair().unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_native-video-helper"));
        command.env_clear().stderr(Stdio::null());
        command.stdin(file).stdout(OwnedFd::from(theirs));
        let mut helper = command.spawn().unwrap();
        drop(command);
        std::thread::sleep(ms(waits));
        assert_eq!(helper.try_wait().unwrap(), None);
        drop(ours);
        let begin = Instant::now();
        let ended = loop {
            if let Some(ended) = helper.try_wait().unwrap() {
                break ended;
            }
            assert!(begin.elapsed() < PATIENCE, "it is left");
            std::thread::sleep(ms(5));
        };
        assert!(ended.success(), "{ended}");
    }
}
