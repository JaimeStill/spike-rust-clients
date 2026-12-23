//! What comes out of a picture's bytes, and of bytes that are none, or lie, or stop short.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::cell::Cell;
use std::io::Cursor;
use std::time::{Duration, Instant};

use image::codecs::jpeg::JpegEncoder;
use image::{GrayImage, ImageFormat, Luma, Rgba, RgbaImage};
use native_picture::{Error, KEPT, Picture, read, read_while};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// A picture whose left half is red and right half blue.
fn halves(wide: u32, high: u32) -> RgbaImage {
    RgbaImage::from_fn(wide, high, |x, _| {
        Rgba(if x < wide / 2 { RED } else { BLUE })
    })
}

fn written(picture: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    if format == ImageFormat::Jpeg {
        let whole = image::DynamicImage::from(picture.clone()).into_rgb8();
        JpegEncoder::new_with_quality(&mut bytes, 95)
            .encode_image(&whole)
            .unwrap();
    } else {
        picture.write_to(&mut bytes, format).unwrap();
    }
    bytes.into_inner()
}

const ALL: [ImageFormat; 4] = [
    ImageFormat::Png,
    ImageFormat::Jpeg,
    ImageFormat::Gif,
    ImageFormat::WebP,
];

fn at(picture: &Picture, x: u32, y: u32) -> [u8; 4] {
    let largest = &picture.levels()[0];
    let from = 4 * (y * largest.size().0 + x) as usize;
    largest.pixels()[from..from + 4].try_into().unwrap()
}

fn is_near(one: [u8; 4], other: [u8; 4]) -> bool {
    one.iter().zip(other).all(|(a, b)| a.abs_diff(b) < 12)
}

#[test]
fn each_format_gives_its_pixels() {
    for format in ALL {
        let picture = read(&written(&halves(40, 20), format)).unwrap();
        assert_eq!(picture.size(), (40, 20), "{format:?}");
        assert!(is_near(at(&picture, 2, 10), RED), "{format:?}");
        assert!(is_near(at(&picture, 37, 10), BLUE), "{format:?}");
    }
    let clear = RgbaImage::from_pixel(3, 3, Rgba([10, 200, 30, 128]));
    let clear = read(&written(&clear, ImageFormat::Png)).unwrap();
    assert_eq!(
        at(&clear, 1, 1),
        [5, 100, 15, 128],
        "each color multiplied by the opacity"
    );
}

/// A JPEG that a camera held on its side: its Exif, in the APP1 segment after the start, says to turn it a quarter.
#[test]
fn a_photo_is_turned_as_the_camera_was_held() {
    let plain = written(&halves(40, 20), ImageFormat::Jpeg);
    let mut exif = b"Exif\0\0MM\0*\0\0\0\x08\0\x01".to_vec();
    // The tag 0x0112, one short, of the value 6: a quarter turn with the clock.
    exif.extend(b"\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
    let long = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
    let mut held = plain[..2].to_vec();
    held.extend([0xff, 0xe1]);
    held.extend(long);
    held.extend(exif);
    held.extend(&plain[2..]);
    let picture = read(&held).unwrap();
    assert_eq!(picture.size(), (20, 40));
    assert!(is_near(at(&picture, 10, 2), RED) && is_near(at(&picture, 10, 37), BLUE));
}

/// The head of a PNG that says it is this large, with next to nothing behind it.
fn boast(wide: u32, high: u32) -> Vec<u8> {
    let mut png = written(&halves(1, 1), ImageFormat::Png);
    png[16..20].copy_from_slice(&wide.to_be_bytes());
    png[20..24].copy_from_slice(&high.to_be_bytes());
    let crc = crc(&png[12..29]);
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    png
}

/// PNG's checksum.
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |mut crc, byte| {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
        crc
    })
}

#[test]
fn one_that_says_it_is_huge_is_refused_by_its_head() {
    assert_eq!(
        read(&boast(60_000, 60_000)),
        Err(Error::TooLarge(60_000, 60_000))
    );
    // The width and height of a JPEG are in its frame's head, after the marker C0 and its length.
    let mut jpeg = written(&halves(16, 16), ImageFormat::Jpeg);
    let frame = jpeg.windows(2).position(|it| it == [0xff, 0xc0]).unwrap();
    jpeg[frame + 5..frame + 9].copy_from_slice(&[0xff; 4]);
    assert_eq!(read(&jpeg), Err(Error::TooLarge(65_535, 65_535)));
}

