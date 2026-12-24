//! What the tests of the claim share: its folder, its launches, and a time that none of them comes near.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use native_lifecycle::instance::{Instance, Launch, Trouble};
use native_lifecycle::lifecycle::{Late, Lifecycle};

/// Far longer than a handover takes.
pub const PATIENT: Duration = Duration::from_secs(10);

/// A new folder. A socket's path has room for about 107 bytes, and the target's own path takes most, so `name` is short.
pub fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    _ = fs::remove_dir_all(&folder);
    folder
}

/// A moment to have shut down by.
pub fn soon() -> Instant {
    Instant::now() + PATIENT
}

/// A launch with no token, and what is wrong with its claim once it started.
pub fn instance(
    folder: &Path,
    raise: impl Fn() -> bool + Send + Sync + 'static,
    patience: Duration,
) -> (Instance, Late<Option<Trouble>>) {
    launch(folder, None, move |_| raise(), patience)
}

/// The same, with the token its launcher gave it.
pub fn launch(
    folder: &Path,
    token: Option<&str>,
    raise: impl Fn(Option<String>) -> bool + Send + Sync + 'static,
    patience: Duration,
) -> (Instance, Late<Option<Trouble>>) {
    let told = Lifecycle::default().late("instance");
    let launch = Launch {
        folder: folder.to_path_buf(),
        token: token.map(str::to_owned),
    };
    (Instance::new(launch, raise, patience, told.clone()), told)
}
