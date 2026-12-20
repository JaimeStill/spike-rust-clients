//! What the SDK's tests add to `mikoshi-fixture`'s service: following it, and work polled by hand.

#![allow(
    dead_code,
    unused_imports,
    reason = "each test file compiles this module and uses its own part of it"
)]

pub mod saving;
pub mod tls;
pub mod uploading;

use std::future::{Future, poll_fn};
use std::net::TcpStream;
use std::path::PathBuf;
use std::task::Poll;
use std::thread;
use std::time::Instant;

pub use mikoshi_fixture::server::{
    SOON, Script, Service, answer, end, json_and_stay, open_events, read, runtime, send,
    wait_for_close, write,
};
use native_sdk::events::{Follow, Reconnect};
use native_sdk::runtime::Runtime;

/// Follows `service`'s events from their end, or after a cursor.
pub fn follow_with(service: &Service, after: Option<&str>, reconnect: Reconnect) -> Follow {
    let query = [("start", "end")];
    let follow = service
        .client()
        .follow(&["events"], &query, after, reconnect);
    follow.unwrap()
}

pub fn json(stream: &mut TcpStream, body: &str) {
    answer(stream, "200 OK", "application/json; charset=utf-8", body);
}

pub fn problem(stream: &mut TcpStream, status: &str, body: &str) {
    answer(stream, status, "application/problem+json", body);
}

/// Waits until `happened` says so.
pub fn eventually(happened: impl Fn() -> bool) {
    let before = Instant::now();
    while !happened() {
        assert!(before.elapsed() < SOON);
        thread::yield_now();
    }
}

/// Polls `work` once on `runtime`, and cancels it if it isn't done.
pub fn poll_once<F: Future>(runtime: &Runtime, work: F) -> Poll<F::Output> {
    let mut work = Box::pin(work);
    runtime.block_on(poll_fn(|context| Poll::Ready(work.as_mut().poll(context))))
}

/// An empty folder for `test`, under the build's own folder for tests.
pub fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
