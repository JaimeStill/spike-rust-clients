//! Which package of a person's system has what is missing, for the systems whose names we know.

use crate::Kind;
use crate::kinds::{Shape, is_unread};

/// The packages of one family of systems, as a person is told of them.
struct Family {
    /// As `ID` or `ID_LIKE` name it.
    names: &'static [&'static str],
    /// GStreamer with the plugins without which nothing plays, and those for Opus and Vorbis. The next three don't bring all
    /// of it on every system.
    library: &'static str,
    /// What opens MP4, MOV and Matroska, and decodes VP8 and VP9.
    good: &'static [&'static str],
    /// What decodes by FFmpeg.
    ffmpeg: &'static [&'static str],
    h264: &'static [&'static str],
    h265: &'static [&'static str],
}

const FAMILIES: [Family; 4] = [
    Family {
        names: &["arch"],
        library: "gst-plugins-base",
        good: &["gst-plugins-good"],
        ffmpeg: &["gst-libav"],
        h264: &["gst-libav"],
        h265: &["gst-libav"],
    },
    Family {
        names: &["debian", "ubuntu"],
        library: "gstreamer1.0-plugins-base",
        good: &["gstreamer1.0-plugins-good"],
        ffmpeg: &["gstreamer1.0-libav"],
        h264: &["gstreamer1.0-libav"],
        h265: &["gstreamer1.0-libav"],
    },
    // What is made from Fedora has these too, but for OpenH264. FFmpeg's comes from a collection beside the system's own.
    Family {
        names: &["rhel"],
        library: "gstreamer1-plugins-base",
        good: &["gstreamer1-plugins-good"],
        ffmpeg: &["gstreamer1-plugin-libav (in EPEL)"],
        h264: &[],
        h265: &[],
    },
    // Its FFmpeg is built without H.264 and H.265. OpenH264 takes no stream as MP4 has it, and the bad set turns it into one
    // that it takes. For H.265 Fedora itself has nothing.
    Family {
        names: &["fedora"],
        library: "gstreamer1-plugins-base",
        good: &["gstreamer1-plugins-good"],
        ffmpeg: &["gstreamer1-plugin-libav"],
        h264: &["gstreamer1-plugin-openh264", "gstreamer1-plugins-bad-free"],
        h265: &[],
    },
];

/// What GStreamer calls the kinds that its good set opens or decodes, and those that FFmpeg does and most systems have
/// nothing else for.
const GOOD: [&str; 5] = [
    "video/quicktime",
    "video/x-matroska",
    "video/webm",
    "video/x-vp8",
    "video/x-vp9",
];
const FFMPEG: [&str; 5] = [
    "video/mpeg",
    "video/x-divx",
    "video/x-msmpeg",
    "audio/mpeg",
    "audio/x-ac3",
];

/// The system's own words of itself, `os-release`, as this needs them.
fn family(release: &str) -> Option<&'static Family> {
    let said = |key: &str| {
        let line = release.lines().find_map(|line| line.strip_prefix(key));
        line.unwrap_or_default().trim_matches('"').split(' ')
    };
    said("ID=")
        .chain(said("ID_LIKE="))
        .find_map(|name| FAMILIES.iter().find(|it| it.names.contains(&name)))
}

/// The package that has GStreamer itself, on the system that says this of itself.
pub fn library(release: &str) -> Option<&'static str> {
    family(release).map(|it| it.library)
}

/// The packages that a system of these words takes for this.
pub(crate) fn of(release: &str, kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::AacStream => family(release).map_or(&[], |it| it.good),
        _ => decoder(release, kind.called()),
    }
}

/// The packages that together decode this kind there. None where that isn't known, or nothing there does.
pub fn decoder(release: &str, kind: &str) -> &'static [&'static str] {
    let Some(family) = family(release) else {
        return &[];
    };
    match kind {
        "video/x-h264" => family.h264,
        "video/x-h265" => family.h265,
        _ if GOOD.contains(&kind) => family.good,
        _ if FFMPEG.contains(&kind) => family.ffmpeg,
        _ => &[],
    }
}

/// All that a person installs for files of this media type, on the system that says this of itself, where there is no
/// GStreamer yet: itself, and what most such files take. None where the system isn't known, or has nothing for such a file.
pub fn all(release: &str, media_type: &str) -> Vec<&'static str> {
    if is_unread(media_type) {
        return Vec::new();
    }
    let named = |kind| of(release, kind);
    let library = library(release).as_slice().to_vec();
    let Some(shape) = Shape::of(media_type) else {
        return library;
    };
    let [packed, usual] = shape.needed().map(named);
    together(&[&library, packed, usual], shape.sound.map_or(&[], named))
}

/// [`all`] on this system.
pub fn here(media_type: &str) -> Vec<&'static str> {
    all(&release(), media_type)
}

/// What a file must have and what it may have, each package once. None where something that it must have has none: whoever
/// installed the rest would read of that next.
pub(crate) fn together(must: &[&[&'static str]], may: &[&'static str]) -> Vec<&'static str> {
    let mut all = Vec::new();
    if must.iter().all(|it| !it.is_empty()) {
        for name in must.iter().copied().chain([may]).flatten() {
            if !all.contains(name) {
                all.push(*name);
            }
        }
    }
    all
}

/// What this system says of itself, or nothing.
#[cfg(target_os = "linux")]
pub(crate) fn release() -> String {
    use std::io::Read as _;
    /// Far more than any says.
    const LONGEST: u64 = 64 << 10;
    let mut said = String::new();
    for path in ["/etc/os-release", "/usr/lib/os-release"] {
        let read = std::fs::File::open(path);
        if read.is_ok_and(|it| it.take(LONGEST).read_to_string(&mut said).is_ok()) {
            break;
        }
        said.clear();
    }
    said
}

/// Nothing plays there, so no package is known.
#[cfg(not(target_os = "linux"))]
fn release() -> String {
    String::new()
}
