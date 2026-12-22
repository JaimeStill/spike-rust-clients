//! TLS: whom the client trusts, against a service on loopback.

use crate::support::runtime;
use crate::support::tls::Secure;
use native_core::error::Error;
use native_core::request::Access;
use native_http::client::{Client, Options};

fn read(url: &str) -> Result<u32, Error> {
    let client = Client::new(url, Access::ReadOnly, Options::default())?;
    runtime().block_on(client.get(&["x"], &[]))
}

#[test]
fn a_service_nobody_vouches_for_is_refused() {
    let service = Secure::new("7");
    match read(&service.url()) {
        Err(Error::Network(detail)) => assert!(detail.contains("certificate"), "{detail}"),
        other => panic!("{other:?}"),
    }
    assert!(!service.was_asked());
}

/// Only Linux lets a process name its own trust store. This test runs itself again as a child whose
/// store holds the service's certificate, so neither the machine nor this process changes.
#[cfg(target_os = "linux")]
#[test]
fn a_service_the_trust_store_vouches_for_is_accepted() {
    const URL: &str = "NATIVE_SDK_TEST_URL";
    if let Ok(url) = std::env::var(URL) {
        assert_eq!(read(&url), Ok(7));
        return;
    }
    let service = Secure::new("7");
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "tls::a_service_the_trust_store_vouches_for_is_accepted",
        ])
        .env(URL, service.url())
        .env("SSL_CERT_FILE", service.certificate_file("trusted.pem"))
        .env_remove("SSL_CERT_DIR")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success(), "{said}");
    // The child ran this test, and not none, as a name that no longer matches it would.
    assert!(said.contains(" 1 passed"), "{said}");
    assert!(service.was_asked());
}
