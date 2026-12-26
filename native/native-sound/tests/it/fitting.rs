//! That sound of one rate is the same sound at another: measured as a tone and what is beside it, since no test has ears.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_sound::{Fit, Shape};

/// A tone of so many hertz at a half, through [`Fit`], in pieces of uneven lengths.
fn fitted(hertz: f64, from: u32, to: u32, frames: u32) -> Vec<f32> {
    let mut fit = Fit::new(Shape::new(from, 1).unwrap(), to).unwrap();
    #[expect(clippy::cast_possible_truncation, reason = "it is less than one")]
    let tone: Vec<f32> = (0..frames)
        .map(|frame| {
            (0.5 * (std::f64::consts::TAU * hertz * f64::from(frame) / f64::from(from)).sin())
                as f32
        })
        .collect();
    let mut out = Vec::new();
    let mut rest = tone.as_slice();
    for length in [1, 7, 1_000, 13, 512].into_iter().cycle() {
        let (piece, after) = rest.split_at(length.min(rest.len()));
        fit.push(piece, &mut out);
        rest = after;
        if rest.is_empty() {
            break;
        }
    }
    fit.finish(&mut out);
    out
}

/// How loud the tone is that came out, where 1 is as it went in, and how far below it all else lies, in decibels, its
/// place in time counted.
fn measured(out: &[f32], hertz: f64, to: u32) -> (f64, f64) {
    let (mut along, mut error, mut whole) = (0.0, 0.0, 0.0);
    let middle = out.len() / 5..out.len() * 4 / 5;
    let tone = |frame: usize| {
        let frame = f64::from(u32::try_from(frame).unwrap());
        0.5 * (std::f64::consts::TAU * hertz * frame / f64::from(to)).sin()
    };
    for frame in middle.clone() {
        along += tone(frame) * f64::from(out[frame]);
        whole += tone(frame).powi(2);
    }
    let gain = along / whole;
    for frame in middle {
        error += (f64::from(out[frame]) - gain * tone(frame)).powi(2);
    }
    (gain, 10.0 * (error / whole).log10())
}

#[test]
fn a_tone_comes_out_as_itself_and_what_is_beside_it_is_far_below_hearing() {
    for (from, to) in [
        (44_100, 48_000),
        (48_000, 44_100),
        (8_000, 48_000),
        (44_100, 96_000),
        (192_000, 48_000),
        (11_025, 44_101),
    ] {
        for share in [0.01, 0.1, 0.4, 0.8] {
            let hertz = f64::from(from.min(to)) / 2.0 * share;
            let out = fitted(hertz, from, to, from / 2);
            let (gain, beside) = measured(&out, hertz, to);
            println!("{hertz:.0} Hz, {from} to {to}: {gain:.5}, {beside:.0} dB");
            assert!(
                (gain - 1.0).abs() < 0.001 && beside < -90.0,
                "{hertz} Hz, {from} to {to}: {gain}, {beside} dB"
            );
        }
    }
}

#[test]
fn a_tone_that_the_lower_rate_cannot_hold_is_silent_and_not_another_tone() {
    let out = fitted(30_000.0, 96_000, 44_100, 48_000);
    let loudest = out[5_000..15_000]
        .iter()
        .fold(0.0_f32, |most, x| most.max(x.abs()));
    assert!(loudest < 0.5 * 1e-4, "{loudest}");
}

#[test]
fn as_much_time_comes_out_as_went_in_whatever_the_pieces() {
    for (from, to) in [
        (44_100, 48_000),
        (48_000, 44_100),
        (1_000, 384_000),
        (384_000, 1_000),
    ] {
        let out = fitted(100.0, from, to, from);
        assert!(
            out.len().abs_diff(usize::try_from(to).unwrap()) <= 1,
            "{from} to {to}: {}",
            out.len()
        );
    }
    assert!(Fit::new(Shape::new(44_100, 2).unwrap(), 0).is_none());
}

#[test]
fn two_channels_stay_apart_and_nothing_is_left_after_a_reset() {
    let mut fit = Fit::new(Shape::new(44_100, 2).unwrap(), 48_000).unwrap();
    let mut out = Vec::new();
    fit.push(&[0.5, 0.0].repeat(2_000), &mut out);
    assert!(
        out.chunks(2)
            .skip(100)
            .all(|frame| (frame[0] - 0.5).abs() < 1e-3 && frame[1] == 0.0)
    );
    fit.reset();
    out.clear();
    fit.push(&[0.0, 0.0].repeat(2_000), &mut out);
    assert!(out.iter().all(|&sample| sample == 0.0));
}
