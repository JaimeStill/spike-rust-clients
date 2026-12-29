//! The service fails its test where one of its connections does.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::io::Read;
use std::net::TcpStream;

use native_fixture::server::{SOON, Service};

/// Asks a service whose connections all fail, and waits until this one has.
fn asked() -> Service {
    let service = Service::handled(|request, _| assert_eq!(request.line, "GET /api/other"));
    let mut stream = TcpStream::connect(service.address()).unwrap();
    std::io::Write::write_all(&mut stream, b"GET /api/this HTTP/1.1\r\n\r\n").unwrap();
    stream.set_read_timeout(Some(SOON)).unwrap();
    assert_eq!(stream.read(&mut [0]).unwrap(), 0, "the connection ends");
    service
}

#[test]
#[should_panic(expected = "a connection of the service failed: assertion")]
fn a_test_fails_with_a_connection_of_its_service() {
    drop(asked());
}

/// It would end the whole program.
#[test]
#[should_panic(expected = "the test's own")]
fn a_test_that_fails_already_is_told_by_its_own_failure() {
    let _service = asked();
    panic!("the test's own");
}
