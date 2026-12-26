//! Which of GStreamer's plugins are loaded: these, and no other that a system may have. GStreamer's own search is off,
//! and so is the list that it would write to the disk.
//!
//! What each is, and by which license, is in `docs/decisions/0012-media.md`: a plugin's own word on that can't be trusted.

use std::path::{Path, PathBuf};

use gstreamer as gst;
use native_video::wire::Why;

/// Without all of these nothing plays.
const NEEDED: [&str; 6] = [
    "app",
    "audioconvert",
    "audioresample",
    "coreelements",
    "playback",
    "typefindfunctions",
];

/// Each of these plays something. The first is one of two by the version: they were joined into one in 1.22.
const OTHERS: [&str; 17] = [
    "videoconvertscale",
    "videoconvert",
    "aom",
    "audioparsers",
    "dav1d",
    "de265",
    "fdkaac",
    "isomp4",
    "libav",
    "matroska",
    "ogg",
    "openh264",
    "opus",
    "opusparse",
    "videoparsersbad",
    "vorbis",
    "vpx",
];

/// Turns GStreamer's search off, by the only way that it has: its environment.
#[expect(
    unsafe_code,
    reason = "GStreamer reads this from the environment alone, and no other thread runs yet"
)]
pub fn search_nowhere() {
    for (name, to) in [
        ("GST_PLUGIN_SYSTEM_PATH_1_0", ""),
        ("GST_PLUGIN_PATH_1_0", ""),
        ("GST_REGISTRY_DISABLE", "yes"),
        ("GST_REGISTRY_FORK", "no"),
    ] {
        // SAFETY: `main` calls this before anything starts a thread.
        unsafe { std::env::set_var(name, to) };
    }
}

/// Where a system keeps them.
fn folder() -> Option<PathBuf> {
    let own = format!(
        "/usr/lib/{}-linux-gnu/gstreamer-1.0",
        std::env::consts::ARCH
    );
    [&*own, "/usr/lib64/gstreamer-1.0", "/usr/lib/gstreamer-1.0"]
        .into_iter()
        .find(|it| file(Path::new(it), "coreelements").exists())
        .map(PathBuf::from)
}

fn file(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("libgst{name}.so"))
}

/// Loads what the system has of them, or says why nothing plays: they aren't where a system keeps them, or aren't enough.
pub fn load() -> Result<(), Why> {
    let folder = folder().ok_or(Why::NotFound)?;
    let is_loaded = |name: &&str| gst::Plugin::load_file(file(&folder, name)).is_ok();
    let has_all = NEEDED.iter().all(&is_loaded);
    let has_some = has_all && OTHERS.iter().filter(|it| is_loaded(it)).count() > 0;
    has_some.then_some(()).ok_or(Why::NoPlugins)
}
