//! What a person sees and hears of real files.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_video::{Matrix, Picture, Sound, State, Trouble, Turn};

use crate::files::{of, open, read, step};
use crate::support::{Nowhere, Room, ms};

/// One picture's time.
const EACH: u64 = 40;

fn below(seed: &mut u64, most: u64) -> u64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    (*seed >> 33) % most
}

fn plays(name: &str) {
    let room = Room::default();
    let mut bench = open(name, room.clone()).unwrap();
    let first = bench.begins();
    assert_eq!(
        (&first.picture, &first.sound),
        (&Picture::Plays, &Sound::Plays)
    );
    assert_eq!((first.state, first.place), (State::Paused, ms(0)));
    let length = first.length.unwrap();
    assert!(length.abs_diff(ms(2_000)) < ms(60), "{length:?}");
    let frame = first.frame.unwrap();
    assert_eq!(
        (frame.size, frame.shown(), step(&frame)),
        ((160, 90), (160, 90), 0)
    );

    bench.video.play();
    let looks = bench.ends();
    let mut seen = Vec::new();
    for now in &looks {
        let frame = now.frame.as_ref().unwrap();
        assert!(frame.at <= now.place, "{:?} at {:?}", frame.at, now.place);
        // What is shown is what the file has at the place that is told of it.
        let place = ms(step(frame) * EACH);
        assert!(
            frame.at.abs_diff(place) < ms(EACH / 2),
            "{:?} is {place:?}",
            frame.at
        );
        seen.push(step(frame));
    }
    assert!(seen.is_sorted());
    seen.dedup();
    assert!(seen.len() > 25, "{} of 50 were seen", seen.len());
    assert_eq!(seen.last(), Some(&49));
    let end = looks.last().unwrap().place;
    assert!(end.abs_diff(ms(2_000)) < ms(60), "{end:?}");

    // A tone of 440 Hz goes through nothing twice in each of its waves.
    let heard: Vec<f32> = room.heard().chunks(2).map(|it| it[0]).collect();
    let middle = &heard[24_000..72_000];
    let turns = middle
        .windows(2)
        .filter(|it| (it[0] < 0.0) != (it[1] < 0.0))
        .count();
    assert!(turns.abs_diff(880) < 5, "{turns}");
}

#[test]
fn h264_with_aac_in_mp4_plays() {
    plays("steps.mp4");
}

#[test]
fn vp9_with_opus_in_webm_plays() {
    plays("steps.webm");
}

#[test]
fn mpeg4_with_mp3_in_matroska_plays() {
    plays("steps.mkv");
}

/// Many seeks, forth and back, some before the last was done; each ends at the picture that lies there.
fn seeks(name: &str) {
    let mut bench = open(name, Nowhere).unwrap();
    bench.begins();
    let mut seed = 7;
    for _ in 0..25 {
        for _ in 0..below(&mut seed, 3) {
            bench.video.seek(ms(below(&mut seed, 2_000)));
        }
        // In the middle of a picture, so that a file's rounded places don't matter.
        let number = below(&mut seed, 49);
        let to = ms(number * EACH + EACH / 2);
        bench.video.seek(to);
        let is_it = |now: &native_video::Now| {
            now.place == to && now.frame.as_ref().is_some_and(|it| step(it) == number)
        };
        bench.until("the picture of the place", is_it);
        std::thread::sleep(ms(10));
        assert!(is_it(&bench.video.now()), "it stays");
    }
}

#[test]
fn a_seek_shows_the_picture_of_its_place() {
    seeks("steps.mp4");
    seeks("steps.webm");
    seeks("steps.mkv");
}

#[test]
fn a_seek_while_it_plays_goes_on_from_there_with_its_sound() {
    let room = Room::default();
    let mut bench = open("steps.mp4", room.clone()).unwrap();
    bench.video.play();
    bench.until("it plays", |now| now.place > ms(200));
    bench.video.seek(ms(1_500));
    let looks = bench.ends();
    let last = looks.last().unwrap();
    assert_eq!(step(last.frame.as_ref().unwrap()), 49);
    let heard = room.heard().len() / 96;
    assert!((600..1_300).contains(&heard), "{heard} ms were heard");
}

