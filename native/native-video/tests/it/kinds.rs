//! What is known of video here before there is a file.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_video::{Answer, Kind, Kinds, Missing, Outlook, Trouble, packages};

const ARCH: &str = "ID=arch";

fn missing(outlook: Outlook) -> Missing {
    match outlook {
        Outlook::Unlikely(missing) | Outlook::Never(Trouble::NoDecoder(missing)) => missing,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_file_is_judged_by_what_it_is_packed_as_and_what_most_such_hold() {
    let all = Kinds::new(&Kind::ALL, ARCH);
    let cases = [
        ("video/mp4", Kind::Mp4, Kind::H264),
        ("video/quicktime", Kind::Mp4, Kind::H264),
        ("video/x-matroska", Kind::Matroska, Kind::H264),
        ("video/webm", Kind::WebM, Kind::Vp9),
        ("audio/mp4", Kind::Mp4, Kind::Aac),
        ("audio/x-m4a", Kind::Mp4, Kind::Aac),
    ];
    for (media_type, packed, usual) in cases {
        assert_eq!(all.of(media_type), Outlook::Likely, "{media_type}");
        let with = |has: &[Kind]| Kinds::new(has, ARCH).of(media_type);
        assert_eq!(with(&[packed, usual]), Outlook::Likely, "{media_type}");
        // It may hold sound alone, which nobody asked for: so with nothing but what opens it, it isn't out of the question.
        let unlikely = with(&[packed]);
        assert!(matches!(unlikely, Outlook::Unlikely(_)), "{media_type}");
        assert_eq!(missing(unlikely).name, usual.named().words, "{media_type}");
        // With nothing that opens it, what is in it doesn't matter.
        let shut: Vec<_> = Kind::ALL.into_iter().filter(|it| *it != packed).collect();
        let never = with(&shut);
        assert!(matches!(never, Outlook::Never(_)), "{media_type}");
        assert_eq!(missing(never).name, packed.named().words, "{media_type}");
    }
    // AAC as it is, which nothing is packed around: it takes both, and nothing else is ever in one.
    for media_type in ["audio/aac", "audio/aacp"] {
        assert_eq!(all.of(media_type), Outlook::Likely, "{media_type}");
        for (has, lacks) in [
            (Kind::Aac, &["gst-plugins-good"]),
            (Kind::AacStream, &["gst-libav"]),
        ] {
            let never = Kinds::new(&[has], ARCH).of(media_type);
            assert!(matches!(never, Outlook::Never(_)), "{media_type}");
            assert_eq!(missing(never).packages, lacks, "{media_type}");
        }
    }
}

#[test]
fn no_package_is_named_for_avi_which_nothing_here_opens() {
    for kinds in [Kinds::new(&Kind::ALL, ARCH), Kinds::new(&[], ARCH)] {
        for media_type in ["video/x-msvideo", "video/avi"] {
            let never = Outlook::Never(Trouble::NotPlayed);
            assert_eq!(kinds.of(media_type), never, "{media_type}");
        }
    }
}

/// None of these four is of one try. The rest is of that one try, or of a file, and there was none.
#[test]
fn only_what_is_settled_says_that_video_never_plays_here() {
    let lack = missing(Kinds::new(&[], ARCH).of("audio/aac"));
    let settled = [
        Trouble::NotHere,
        Trouble::NoLibrary { package: None },
        Trouble::NotFound,
        Trouble::Unconfined,
    ];
    let unsaid = [
        Trouble::TooSlow,
        Trouble::Lost,
        Trouble::Broken,
        Trouble::NoRoom,
        Trouble::NoDecoder(lack),
        Trouble::NotPlayed,
        Trouble::Unreadable,
        Trouble::TooLong,
        Trouble::TooLarge,
        Trouble::UnknownKind,
        Trouble::Damaged,
    ];
    for why in settled {
        assert_eq!(Answer::from(Err(why.clone())), Answer::Never(why));
    }
    for why in unsaid {
        assert_eq!(Answer::from(Err(why.clone())), Answer::Unsaid(why));
    }
    let kinds = Kinds::new(&[Kind::Mp4], ARCH);
    assert_eq!(Answer::from(Ok(kinds.clone())), Answer::Plays(kinds));
}

#[test]
fn a_media_types_case_and_parameters_dont_count_and_one_that_isnt_known_is_likely() {
    let none = Kinds::new(&[], ARCH);
    for same in [
        "Video/MP4",
        "video/mp4; codecs=\"avc1.64001f\"",
        " video/mp4 ",
    ] {
        assert_eq!(none.of(same), none.of("video/mp4"), "{same}");
    }
    for unknown in ["", "video/x-own", "audio/flac", "video"] {
        assert_eq!(none.of(unknown), Outlook::Likely, "{unknown}");
    }
}

/// All of them at once, each once: a person who installs one and then reads of the next has tried in vain.
#[test]
fn what_is_missing_has_every_package_that_such_a_file_takes_by_the_system() {
    let of = |release, has: &[Kind]| missing(Kinds::new(has, release).of("video/mp4"));
    let (debian, fedora) = ("ID=debian", "ID=fedora");
    let shut = of(ARCH, &[]);
    assert_eq!(shut.kind, "video/quicktime");
    assert_eq!(shut.packages, ["gst-plugins-good", "gst-libav"]);
    let undecoded = of(ARCH, &[Kind::Mp4]);
    assert_eq!(undecoded.kind, "video/x-h264");
    assert_eq!(undecoded.packages, ["gst-libav"]);
    let good = "gstreamer1.0-plugins-good";
    assert_eq!(of(debian, &[]).packages, [good, "gstreamer1.0-libav"]);
    // Its FFmpeg has no H.264. Another package has it, which takes a stream that a third one makes.
    let h264 = ["gstreamer1-plugin-openh264", "gstreamer1-plugins-bad-free"];
    assert_eq!(of(fedora, &[Kind::Mp4, Kind::Aac]).packages, h264);
    let both = [h264[0], h264[1], "gstreamer1-plugin-libav"];
    assert_eq!(of(fedora, &[Kind::Mp4]).packages, both);
    assert_eq!(of("ID=own", &[]).packages, [""; 0]);
    // It has a package for the reader, and none for H.264: with the one a person would read of the other.
    assert_eq!(of("ID=rhel", &[]).packages, [""; 0]);
    let opened = missing(Kinds::new(&[], "ID=rhel").of("video/webm"));
    assert_eq!(opened.packages, ["gstreamer1-plugins-good"]);
    // What is there already isn't named: this opens and has its picture, and only the reader is missing.
    let unopened = of(ARCH, &[Kind::H264, Kind::Aac]);
    assert_eq!(unopened.packages, ["gst-plugins-good"]);
    let aac = missing(Kinds::new(&[], ARCH).of("audio/aac"));
    assert_eq!(
        (&*aac.kind, &*aac.packages),
        ("audio/mpeg", &["gst-plugins-good", "gst-libav"][..])
    );
}

#[test]
fn a_system_without_the_library_has_all_that_a_file_takes_named_with_it() {
    let arch = |media_type| packages::all(ARCH, media_type);
    let mp4 = ["gst-plugins-base", "gst-plugins-good", "gst-libav"];
    assert_eq!(arch("Video/MP4; codecs=\"avc1\""), mp4);
    assert_eq!(arch("video/webm"), mp4[..2]);
    assert_eq!(arch("audio/aac"), mp4);
    let rhel = packages::all("ID=\"rhel\"", "audio/aac");
    assert_eq!(rhel[2], "gstreamer1-plugin-libav (in EPEL)");
    // Nobody knows what else this takes, and it plays nowhere without the library.
    assert_eq!(arch("video/x-own"), mp4[..1]);
    assert_eq!(arch("video/x-msvideo"), [""; 0]);
    assert_eq!(packages::all("ID=own", "video/mp4"), [""; 0]);
    assert_eq!(packages::all("ID=rhel", "video/mp4"), [""; 0]);
    let debian = packages::all("ID=ubuntu\nID_LIKE=debian", "video/webm");
    let base = ["gstreamer1.0-plugins-base", "gstreamer1.0-plugins-good"];
    assert_eq!(debian, base);
}

#[cfg(target_os = "linux")]
mod asked {
    use super::{Answer, Kind, Kinds, Trouble};
    use crate::fake::kinds;
    use crate::support::PATIENCE;
    use crate::wrong::none_is_left;
    use std::time::Instant;

    #[test]
    fn the_helper_says_which_kinds_or_why_none_and_is_gone() {
        let Answer::Plays(has) = kinds("has") else {
            panic!("it plays none");
        };
        // Its packages are those of the system that this runs on.
        assert_eq!(
            has.of("video/mp4"),
            Kinds::new(&[Kind::Mp4, Kind::Av1], &release()).of("video/mp4")
        );
        assert_ne!(has, Kinds::new(&Kind::ALL, &release()));
        let cases = [
            ("older", Answer::Never(Trouble::NotHere)),
            ("unconfined", Answer::Never(Trouble::Unconfined)),
            ("elsewhere", Answer::Never(Trouble::NotFound)),
            ("mute", Answer::Unsaid(Trouble::TooSlow)),
            ("hangs", Answer::Unsaid(Trouble::TooSlow)),
            ("dies", Answer::Unsaid(Trouble::Lost)),
            ("strays", Answer::Unsaid(Trouble::Broken)),
        ];
        for (does, answer) in cases {
            let begin = Instant::now();
            assert_eq!(kinds(does), answer, "{does}");
            assert!(begin.elapsed() < PATIENCE);
            none_is_left();
        }
        for does in ["unloaded", "bare"] {
            assert!(
                matches!(kinds(does), Answer::Never(Trouble::NoLibrary { .. })),
                "{does}"
            );
        }
        let nobody = native_video::Helper::at("/usr/lib/no such helper");
        assert_eq!(nobody.asks(), Answer::Never(Trouble::NotHere));
    }

    fn release() -> String {
        std::fs::read_to_string("/etc/os-release").unwrap_or_default()
    }
}
