//! The app may change things only at this experiment's own Mikoshi; anywhere else it only reads.

use mikoshi_app::root::{OWN, access_to};
use native_core::request::Access;

#[test]
fn only_the_experiments_own_service_is_written_to() {
    assert_eq!(access_to(OWN), Access::ReadWrite);
    for other in [
        "http://127.0.0.1:18081/api",
        "http://localhost:18080/api",
        "https://mikoshi.example.com/api",
        "http://127.0.0.1:18080/api/",
        "",
    ] {
        assert_eq!(access_to(other), Access::ReadOnly, "{other}");
    }
}