#[test]
fn a_file_without_sound_plays_by_the_systems_clock() {
    let mut bench = open("silent.mp4", Nowhere).unwrap();
    assert_eq!(bench.begins().sound, Sound::None);
    let begin = std::time::Instant::now();
    bench.video.play();
    let last = bench.ends().pop().unwrap();
    assert!(begin.elapsed() >= ms(1_950));
    assert_eq!((step(&last.frame.unwrap()), last.place), (49, ms(2_000)));
}

#[test]
fn a_picture_comes_with_its_turn_its_shape_and_its_colours() {
    let first = |name| {
        let mut bench = open(name, Nowhere).unwrap();
        bench.begins().frame.unwrap()
    };
    let plain = first("silent.mp4");
    assert_eq!(plain.turn, Turn::default());
    // Of a small one that names none.
    assert_eq!(
        (plain.colours.matrix, plain.colours.is_full),
        (Matrix::Bt601, false)
    );

    let turned = first("turned.mp4");
    let back = Turn {
        quarters: 3,
        is_mirrored: false,
    };
    assert_eq!(
        (turned.turn, turned.size, turned.shown()),
        (back, (160, 90), (90, 160))
    );

    let old = first("old.mp4");
    assert_eq!(
        (old.size, old.pixel, old.shown()),
        ((64, 48), (4, 3), (85, 48))
    );
    assert_eq!(
        (old.colours.matrix, old.colours.is_full),
        (Matrix::Bt601, true)
    );

    let hdr = first("hdr.mp4");
    assert_eq!(
        (hdr.colours.matrix, hdr.colours.is_hdr),
        (Matrix::Bt2020, true)
    );
    assert!(!plain.colours.is_hdr && !old.colours.is_hdr);

    // Its rows are longer in memory than they are wide, and its colours lie otherwise in the file.
    let odd = first("odd.webm");
    let [light, blue, red] = odd.planes();
    assert_eq!(
        (light.len(), blue.len(), red.len()),
        (98 * 51, 49 * 26, 49 * 26)
    );
    for (plane, is) in [(light, 81), (blue, 90), (red, 240)] {
        assert!(
            plane.iter().all(|it| it.abs_diff(is) < 6),
            "{:?} isn't {is}",
            &plane[..8]
        );
    }
}

/// The file with a codec that nobody has: its name is changed where the file says it.
fn unknown(name: &str, codec: &[u8; 4]) -> Vec<u8> {
    without(read(name), codec)
}

fn without(mut bytes: Vec<u8>, codec: &[u8; 4]) -> Vec<u8> {
    // The first may be among the names of what it is made for.
    let at = bytes.windows(4).rposition(|it| it == codec).unwrap();
    bytes[at..at + 4].copy_from_slice(b"zzzz");
    bytes
}

#[test]
fn what_has_no_decoder_is_named_and_the_other_half_plays() {
    let mut bench = of(&unknown("steps.mp4", b"mp4a"), Nowhere).unwrap();
    let now = bench.begins();
    assert_eq!(now.picture, Picture::Plays);
    assert!(
        matches!(&now.sound, Sound::NoDecoder(it) if it.kind.contains("zzzz")),
        "{:?}",
        now.sound
    );

    let room = Room::default();
    let mut bench = of(&unknown("steps.mp4", b"avc1"), room.clone()).unwrap();
    bench.video.play();
    let last = bench.ends().pop().unwrap();
    assert!(
        matches!(&last.picture, Picture::NoDecoder(it) if it.kind.contains("zzzz")),
        "{:?}",
        last.picture
    );
    assert!(room.heard().len() > 180_000);

    // Of two the picture's is named, whichever was found missing first.
    let neither = without(unknown("steps.mp4", b"mp4a"), b"avc1");
    let refused = of(&neither, Nowhere).err();
    assert!(
        matches!(&refused, Some(Trouble::NoDecoder(it)) if it.kind.starts_with("video/")),
        "{refused:?}"
    );

    let refused = of(&unknown("silent.mp4", b"avc1"), Nowhere).err();
    assert!(
        matches!(&refused, Some(Trouble::NoDecoder(it)) if it.kind.contains("zzzz")),
        "{refused:?}"
    );
}

