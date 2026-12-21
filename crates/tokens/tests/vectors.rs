//! Known values of WCAG 2's contrast and of OKLab, which a wrong channel weight or a wrong
//! matrix would miss; greys alone can't see a channel's weight, so pure hues are among them.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_tokens::Color;

fn hex(text: &str) -> Color {
    Color::parse_hex(text).unwrap()
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[test]
fn white_on_black_is_21() {
    assert!((Color::WHITE.contrast(Color::BLACK) - 21.0).abs() < 1e-9);
}

#[test]
fn grey_767676_on_white_is_4_54() {
    assert_eq!(round2(hex("#767676").contrast(Color::WHITE)), 4.54);
}

#[test]
fn pure_red_on_white_is_4_00() {
    assert_eq!(round2(hex("#ff0000").contrast(Color::WHITE)), 4.0);
}

#[test]
fn pure_blue_on_black_is_2_44() {
    assert_eq!(round2(hex("#0000ff").contrast(Color::BLACK)), 2.44);
}

#[test]
fn oklab_of_srgb_red_is_0_628_0_225_0_126() {
    let lab = hex("#ff0000").oklab();
    for (got, want) in lab.iter().zip([0.628, 0.225, 0.126]) {
        assert!((got - want).abs() < 5e-4, "{lab:?}");
    }
}

#[test]
fn contrast_does_not_depend_on_order() {
    let (a, b) = (hex("#123456"), hex("#fe640b"));
    assert_eq!(a.contrast(b), b.contrast(a));
}

#[test]
fn a_color_is_written_as_it_was_read() {
    for text in ["#123456", "#fe640b", "#ffffff", "#000000"] {
        assert_eq!(hex(text).to_string(), text);
    }
    assert_eq!(hex("#FE640B").to_string(), "#fe640b");
}

#[test]
fn only_six_hex_digits_after_a_hash_are_a_color() {
    for text in [
        "", "#", "fe640b", "#fe640", "#fe640b0", "#gg0000", "#+e640b", "#fé640b",
    ] {
        assert_eq!(Color::parse_hex(text), None, "{text:?}");
    }
}
