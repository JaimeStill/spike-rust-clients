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
