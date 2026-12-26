//! What is worked out of what is told: messages, sizes, and packages.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::Arc;
use std::time::Duration;

use native_video::wire::{
    Asked, Credit, HEAD, Head, LONGEST_NAME, LONGEST_PIECE, Lack, Said, Track, Why,
};
use native_video::{Colours, Frame, Kind, Matrix, Turn, WIDEST, half, packages};

fn frame() -> Frame {
    Frame {
        at: Duration::from_nanos(1_234_567_890_123),
        lasts: Duration::from_millis(40),
        size: (3, 5),
        pixel: (4, 3),
        turn: Turn {
            quarters: 3,
            is_mirrored: true,
        },
        colours: Colours {
            matrix: Matrix::Bt2020,
            is_full: true,
            is_hdr: true,
        },
        pixels: Arc::new((0..15 + 12).collect()),
    }
}

/// What it is written as, read again as the other side reads it.
fn read(bytes: &[u8]) -> Option<Said> {
    let (head, body) = bytes.split_first_chunk::<HEAD>().unwrap();
    let head = Head::of(head)?;
    Said::of(head, Arc::new(body.to_vec()))
}

fn written(said: &Said) -> Vec<u8> {
    let mut bytes = Vec::new();
    said.write(&mut bytes).unwrap();
    bytes
}

#[test]
fn what_the_helper_says_is_read_as_it_was_said() {
    let lack = || Lack {
        kind: "video/x-h264".to_owned(),
        name: "H.264 decoder".to_owned(),
    };
    let ready = |length, picture, sound| Said::Ready {
        length,
        picture,
        sound,
    };
    for said in [
        Said::Hello(7),
        ready(None, Track::Plays, Track::None),
        ready(
            Some(Duration::from_millis(5_250)),
            Track::Lacks(lack()),
            Track::Lacks(lack()),
        ),
        Said::Picture(9, frame()),
        Said::Sound(9, Duration::from_millis(100), vec![0.5, -0.25, 1.0, 0.0]),
        Said::PicturesEnd(9),
        Said::SoundEnd(u32::MAX),
        Said::Failed(Why::Unconfined),
        Said::Failed(Why::NoPlugins),
        Said::Failed(Why::NotFound),
        Said::Failed(Why::UnknownKind),
        Said::Failed(Why::Damaged),
        Said::Failed(Why::TooLarge),
        Said::Failed(Why::NoDecoder(lack(), None)),
        Said::Failed(Why::NoDecoder(lack(), Some(lack()))),
        Said::Failed(Why::NotPlayed),
        Said::Kinds(vec![]),
        Said::Kinds(vec![Kind::Mp4, Kind::Vp9, Kind::Aac]),
        Said::Kinds(Kind::ALL.to_vec()),
    ] {
        assert_eq!(read(&written(&said)), Some(said));
    }
    for asked in [
        Asked::Seek(3, Duration::from_millis(1_500)),
        Asked::More(
            3,
            Credit {
                pictures: 2,
                pieces: 5,
            },
        ),
    ] {
        assert_eq!(Asked::of(&asked.bytes()), Some(asked));
    }
}

#[test]
fn a_name_is_cut_within_its_length_and_holds_no_marks_that_steer_a_screen() {
    let long = Lack {
        kind: "\u{1b}[2Ja\nb".to_owned(),
        // Its bytes don't end where the most of them do.
        name: "é".repeat(LONGEST_NAME) + "x",
    };
    let Some(Said::Failed(Why::NoDecoder(lack, None))) =
        read(&written(&Said::Failed(Why::NoDecoder(long, None))))
    else {
        panic!("it isn't read");
    };
    assert_eq!(lack.kind, "[2Jab");
    assert_eq!(lack.name, "é".repeat(LONGEST_NAME / 2));
}

