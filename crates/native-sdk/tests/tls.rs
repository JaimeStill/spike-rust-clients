//! TLS: whom the client trusts, against a service on loopback.

#[cfg(test)]
mod support;

use native_sdk::client::{Access, Client, Options};
use native_sdk::error::Error;
use support::runtime;
use support::tls::Secure;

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
            "a_service_the_trust_store_vouches_for_is_accepted",
        ])
        .env(URL, service.url())
        .env("SSL_CERT_FILE", service.certificate_file("trusted.pem"))
        .env_remove("SSL_CERT_DIR")
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
    assert!(service.was_asked());
}