#[test]
fn what_is_no_video_is_refused() {
    let text = b"Dear all,\nthe film is in the other folder.\n".repeat(40);
    assert_eq!(of(&text, Nowhere).err(), Some(Trouble::UnknownKind));
    let empty = of(b"", Nowhere).err();
    assert!(
        matches!(empty, Some(Trouble::UnknownKind | Trouble::Damaged)),
        "{empty:?}"
    );
}

/// Plays the end of a file whose bytes were changed: it is refused, fails, or ends, and always one of them.
fn damaged(times: u64) {
    let mut seed = 3;
    let mut opened = 0;
    for _ in 0..times {
        for name in ["steps.mp4", "steps.webm", "steps.mkv"] {
            let mut bytes = read(name);
            let length = bytes.len() as u64;
            if below(&mut seed, 4) == 0 {
                bytes.truncate(usize::try_from(below(&mut seed, length)).unwrap());
            }
            for _ in 0..below(&mut seed, 12) {
                // Half of them at the head, where the facts are.
                let most = [600, bytes.len() as u64][usize::from(below(&mut seed, 2) == 0)];
                let at = usize::try_from(below(&mut seed, most)).unwrap();
                if let Some(byte) = bytes.get_mut(at) {
                    *byte = u8::try_from(below(&mut seed, 256)).unwrap();
                }
            }
            let Ok(mut bench) = of(&bytes, Nowhere) else {
                continue;
            };
            opened += 1;
            bench.video.seek(ms(1_800));
            bench.video.play();
            // A place that lies far off is no fault, so the longest is stopped and not waited for.
            let begin = std::time::Instant::now();
            bench.until("an end", |now| {
                matches!(now.state, State::Ended | State::Failed(_)) || begin.elapsed() > ms(1_500)
            });
        }
    }
    println!("{opened} of {} opened", times * 3);
    assert!(opened > 0);
}

#[test]
fn files_with_changed_bytes_end_nothing() {
    damaged(6);
}

mod stress {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    #[test]
    fn many_files_with_changed_bytes_end_nothing() {
        damaged(100);
    }

    /// GStreamer's threads may be at work as a file ends in an error, and wait for ever for one that takes the pipeline down.
    /// On a busy computer 3 to 6 starts of 100 end so, and half of them waited: so there is one at once for each processor, and four at
    /// least. No more than 24, as many as were tried.
    #[test]
    fn a_file_that_fails_as_it_is_sought_in_is_told_at_once() {
        let mut bytes = read("steps.mp4");
        for (at, byte) in [(19_505, 1), (27_586, 0x6C), (33_820, 5)] {
            bytes[at] = byte;
        }
        let failed = AtomicU32::new(0);
        let at_once = std::thread::available_parallelism().map_or(4, |it| it.get().clamp(4, 24));
        std::thread::scope(|threads| {
            for _ in 0..at_once {
                threads.spawn(|| {
                    for _ in 0..200 {
                        let mut bench = of(&bytes, Nowhere).unwrap();
                        bench.video.seek(ms(1_800));
                        bench.video.play();
                        let begin = std::time::Instant::now();
                        let looks = bench.until("a picture or a failure", |now| {
                            matches!(now.state, State::Ended | State::Failed(_))
                                || now.frame.as_ref().is_some_and(|it| it.at >= ms(1_800))
                        });
                        let took = begin.elapsed();
                        let State::Failed(why) = &looks.last().unwrap().state else {
                            continue;
                        };
                        assert_eq!(why, &Trouble::Damaged, "after {took:?}");
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        println!("{failed:?} of {} failed", at_once * 200);
        assert!(failed.into_inner() > 0, "none was as this looks for");
    }
}
