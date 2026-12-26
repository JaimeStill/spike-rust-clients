//! What a file holds, and that each sample is from the place it is told to be from, at the beginning and after a seek.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::time::Duration;

use native_sound::{Decoder, Fault, Read, Source};

use crate::support::{after, file, off, rest, wav, written};

/// A file, its codec, its rate, how many frames its places may be off, and how much a sample may differ. Matroska tells a
/// place to a thousandth of a second, and a packet's length too.
const FILES: [(&str, &str, u32, i64, f64); 8] = [
    ("sweep.wav", "PCM", 44_100, 0, 0.001),
    ("sweep.flac", "FLAC", 44_100, 0, 0.001),
    ("sweep.mp4", "FLAC", 44_100, 0, 0.001),
    ("sweep.mp3", "MP3", 44_100, 1, 0.05),
    ("sweep.ogg", "Vorbis", 44_100, 0, 0.1),
    ("sweep.mka", "Vorbis", 44_100, 90, 0.1),
    ("sweep.opus", "Opus", 48_000, 1, 0.1),
    ("sweep.webm", "Opus", 48_000, 96, 0.1),
];

fn open(name: &str) -> Decoder {
    if name == "sweep.wav" {
        return Decoder::at(&written(name, &wav(44_100, 88_200).0)).unwrap();
    }
    Decoder::at(&file(name)).unwrap()
}

#[test]
fn each_kind_says_what_is_in_it_and_plays_from_its_first_sample_to_its_last() {
    for (name, codec, rate, near, unlike) in FILES {
        let mut decoder = open(name);
        assert_eq!(
            (decoder.codec(), decoder.shape().rate()),
            (codec, rate),
            "{name}"
        );
        assert_eq!(decoder.shape().channels(), 2);
        assert!(!decoder.has_picture());
        let told = decoder.length().unwrap();
        // Matroska's length is of whole packets.
        let off_by = Duration::from_millis(if near > 1 { 15 } else { 1 });
        assert!(
            told.abs_diff(Duration::from_secs(2)) <= off_by,
            "{name}: {told:?}"
        );

        let (pieces, end) = rest(&mut decoder).unwrap();
        let mut next = pieces[0].at;
        assert!(next <= near.unsigned_abs(), "{name}: from {next}");
        let first = next;
        for piece in &pieces {
            assert_eq!((piece.number, piece.at), (0, next), "{name}");
            next += u64::try_from(piece.samples.len() / 2).unwrap();
        }
        assert_eq!(end, Some(next), "{name}");
        // Matroska doesn't say how much of the last packet is no more of the sound.
        let late = if near > 1 { u64::from(rate) / 40 } else { 0 };
        assert!(
            (u64::from(rate) * 2..=u64::from(rate) * 2 + late).contains(&next),
            "{name}: {next}"
        );

        let all: Vec<f32> = pieces.into_iter().flat_map(|piece| piece.samples).collect();
        let (lag, error) = off(&all[..20_000], first, rate);
        assert!(
            lag.abs() <= near && error < unlike,
            "{name}: {lag} frames, {error}"
        );
    }
}

#[test]
fn after_a_seek_the_first_sample_is_the_one_that_was_asked_for() {
    for (name, _, rate, near, unlike) in FILES {
        let mut decoder = open(name);
        // Forward, back, to the beginning, and close to the end.
        for (number, to) in (1..).zip([1_250, 500, 0, 1_900, 37]) {
            let to = Duration::from_millis(to);
            let (at, samples) = after(&mut decoder, number, to, 1_000);
            let wanted = decoder.shape().frames(to);
            assert!(
                at.abs_diff(wanted) <= near.unsigned_abs(),
                "{name}: {at} for {wanted}"
            );
            let (lag, error) = off(&samples[..2_000], at, rate);
            assert!(
                lag.abs() <= near && error < unlike,
                "{name} at {to:?}: {lag} frames, {error}"
            );
        }
    }
}

/// A cache may clear the file while it plays, and put another at its name.
#[test]
fn it_is_read_by_the_file_that_was_opened_and_never_by_its_name_again() {
    let (bytes, _) = wav(44_100, 88_200);
    let there = written("cleared.wav", &bytes);
    let mut decoder = Decoder::at(&there).unwrap();
    after(&mut decoder, 1, Duration::from_millis(500), 1_000);
    std::fs::remove_file(&*there).unwrap();
    for another in [None, Some("another")] {
        if let Some(another) = another {
            std::fs::write(&*there, another).unwrap();
        }
        for (number, to) in [(2, 1_250), (3, 0)] {
            let to = Duration::from_millis(to);
            let (at, samples) = after(&mut decoder, number, to, 1_000);
            assert_eq!(at, decoder.shape().frames(to));
            let (lag, error) = off(&samples[..2_000], at, 44_100);
            assert!(lag == 0 && error < 0.001, "{lag} frames, {error}");
        }
        assert_eq!(rest(&mut decoder).unwrap().1, Some(88_200));
    }
}

