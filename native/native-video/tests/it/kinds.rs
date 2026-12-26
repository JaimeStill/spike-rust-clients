//! What is known of video here before there is a file.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_video::{Answer, Kind, Kinds, Missing, Outlook, Trouble};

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
    // AAC as it is, which nothing is packed around.
    let none = Kinds::new(&[Kind::Mp4], ARCH);
    for media_type in ["audio/aac", "audio/aacp"] {
        assert_eq!(all.of(media_type), Outlook::Likely, "{media_type}");
        assert!(
            matches!(none.of(media_type), Outlook::Never(_)),
            "{media_type}"
        );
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

/// What a person installs changes the first three alone. The rest is of that one try, or of a file, and there was none.
#[test]
fn only_what_is_settled_says_that_video_never_plays_here() {
    let lack = missing(Kinds::new(&[], ARCH).of("audio/aac"));
    let settled = [
        Trouble::NotHere,
        Trouble::NoLibrary { package: None },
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
