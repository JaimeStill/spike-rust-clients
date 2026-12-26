//! Which package of a person's system has what is missing, for the systems whose names we know.

/// The packages of one family of systems.
struct Family {
    /// As `ID` or `ID_LIKE` name it.
    names: &'static [&'static str],
    library: &'static str,
    /// What opens MP4, MOV and Matroska, and decodes VP8 and VP9.
    good: &'static str,
    /// What decodes by FFmpeg.
    ffmpeg: &'static str,
}

const FAMILIES: [Family; 3] = [
    Family {
        names: &["arch"],
        library: "gstreamer",
        good: "gst-plugins-good",
        ffmpeg: "gst-libav",
    },
    Family {
        names: &["debian", "ubuntu"],
        library: "libgstreamer-plugins-base1.0-0",
        good: "gstreamer1.0-plugins-good",
        ffmpeg: "gstreamer1.0-libav",
    },
    Family {
        names: &["fedora", "rhel"],
        library: "gstreamer1-plugins-base",
        good: "gstreamer1-plugins-good",
        ffmpeg: "gstreamer1-plugin-libav",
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
const FFMPEG: [&str; 7] = [
    "video/x-h264",
    "video/x-h265",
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

/// The package that has what decodes this kind there.
pub fn decoder(release: &str, kind: &str) -> Option<&'static str> {
    let family = family(release)?;
    if GOOD.contains(&kind) {
        Some(family.good)
    } else if FFMPEG.contains(&kind) {
        Some(family.ffmpeg)
    } else {
        None
    }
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
