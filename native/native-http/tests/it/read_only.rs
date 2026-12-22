//! A read-only client never lets a request that could write reach the network.

use std::net::TcpListener;

use crate::support::{Service, json, once, runtime};
use native_core::error::Error;
use native_core::request::Access;
use native_http::client::{Client, Options};

#[test]
fn every_write_is_refused_with_no_connection_made() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/api", listener.local_addr().unwrap());
    let client = Client::new(&url, Access::ReadOnly, Options::default()).unwrap();
    let path = ["contexts", "1"];
    runtime().block_on(async {
        assert_eq!(
            client.post::<()>(&path, "body", &once()).await,
            Err(Error::ReadOnly)
        );
        assert_eq!(
            client.put::<()>(&path, "body", &once()).await,
            Err(Error::ReadOnly)
        );
        assert_eq!(
            client.delete::<()>(&path, &[], &once()).await,
            Err(Error::ReadOnly)
        );
        let events = client.post_for_events::<()>(&path, "body", &once()).await;
        assert_eq!(events.err(), Some(Error::ReadOnly));
    });
    let connection = listener.accept().map_err(|error| error.kind());
    assert!(matches!(connection, Err(std::io::ErrorKind::WouldBlock)));
}

#[test]
fn reads_are_sent() {
    let service = Service::scripted(&[|stream| json(stream, "null")]);
    let client = Client::new(&service.url(), Access::ReadOnly, Options::default()).unwrap();
    assert_eq!(runtime().block_on(client.get::<()>(&["x"], &[])), Ok(()));
    assert_eq!(service.received().line, "GET /api/x");
}
