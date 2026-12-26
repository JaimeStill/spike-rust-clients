//! Puts TLS before a service on this machine, with a certificate of an authority made for this run, to look at a client
//! behind a private authority by hand. The authority's own certificate is written to FILE, for a store that is to trust it;
//! its key stays in memory, so nothing it signed outlives the run. It ends when its standard input does.
//!
//! usage: cargo run -p native-fixture --example private -- 127.0.0.1:PORT FILE [now|before|later|NAME]
//!   The last says what is wrong with the certificate for `localhost`: nothing, that it is over, that it is yet to begin, or
//!   that it is for NAME. The service's base URL is printed.

use std::io::Read;

use native_fixture::tls::{Authority, Relay, Valid};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [behind, file, wrong @ ..] = &arguments[..] else {
        panic!("it takes the service's address and a file; see the top of this example");
    };
    let authority = Authority::new();
    let shown = match wrong.first().map(String::as_str) {
        None | Some("now") => authority.sign("localhost", Valid::Now),
        Some("before") => authority.sign("localhost", Valid::Before),
        Some("later") => authority.sign("localhost", Valid::Later),
        Some(name) => authority.sign(name, Valid::Now),
    };
    let written = std::fs::write(file, authority.pem());
    written.unwrap_or_else(|error| panic!("{file}: {error}"));
    let behind = behind.parse();
    let relay = Relay::new(
        behind.unwrap_or_else(|error| panic!("the service's address: {error}")),
        shown,
    );
    println!("{}", relay.url("localhost"));
    _ = std::io::stdin().read_to_end(&mut Vec::new());
}