#[test]
fn a_message_that_makes_no_sense_is_refused() {
    let picture = written(&Said::Picture(9, frame()));
    let changed = |at: usize, to: &[u8]| {
        let mut bytes = picture.clone();
        bytes[at..at + to.len()].copy_from_slice(to);
        read(&bytes)
    };
    assert!(changed(0, &[]).is_some());
    // Its facts are the last 20 bytes: two sides, the shape of a pixel, the turn, and the colours.
    let facts = picture.len() - 20;
    for (at, to) in [
        (0, 0_u32),
        (0, 99),
        (24, u32::MAX),
        (facts, 0),
        (facts, 4),
        (facts, u32::MAX),
        (facts + 4, 6),
        (facts + 8, 0),
        (facts + 12, 0),
        (facts + 12, 0x1_0000),
    ] {
        assert_eq!(changed(at, &to.to_le_bytes()), None, "{to} at {at}");
    }
    assert_eq!(changed(facts + 16, &[8]), None, "a turn that is none");
    assert_eq!(changed(facts + 17, &[3]), None, "colours of nobody");
    for samples in [0, 1, 2 * LONGEST_PIECE + 2] {
        let sound = Said::Sound(9, Duration::ZERO, vec![0.0; samples]);
        assert_eq!(read(&written(&sound)), None, "{samples} samples");
    }
    // Each cut short, as its head tells it.
    let ready = written(&Said::Ready {
        length: None,
        picture: Track::Lacks(Lack::default()),
        sound: Track::None,
    });
    for length in 0..ready.len() - HEAD {
        let mut cut = ready[..HEAD + length].to_vec();
        cut[24] = u8::try_from(length).unwrap();
        assert_eq!(read(&cut), None, "{length}");
    }
    let mut kinds = written(&Said::Kinds(vec![]));
    kinds[5] = 0x80;
    assert_eq!(read(&kinds), None, "a kind that is none");
    assert_eq!(Asked::of(&[0; HEAD]), None);
}

#[test]
fn a_picture_has_a_size_that_may_be_and_is_shown_turned_and_square() {
    assert_eq!(Frame::bytes((1_920, 1_080)), Some(3_110_400));
    assert_eq!(Frame::bytes((3, 5)), Some(15 + 12));
    assert_eq!(Frame::bytes((WIDEST, 4_320)), Some(53_084_160));
    for size in [
        (0, 1_080),
        (1, 0),
        (WIDEST + 1, 1),
        (1, WIDEST + 1),
        (WIDEST, 4_321),
        (u32::MAX, u32::MAX),
    ] {
        assert_eq!(Frame::bytes(size), None, "{size:?}");
    }
    let frame = frame();
    let [light, blue, red] = frame.planes();
    assert_eq!((light.len(), half(frame.size)), (15, (2, 3)));
    assert_eq!(
        (blue, red),
        (&[15, 16, 17, 18, 19, 20][..], &[21, 22, 23, 24, 25, 26][..])
    );
    let shown = |size, pixel, quarters| {
        let turn = Turn {
            quarters,
            is_mirrored: false,
        };
        let frame = Frame {
            size,
            pixel,
            turn,
            ..frame.clone()
        };
        frame.shown()
    };
    assert_eq!(shown((720, 576), (16, 15), 0), (768, 576));
    assert_eq!(shown((720, 480), (8, 9), 0), (720, 540));
    assert_eq!(shown((1_920, 1_080), (1, 1), 1), (1_080, 1_920));
    assert_eq!(shown((1_920, 1_080), (1, 1), 2), (1_920, 1_080));
}

#[test]
fn colours_that_arent_named_are_taken_by_the_pictures_height() {
    assert_eq!(Colours::unnamed(576).matrix, Matrix::Bt601);
    assert_eq!(Colours::unnamed(720).matrix, Matrix::Bt709);
}

#[test]
fn what_is_missing_is_named_as_the_persons_system_names_it() {
    let arch = "NAME=\"Some Arch\"\nID=own\nID_LIKE=arch\n";
    let ubuntu = "ID=ubuntu\nID_LIKE=debian\n";
    let mint = "ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n";
    let fedora = "ID=fedora\n";
    assert_eq!(packages::library(arch), Some("gst-plugins-base"));
    assert_eq!(packages::library(fedora), Some("gstreamer1-plugins-base"));
    let decoder = |release| packages::decoder(release, "video/x-h264");
    assert_eq!(decoder(arch), ["gst-libav"]);
    assert_eq!(decoder(ubuntu), ["gstreamer1.0-libav"]);
    assert_eq!(decoder(mint), ["gstreamer1.0-libav"]);
    let openh264 = ["gstreamer1-plugin-openh264", "gstreamer1-plugins-bad-free"];
    assert_eq!(decoder(fedora), openh264);
    // It is no Fedora, though it is like one, and has none of this.
    let rocky = "ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\n";
    assert_eq!(decoder(rocky), [""; 0]);
    assert_eq!(packages::decoder(rocky, "audio/mpeg").len(), 1);
    let good = packages::decoder(arch, "video/x-vp9");
    assert_eq!(good, ["gst-plugins-good"]);
    // What isn't known isn't guessed.
    assert_eq!(packages::decoder(arch, "video/x-av1"), [""; 0]);
    for release in ["", "ID=plan9", "SOME_ID=arch"] {
        assert_eq!(packages::library(release), None, "{release}");
    }
}
