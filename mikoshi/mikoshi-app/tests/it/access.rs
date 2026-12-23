//! The app may change things only at this experiment's own Mikoshi; anywhere else it only reads.

use mikoshi_app::root::{OWN, access_to};
use native_core::request::Access;

#[test]
fn only_the_experiments_own_service_is_written_to() {
    assert_eq!(access_to(OWN, false), Access::ReadWrite);
    for other in [
        "http://127.0.0.1:18081/api",
        "http://localhost:18080/api",
        "https://mikoshi.example.com/api",
        "http://127.0.0.1:18080/api/",
        "",
    ] {
        assert_eq!(access_to(other, false), Access::ReadOnly, "{other}");
    }
}

#[test]
fn asked_only_to_read_it_writes_nowhere() {
    for address in [
        OWN,
        "http://127.0.0.1:18080/api/",
        "https://mikoshi.example/api",
    ] {
        assert_eq!(access_to(address, true), Access::ReadOnly, "{address}");
    }
}