#[test]
fn past_the_end_there_is_only_the_end_and_the_way_back_is_open() {
    for (name, ..) in FILES {
        let mut decoder = open(name);
        decoder.seek(1, Duration::from_hours(3)).unwrap();
        assert!(rest(&mut decoder).unwrap().0.is_empty(), "{name}");
        let (at, _) = after(&mut decoder, 2, Duration::from_secs(1), 100);
        let wanted = u64::from(decoder.shape().rate());
        assert!(at.abs_diff(wanted) < 100, "{name}: {at}");
    }
}

#[test]
fn what_is_not_played_is_named() {
    for (name, fault) in [
        ("sweep.m4a", Fault::AAC),
        ("sweep.aac", Fault::AAC),
        ("alac.m4a", Fault::Codec(Some("ALAC"))),
        ("silent.webm", Fault::NoSound),
    ] {
        assert_eq!(Decoder::at(&file(name)).unwrap_err(), fault, "{name}");
    }
    let text = written(
        "text",
        &b"No sound at all, and nothing like it. ".repeat(500),
    );
    assert_eq!(Decoder::at(&text).unwrap_err(), Fault::UnknownKind);
}

/// Where what describes the sound comes first, as in a file that is made to play as it is fetched. MP3 has the same name there.
#[test]
fn an_mp4_says_by_its_beginning_that_aac_is_in_it() {
    let led = |name: &str| {
        let whole = std::fs::read(file(name)).unwrap();
        let at = whole.windows(4).position(|it| it == b"moov").unwrap() - 4;
        assert!(
            !native_sound::is_aac_in(&whole[..at]),
            "{name}: not reached"
        );
        [&whole[..28], &whole[at..], &whole[28..at]].concat()
    };
    let aac = led("sweep.m4a");
    assert!(native_sound::is_aac_in(&aac));
    assert!(native_sound::is_aac_in(&aac[..1200]));
    for cut in 0..500 {
        assert!(!native_sound::is_aac_in(&aac[..cut]), "{cut}");
    }
    for other in ["alac.m4a", "sweep.mp4"] {
        assert!(!native_sound::is_aac_in(&led(other)), "{other}");
    }
    let mut mp3 = aac;
    let at = mp3.windows(4).position(|it| it == b"esds").unwrap();
    let told = mp3[at..].iter().position(|it| *it == 0x40).unwrap();
    mp3[at + told] = 0x6B;
    assert!(!native_sound::is_aac_in(&mp3));
}

#[test]
fn the_sound_of_a_film_plays_and_its_picture_is_told_of() {
    let mut film = Decoder::at(&file("film.webm")).unwrap();
    assert!(film.has_picture());
    assert_eq!(film.codec(), "Opus");
    assert!(!rest(&mut film).unwrap().0.is_empty());
}

#[test]
fn six_channels_are_mixed_to_two_that_are_no_louder_than_one_may_be() {
    let mut bytes = crate::support::wav_head(48_000, 6, 12 * 100);
    // Front left and right, the middle, the deep one, and the two behind.
    for sample in [16_384_i16, 0, 0, i16::MAX, 0, 16_384].repeat(100) {
        bytes.extend(sample.to_le_bytes());
    }
    let mut decoder = Decoder::at(&written("six.wav", &bytes)).unwrap();
    assert_eq!(decoder.shape().channels(), 2);
    let (pieces, _) = rest(&mut decoder).unwrap();
    // One whole, and half the power of each of the middle and of the one behind it: 2.414 parts.
    let most = 1.0 + 2.0 * std::f32::consts::FRAC_1_SQRT_2;
    let wanted = [0.5 / most, 0.5 * std::f32::consts::FRAC_1_SQRT_2 / most];
    for frame in pieces[0].samples.chunks(2) {
        assert!(
            (frame[0] - wanted[0]).abs() < 1e-4 && (frame[1] - wanted[1]).abs() < 1e-4,
            "{frame:?}"
        );
    }
}

#[test]
fn a_descriptor_is_read_from_the_beginning_wherever_it_stands_and_is_moved() {
    use std::io::{Seek, SeekFrom};
    let mut opened = std::fs::File::open(file("sweep.flac")).unwrap();
    opened.seek(SeekFrom::Start(777)).unwrap();
    let mut decoder = Decoder::open(opened.try_clone().unwrap()).unwrap();
    assert_eq!(rest(&mut decoder).unwrap().1, Some(88_200));
    #[cfg(unix)]
    assert_eq!(opened.stream_position().unwrap(), 777, "it is left there");
    // Somebody else moves it before each piece.
    let mut decoder = Decoder::open(opened.try_clone().unwrap()).unwrap();
    let mut alone = Decoder::at(&file("sweep.flac")).unwrap();
    loop {
        opened.seek(SeekFrom::Start(5)).unwrap();
        let read = decoder.read().unwrap();
        assert_eq!(read, alone.read().unwrap());
        if matches!(read, Read::End { .. }) {
            break;
        }
    }
}