#[test]
fn a_larger_one_than_is_kept_is_made_smaller_and_keeps_its_shape() {
    let picture = read(&written(&halves(6000, 4000), ImageFormat::Png)).unwrap();
    assert_eq!(picture.size(), (6000, 4000), "it says what it was");
    let (wide, high) = picture.levels()[0].size();
    assert!(u64::from(wide) * u64::from(high) <= KEPT);
    assert!(wide > 4800 && (wide as f32 / high as f32 - 1.5).abs() < 0.001);
    assert!(is_near(at(&picture, wide - 2, high - 2), BLUE));
}

/// One that is all length can't become smaller on its short side.
#[test]
fn one_a_pixel_wide_is_kept_within_the_same_room() {
    let high = 17_000_000;
    let flat = GrayImage::from_pixel(1, high, Luma([90]));
    let mut bytes = Cursor::new(Vec::new());
    flat.write_to(&mut bytes, ImageFormat::Png).unwrap();
    let picture = read(bytes.get_ref()).unwrap();
    assert_eq!(picture.size(), (1, high));
    assert_eq!(picture.levels()[0].size(), (1, KEPT as u32));
    assert_eq!(at(&picture, 0, 0), [90, 90, 90, 255]);
}

/// Nobody can stop a decoder but by what it reads, so each is stopped partway through its bytes.
#[test]
fn one_that_is_not_wanted_any_more_ends_before_it_is_read_through() {
    let mut seed = 7_u32;
    let noise = RgbaImage::from_fn(800, 600, |_, _| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        Rgba([(seed >> 24) as u8, (seed >> 16) as u8, 90, 255])
    });
    let few = RgbaImage::from_fn(900, 900, |x, y| {
        let shade = (noise.get_pixel(x % 800, y % 600).0[0] >> 5) << 5;
        Rgba([shade, 0, 0, 255])
    });
    for format in ALL {
        let bytes = written(
            if format == ImageFormat::Gif {
                &few
            } else {
                &noise
            },
            format,
        );
        let asked = |most: usize| {
            let times = Cell::new(0);
            let ended = read_while(&bytes, || {
                times.set(times.get() + 1);
                times.get() <= most
            });
            (times.get(), ended)
        };
        let (all, ended) = asked(usize::MAX);
        assert_eq!(ended, read(&bytes), "{format:?}");
        assert!(all > 5, "{format:?} is asked for {all} times");
        for most in [0, all / 4, all / 2, all - 1] {
            let (times, ended) = asked(most);
            assert_eq!(
                ended,
                Err(Error::Unwanted),
                "{format:?} after {most} of {all}"
            );
            // A decoder may try again a few times before it gives up.
            assert!(times <= most + 64, "{format:?}: {times} after {most}");
        }
    }
}

/// Every other pixel is white and the rest black, so that a painter which passed over some would show one or the other.
#[test]
fn it_comes_at_half_its_size_and_so_on_with_no_pixel_passed_over() {
    let checks = RgbaImage::from_fn(700, 300, |x, y| {
        Rgba(if (x + y) % 2 == 0 {
            [255; 4]
        } else {
            [0, 0, 0, 255]
        })
    });
    let picture = read(&written(&checks, ImageFormat::Png)).unwrap();
    let sizes: Vec<_> = picture.levels().iter().map(|it| it.size()).collect();
    assert_eq!(sizes, [(700, 300), (350, 150), (175, 75)]);
    for smaller in &picture.levels()[1..] {
        let grey = |it: &[u8]| it[0].abs_diff(127) < 3 && it[3] == 255;
        assert!(smaller.pixels().chunks(4).all(grey));
    }
}

/// Whatever is cut off or changed in a picture, there is an answer, and soon.
#[test]
fn bytes_that_are_damaged_never_end_the_program() {
    assert_eq!(read(b""), Err(Error::Unknown));
    assert_eq!(
        read(b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
        Err(Error::Unknown)
    );
    let began = Instant::now();
    let mut seed = 7_u64;
    let mut next = move |most: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % most
    };
    let mut failed = 0;
    for format in ALL {
        let whole = written(&halves(33, 17), format);
        for cut in 0..whole.len().min(300) {
            failed += usize::from(read(&whole[..cut]).is_err());
        }
        for _ in 0..500 {
            let mut other = whole.clone();
            for _ in 0..=next(4) {
                let index = next(other.len());
                other[index] = next(256) as u8;
            }
            failed += usize::from(read(&other).is_err());
        }
    }
    assert!(failed > 400, "{failed}");
    assert!(began.elapsed() < Duration::from_secs(60));
}
