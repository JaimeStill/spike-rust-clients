//! A program that is started, by a shell that does as it is told.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::io::Read as _;
use std::process::Stdio;

use native_lifecycle::child::{Child, bare};

fn shell(does: &str) -> Child {
    let mut command = bare("/bin/sh");
    let command_line = ["-c", does];
    command
        .args(command_line)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    Child::start(command).unwrap()
}

#[test]
fn it_is_given_no_variable_of_ours_and_keeps_what_it_ended_with() {
    assert!(std::env::var_os("PATH").is_some());
    let mut child = shell("echo \"[$HOME$USER$CARGO]\"; exit 7");
    let (_input, mut output) = child.pipes().unwrap();
    let mut said = String::new();
    output.read_to_string(&mut said).unwrap();
    assert_eq!(said, "[]\n");
    assert!(child.pipes().is_none(), "each is given once");
    assert_eq!(child.end().unwrap().code(), Some(7));
}

/// Whoever started us may have left us one so, and a library may open one.
#[cfg(unix)]
#[test]
fn it_closes_what_was_left_open_to_it() {
    use std::os::fd::AsRawFd as _;
    let left = rustix::io::dup(std::fs::File::open("/").unwrap()).unwrap();
    let number = left.as_raw_fd().to_string();
    let looks = format!("[ -e /dev/fd/{number} ] && echo open");
    let mut other = std::process::Command::new("/bin/sh");
    let said = other.args(["-c", &looks]).output().unwrap().stdout;
    assert_eq!(
        said, b"open\n",
        "it reaches a program that doesn't close it"
    );
    let mut child = bare(env!("CARGO_BIN_EXE_native-lifecycle-fake"));
    child
        .arg(number)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = Child::start(child).unwrap();
    let (_input, mut output) = child.pipes().unwrap();
    let mut said = String::new();
    output.read_to_string(&mut said).unwrap();
    assert_eq!(said, "closed\n");
    assert!(rustix::fs::fstat(left).is_ok(), "it is open here still");
}

#[test]
fn it_is_gone_once_it_is_dropped() {
    let mut child = shell("echo begun; exec sleep 600");
    let (_input, mut output) = child.pipes().unwrap();
    let mut begun = [0; 6];
    output.read_exact(&mut begun).unwrap();
    drop(child);
    // Its end of the pipe closed with it.
    assert_eq!(output.read(&mut begun).unwrap(), 0);
}

/// What a child of ours that was taken over tries (`fake/tries.rs`), and what came of each, `confined` or not.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn tried(how: &str) -> Vec<(String, String)> {
    use std::io::Write as _;
    use std::net::TcpListener;
    use std::os::unix::net::UnixListener;
    let folder = crate::support::folder(how);
    std::fs::create_dir(&folder).unwrap();
    for name in ["own", "old", "spare"] {
        std::fs::write(folder.join(name), "x").unwrap();
    }
    let _named = UnixListener::bind(folder.join("named")).unwrap();
    let listens = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut child = bare(env!("CARGO_BIN_EXE_native-lifecycle-fake"));
    child
        .arg(how)
        .arg(&folder)
        .arg(listens.local_addr().unwrap().port().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = Child::start(child).unwrap();
    let (mut input, mut output) = child.pipes().unwrap();
    input.write_all(b"x").unwrap();
    let mut said = String::new();
    output.read_to_string(&mut said).unwrap();
    let lines = said.lines().map(|it| it.split_once(": ").unwrap());
    lines
        .map(|(what, came)| (what.to_owned(), came.to_owned()))
        .collect()
}

/// Each goes through where it isn't confined, by which it is known to be a try of that.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_child_that_is_confined_does_its_work_and_nothing_else() {
    let free = tried("tries");
    let refused: Vec<_> = free.iter().filter(|it| it.1 != "went through").collect();
    assert!(refused.is_empty() && free.len() > 15, "{free:?}");
    let not_allowed = format!("refused by Some({})", libc::EPERM);
    for (what, came) in tried("confined") {
        let is_work = what.starts_with("its work");
        let expected = if is_work {
            "went through"
        } else {
            &not_allowed
        };
        assert_eq!(came, expected, "{what}");
    }
}
