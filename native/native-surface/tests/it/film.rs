//! A video's picture in red, green and blue, against numbers that others give.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::Arc;

use native_surface::{Colors, Film, Picture, Turn};

const BT601: (f32, f32) = (0.299, 0.114);
const BT709: (f32, f32) = (0.2126, 0.0722);
const BT2020: (f32, f32) = (0.2627, 0.0593);

fn film(size: (u32, u32), turn: Turn, colors: Colors, pixels: Vec<u8>) -> Film {
    Film {
        size,
        turn,
        colors,
        pixels: Arc::new(pixels),
    }
}

fn colors((red, blue): (f32, f32), is_full: bool) -> Colors {
    Colors { red, blue, is_full }
}

/// What a color is as it is sent: the numbers of ITU-R BT.601, BT.709 and BT.2020 for the pure colors, as bars of a test
/// picture have them, and those of JPEG (JFIF) for the full range.
#[test]
fn each_standards_pure_colors_come_out_pure() {
    let [red, green, blue] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    for (weights, is_full, sent, shown) in [
        (BT601, false, [81, 90, 240], red),
        (BT601, false, [145, 54, 34], green),
        (BT601, false, [41, 240, 110], blue),
        (BT709, false, [63, 102, 240], red),
        (BT709, false, [173, 42, 26], green),
        (BT709, false, [32, 240, 118], blue),
        (BT2020, false, [74, 97, 240], red),
        (BT2020, false, [164, 47, 25], green),
        (BT2020, false, [29, 240, 119], blue),
        (BT601, true, [76, 85, 255], red),
        (BT601, true, [150, 44, 21], green),
        (BT601, true, [29, 255, 107], blue),
        (BT709, true, [54, 99, 255], red),
        (BT709, true, [182, 30, 12], green),
        (BT709, true, [18, 255, 116], blue),
        // White, black and the middle; and what lies outside the range is held to it.
        (BT709, false, [235, 128, 128], [255; 3]),
        (BT709, false, [16, 128, 128], [0; 3]),
        (BT709, false, [126, 128, 128], [128; 3]),
        (BT709, false, [255, 128, 128], [255; 3]),
        (BT709, false, [0, 128, 128], [0; 3]),
        (BT709, true, [235, 128, 128], [235; 3]),
        (BT709, true, [0, 128, 128], [0; 3]),
    ] {
        let film = film(
            (1, 1),
            Turn::default(),
            colors(weights, is_full),
            sent.to_vec(),
        );
        let level = film.level(film.shown());
        let came = &level.pixels;
        assert_eq!((came.len(), came[3]), (4, 255));
        // Each is sent in whole numbers, by which up to 3 of 255 are lost.
        for (own, expected) in came.iter().zip(shown) {
            assert!(
                own.abs_diff(expected) <= 3,
                "{sent:?} {weights:?} {is_full}: {came:?} for {shown:?}"
            );
        }
    }
}

/// The brightness of each pixel, as it is shown.
fn lights(turn: Turn) -> ((u32, u32), Vec<u8>) {
    // 1 2 3
    // 4 5 6
    let pixels = [&[1, 2, 3, 4, 5, 6][..], &[128; 4]].concat();
    let film = film((3, 2), turn, colors(BT709, true), pixels);
    let level = film.level(film.shown());
    assert_eq!(Picture::of_film(film).unwrap().size(), level.size);
    let first = level.pixels.chunks(4).map(|it| it[0]);
    (level.size, first.collect())
}

#[test]
fn a_picture_is_mirrored_and_then_turned_clockwise() {
    let turn = |quarters, is_mirrored| {
        lights(Turn {
            quarters,
            is_mirrored,
        })
    };
    assert_eq!(turn(0, false), ((3, 2), vec![1, 2, 3, 4, 5, 6]));
    assert_eq!(turn(1, false), ((2, 3), vec![4, 1, 5, 2, 6, 3]));
    assert_eq!(turn(2, false), ((3, 2), vec![6, 5, 4, 3, 2, 1]));
    assert_eq!(turn(3, false), ((2, 3), vec![3, 6, 2, 5, 1, 4]));
    assert_eq!(turn(0, true), ((3, 2), vec![3, 2, 1, 6, 5, 4]));
    assert_eq!(turn(1, true), ((2, 3), vec![6, 3, 5, 2, 4, 1]));
}

/// Of a side that is odd, the last color is one pixel's alone.
#[test]
fn each_pixel_takes_the_color_of_its_own_four() {
    let pixels = [&[128; 9][..], &[128, 255, 128, 128], &[128; 4]].concat();
    let film = film((3, 3), Turn::default(), colors(BT709, true), pixels);
    let level = film.level(film.shown());
    let blue: Vec<_> = level.pixels.chunks(4).map(|it| it[2] > 200).collect();
    let expected = [false, false, true, false, false, true, false, false, false];
    assert_eq!(blue, expected);
}

#[test]
fn one_without_all_its_bytes_is_no_picture() {
    let of = |size, bytes| {
        let colors = colors(BT709, false);
        Picture::of_film(film(size, Turn::default(), colors, vec![0; bytes]))
    };
    assert!(of((3, 3), 17).is_some());
    for (size, bytes) in [
        ((3, 3), 16),
        ((3, 3), 18),
        ((0, 3), 0),
        ((u32::MAX, u32::MAX), 17),
    ] {
        assert!(of(size, bytes).is_none(), "{size:?} {bytes}");
    }
}

#[test]
fn a_copy_is_the_same_picture_and_one_that_looks_alike_is_another() {
    let of = || {
        let film = film((1, 1), Turn::default(), colors(BT709, false), vec![1, 2, 3]);
        Picture::of_film(film).unwrap()
    };
    let one = of();
    assert_eq!(one.clone(), one);
    assert_ne!(of(), one);
    assert!(one.level(1.0, 4_096).is_none());
    // The same pixels, shown otherwise.
    let turn = Turn {
        quarters: 1,
        is_mirrored: false,
    };
    let turned = Film {
        turn,
        ..one.film().unwrap().clone()
    };
    assert_ne!(Picture::of_film(turned), Some(one));
}

/// Made smaller while it is made, and never larger. Each pixel is the one that lies in its middle.
#[test]
fn a_picture_is_no_larger_than_its_place() {
    // 8 by 4, each brighter than the one before.
    let light: Vec<u8> = (0..32).collect();
    let film = |quarters| {
        let turn = Turn {
            quarters,
            is_mirrored: false,
        };
        let pixels = [&light[..], &[128; 16]].concat();
        film((8, 4), turn, colors(BT709, true), pixels)
    };
    let of = |quarters, within| {
        let level = film(quarters).level(within);
        let first = level.pixels.chunks(4).map(|it| it[0]);
        (level.size, first.collect::<Vec<_>>())
    };
    assert_eq!(of(0, (4, 2)), ((4, 2), vec![9, 11, 13, 15, 25, 27, 29, 31]));
    assert_eq!(of(1, (2, 4)), ((2, 4), vec![25, 9, 27, 11, 29, 13, 31, 15]));
    assert_eq!(of(0, (8, 1)).1, [16, 17, 18, 19, 20, 21, 22, 23]);
    assert_eq!(of(0, (100, 100)), ((8, 4), light.clone()));
    assert_eq!(of(0, (0, 0)).0, (1, 1));
}
