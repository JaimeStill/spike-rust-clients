//! What is known of video here before there is a file.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_video::{Kind, Kinds, Missing, Outlook, Trouble};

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
    let none = Kinds::new(&[], ARCH);
    let opens = [Kind::Mp4, Kind::Matroska, Kind::WebM, Kind::Avi];
    // Its type, what is asked for first, and one that is seldom in it.
    let cases = [
        ("video/mp4", Kind::H264, Some(Kind::Av1)),
        ("video/quicktime", Kind::H264, Some(Kind::H265)),
        ("video/x-matroska", Kind::H264, Some(Kind::Vp8)),
        ("video/webm", Kind::Vp9, Some(Kind::Av1)),
        ("video/x-msvideo", Kind::Mpeg4, Some(Kind::H264)),
        ("audio/mp4", Kind::Aac, None),
        ("audio/x-m4a", Kind::Aac, None),
        ("audio/aac", Kind::Aac, None),
        ("audio/aacp", Kind::Aac, None),
    ];
    for (media_type, usual, seldom) in cases {
        assert_eq!(all.of(media_type), Outlook::Likely, "{media_type}");
        assert!(
            matches!(none.of(media_type), Outlook::Never(_)),
            "{media_type}"
        );
        let with = |more: &[Kind]| Kinds::new(&[&opens, more].concat(), ARCH).of(media_type);
        assert_eq!(with(&[usual]), Outlook::Likely, "{media_type}");
        let lacks = with(&[]);
        assert!(matches!(lacks, Outlook::Never(_)), "{media_type}");
        assert_eq!(missing(lacks).name, usual.named().words, "{media_type}");
        if let Some(seldom) = seldom {
            let some = with(&[seldom]);
            assert!(matches!(some, Outlook::Unlikely(_)), "{media_type}");
            assert_eq!(missing(some).name, usual.named().words, "{media_type}");
            // With nothing that opens it, what is in it doesn't matter.
            let shut = Kinds::new(&[usual, seldom], ARCH).of(media_type);
            assert!(matches!(shut, Outlook::Never(_)), "{media_type}");
            assert!(missing(shut).name.ends_with("demuxer"), "{media_type}");
        }
    }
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

#[test]
fn what_is_missing_has_its_package_by_the_system() {
    let of = |release| missing(Kinds::new(&[Kind::Mp4], release).of("video/mp4"));
    let arch = of(ARCH);
    assert_eq!(
        (&*arch.kind, arch.package),
        ("video/x-h264", Some("gst-libav"))
    );
    assert_eq!(of("ID=debian").package, Some("gstreamer1.0-libav"));
    assert_eq!(of("ID=own").package, None);
    let aac = missing(Kinds::new(&[], ARCH).of("audio/aac"));
    assert_eq!((&*aac.kind, aac.package), ("audio/mpeg", Some("gst-libav")));
}

#[cfg(target_os = "linux")]
mod asked {
    use super::{Kind, Kinds, Trouble};
    use crate::fake::kinds;
    use crate::support::PATIENCE;
    use crate::wrong::none_is_left;
    use std::time::Instant;

    #[test]
    fn the_helper_says_which_kinds_or_why_none_and_is_gone() {
        let has = kinds("has").unwrap();
        // Its packages are those of the system that this runs on.
        assert_eq!(
            has.of("video/mp4"),
            Kinds::new(&[Kind::Mp4, Kind::Av1], &release()).of("video/mp4")
        );
        assert_ne!(has, Kinds::new(&Kind::ALL, &release()));
        let cases = [
            ("older", Trouble::NotHere),
            ("mute", Trouble::TooSlow),
            ("hangs", Trouble::TooSlow),
            ("dies", Trouble::Lost),
            ("strays", Trouble::Broken),
            ("unconfined", Trouble::Unconfined),
        ];
        for (does, why) in cases {
            let begin = Instant::now();
            assert_eq!(kinds(does), Err(why), "{does}");
            assert!(begin.elapsed() < PATIENCE);
            none_is_left();
        }
        for does in ["unloaded", "bare"] {
            assert!(
                matches!(kinds(does), Err(Trouble::NoLibrary { .. })),
                "{does}"
            );
        }
        let nobody = native_video::Helper::at("/usr/lib/no such helper");
        assert_eq!(nobody.asks(), Err(Trouble::NotHere));
    }

    fn release() -> String {
        std::fs::read_to_string("/etc/os-release").unwrap_or_default()
    }
}
