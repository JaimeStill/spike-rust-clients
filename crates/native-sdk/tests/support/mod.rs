//! What the SDK's tests add to `mikoshi-fixture`'s service: event streams, and work polled by hand.

#![allow(
    dead_code,
    unused_imports,
    reason = "each test file compiles this module and uses its own part of it"
)]

pub mod tls;

use std::future::{Future, poll_fn};
use std::net::TcpStream;
use std::task::Poll;
use std::thread;
use std::time::Instant;

pub use mikoshi_fixture::server::{
    SOON, Script, Service, answer, json_and_stay, read, runtime, wait_for_close, write,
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

/// Opens an event stream that goes on until [`end`], or breaks when the connection closes first.
pub fn open_events(stream: &mut TcpStream) {
    let head =
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\n\r\n";
    write(stream, head);
}

pub fn send(stream: &mut TcpStream, bytes: impl AsRef<[u8]>) {
    let bytes = bytes.as_ref();
    write(stream, format!("{:x}\r\n", bytes.len()));
    write(stream, bytes);
    write(stream, "\r\n");
}

pub fn end(stream: &mut TcpStream) {
    write(stream, "0\r\n\r\n");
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
