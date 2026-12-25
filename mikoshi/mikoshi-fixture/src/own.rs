//! This experiment's own Mikoshi, which the live tests write to and no others.

/// Its address, for a test that `mise run live` started. Any other ends here, before it has sent anything: a wide filter
/// reaches the tests that are left out as well.
///
/// # Panics
///
/// Where `MIKOSHI_LIVE` isn't set, which `scripts/live.sh` alone does.
pub fn own() -> &'static str {
    let is_meant = std::env::var_os("MIKOSHI_LIVE").is_some();
    assert!(is_meant, "a live test runs by `mise run live` alone");
    "127.0.0.1:18080"
}
