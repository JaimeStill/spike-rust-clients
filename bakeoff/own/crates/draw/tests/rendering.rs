//! What any drawing backend must do with a recorded scene.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use imaging::Painter;
use kurbo::{Affine, Rect};
use own_draw::{DrawError, RgbaImage, Scene, render};
use peniko::Color;

const RED: Color = Color::from_rgb8(200, 30, 40);
const BLUE: Color = Color::from_rgb8(20, 60, 220);

/// Draws in 40 by 20 pixels, or `None` on a machine without a graphics adapter.
fn draw(paint: impl FnOnce(&mut Painter<'_, Scene>)) -> Option<RgbaImage> {
    let mut scene = Scene::new();
    paint(&mut Painter::new(&mut scene));
    match render(&scene, 40, 20) {
        Ok(image) => Some(image),
        Err(DrawError::NoAdapter(why)) => {
            eprintln!("skipped, no adapter: {why}");
            None
        }
        Err(fault) => panic!("{fault}"),
    }
}

fn pixel(image: &RgbaImage, x: usize, y: usize) -> [u8; 4] {
    let start = (y * image.width as usize + x) * 4;
    image.data[start..start + 4].try_into().unwrap()
}

#[track_caller]
fn assert_near(actual: [u8; 4], color: Color) {
    let expected = color.to_rgba8().to_u8_array();
    let near = actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2);
    assert!(near, "{actual:?} is not {expected:?}");
}

#[test]
fn a_fill_covers_its_rectangle_and_nothing_else() {
    let Some(image) = draw(|painter| painter.fill_rect(Rect::new(10.0, 5.0, 30.0, 15.0), RED))
    else {
        return;
    };
    assert_eq!((image.width, image.height), (40, 20));
    assert_near(pixel(&image, 20, 10), RED);
    assert_near(pixel(&image, 10, 5), RED);
    assert_eq!(pixel(&image, 9, 10)[3], 0);
    assert_eq!(pixel(&image, 20, 15)[3], 0);
}

#[test]
fn a_later_draw_covers_an_earlier_one() {
    let Some(image) = draw(|painter| {
        painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 20.0), RED);
        painter.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), BLUE);
    }) else {
        return;
    };
    assert_near(pixel(&image, 5, 5), BLUE);
    assert_near(pixel(&image, 30, 5), RED);
}

#[test]
fn a_clip_holds_until_it_is_taken_off() {
    let Some(image) = draw(|painter| {
        painter.push_fill_clip(Rect::new(0.0, 0.0, 10.0, 20.0));
        painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 10.0), RED);
        painter.pop_clip();
        painter.fill_rect(Rect::new(0.0, 10.0, 40.0, 20.0), BLUE);
    }) else {
        return;
    };
    assert_near(pixel(&image, 5, 5), RED);
    assert_eq!(pixel(&image, 20, 5)[3], 0);
    assert_near(pixel(&image, 35, 15), BLUE);
}

#[test]
fn a_transform_moves_and_scales_a_draw() {
    let Some(image) = draw(|painter| {
        painter
            .fill(Rect::new(0.0, 0.0, 5.0, 5.0), RED)
            .transform(Affine::translate((20.0, 0.0)) * Affine::scale(2.0))
            .draw();
    }) else {
        return;
    };
    assert_near(pixel(&image, 29, 9), RED);
    assert_eq!(pixel(&image, 19, 5)[3], 0);
    assert_eq!(pixel(&image, 31, 5)[3], 0);
}

#[test]
fn half_transparent_paint_mixes_with_what_is_under_it() {
    let Some(image) = draw(|painter| {
        painter.fill_rect(Rect::new(0.0, 0.0, 40.0, 20.0), Color::WHITE);
        painter.fill_rect(
            Rect::new(0.0, 0.0, 40.0, 20.0),
            Color::from_rgba8(0, 0, 0, 128),
        );
    }) else {
        return;
    };
    assert_near(pixel(&image, 20, 10), Color::from_rgb8(127, 127, 127));
}
