//! How loud a sound is, as a row of bars: a [`Wave`] that passes a line in the middle of its place, or all of a recording at
//! once, still, over which the line moves. The track of a [slider](crate::shaped_slider) is drawn of the same bars.
//!
//! It knows no sound. What it shows it asks a [`Loudness`] for, by the place in the sound alone, so the picture is the same
//! whenever the place is.

use crate::Theme;
use native_surface::{Color, Point, Rect};
use native_view::Ui;
use std::hash::Hash;
use std::time::Duration;

/// How loud a sound is in so many stretches side by side: the first from this place on, each this long, in seconds. Each is
/// from 0, which is silence, to 1, and `None` where that isn't known.
pub type Loudness<'a> = &'a dyn Fn(f64, f64, usize) -> Vec<Option<f32>>;

/// How long a bar of the moving wave stands for, in seconds.
const EACH: f64 = 0.035;
/// How far its bars are from each other, in em, and in a place narrower than so many.
const APART: f32 = 0.4;
const NARROW: (f32, f32) = (30.0, 0.333);
/// How much of that a bar takes.
const THICK: f32 = 0.6;
/// How high the loudest bar is: as a share of the place, and in em at the most.
const HIGH: (f32, f32) = (0.72, 20.0);
/// How much of the color is left at the sides.
const FAINTEST: f32 = 0.35;

/// A sound that is seen.
#[derive(Clone, Copy)]
pub struct Wave<'a> {
    /// The place that is heard, in seconds.
    pub at: f64,
    /// How long it is, where that is known.
    pub length: Option<f64>,
    /// Whether it plays, so that the place moves on by itself.
    pub plays: bool,
    /// Whether nothing is to move but the line, for whoever wants less motion.
    pub is_still: bool,
    /// How loud it is.
    pub loudness: Loudness<'a>,
}

/// Shows it. While it plays and can be seen it asks for the frame that shows it further on, and for none otherwise.
pub fn wave<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    wave: &Wave<'_>,
    place: Rect,
) {
    if !ui.shows(place) {
        return;
    }
    let apart = if place.width() < theme.em(NARROW.0) {
        NARROW.1
    } else {
        APART
    };
    let apart = theme.em(apart);
    let high = (place.height() * HIGH.0).min(theme.em(HIGH.1));
    let line = ui.within(place, |ui| {
        if wave.is_still {
            let way = place.inset(apart, (place.height() - high) / 2.0);
            let length = wave.length.unwrap_or_default();
            bars(
                ui,
                theme,
                wave.loudness,
                (length, wave.at),
                (way, apart),
                theme.outline,
            );
            let share = if length > 0.0 { wave.at / length } else { 0.0 };
            way.left + way.width() * share.clamp(0.0, 1.0) as f32
        } else {
            passing(ui, theme, wave, place, (apart, high));
            place.center().x
        }
    });
    // Over the highest bar, so that the line is seen in the loudest sound too.
    let (half, over) = (theme.width.thick / 2.0, theme.space.xs2);
    let middle = place.center().y;
    let reach = high / 2.0 + over;
    let line = Rect::new(line - half, middle - reach, line + half, middle + reach);
    ui.backend.fill(line, half, theme.ink);
    if wave.plays {
        if wave.is_still {
            let way = f64::from(place.width() * ui.scale()).max(1.0);
            let pixel = wave.length.unwrap_or_default() / way;
            let next = pixel.clamp(crate::player::FRAME, 1.0);
            ui.backend.wake_after(Duration::from_secs_f64(next));
        } else {
            ui.backend.wake();
        }
    }
}

/// Shows the bars around the place that is heard, which is in the middle.
fn passing<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    wave: &Wave<'_>,
    place: Rect,
    (apart, high): (f32, f32),
) {
    let middle = place.center();
    let half = place.width() / 2.0;
    let around = f64::from(half / apart) * EACH;
    // Each bar stands for one stretch of the sound for good, so none changes as it passes.
    let first = ((wave.at - around) / EACH).floor().max(0.0);
    let last = (wave.at + around) / EACH;
    let last = wave.length.map_or(last, |length| last.min(length / EACH));
    let count = (last.ceil() - first).max(0.0) as usize;
    let heights = (wave.loudness)(first * EACH, EACH, count);
    let left_of = |bar: usize| {
        let from = (first + bar as f64) * EACH - wave.at;
        middle.x + (from / EACH) as f32 * apart
    };
    let mut unknown: Option<f32> = None;
    for (bar, height) in heights.iter().enumerate() {
        let left = left_of(bar);
        let Some(height) = height else {
            unknown.get_or_insert(left);
            continue;
        };
        if let Some(from) = unknown.take() {
            flat(ui, theme, (from, left), middle.y);
        }
        let near = 1.0 - ((left - middle.x).abs() / half).min(1.0);
        let color = if left + apart <= middle.x {
            theme.primary.solid
        } else {
            theme.outline
        };
        let color = color.faded(FAINTEST + (1.0 - FAINTEST) * near);
        let left = left + apart * (1.0 - THICK) / 2.0;
        bar_at(ui, (left, middle.y), (apart * THICK, high), *height, color);
    }
    if let Some(from) = unknown {
        flat(ui, theme, (from, left_of(count)), middle.y);
    }
}

/// Shows all of a sound from side to side of a place, in bars about so far apart: what lies before `at` as heard, and the rest
/// in `coming`. The length and `at` are in seconds.
pub(crate) fn bars<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    loudness: Loudness<'_>,
    (length, at): (f64, f64),
    (place, apart): (Rect, f32),
    coming: Color,
) {
    // They stand still, so each has whole pixels of the display: else some look wider than others.
    let scale = ui.scale();
    let snapped = |length: f32| (length * scale).round() / scale;
    let apart = snapped(apart).max(2.0 / scale);
    let wide = snapped(apart * THICK).max(1.0 / scale);
    let count = (place.width() / apart).floor().max(1.0);
    let from = snapped(place.left + (place.width() - count * apart) / 2.0);
    let each = length / f64::from(count);
    let heights = loudness(0.0, each, count as usize);
    let middle = place.center().y;
    let mut unknown: Option<f32> = None;
    for (bar, height) in heights.iter().enumerate() {
        let left = from + bar as f32 * apart;
        let Some(height) = height else {
            unknown.get_or_insert(left);
            continue;
        };
        if let Some(from) = unknown.take() {
            flat(ui, theme, (from, left), middle);
        }
        let color = if (bar as f64 + 0.5) * each < at {
            theme.primary.solid
        } else {
            coming
        };
        bar_at(ui, (left, middle), (wide, place.height()), *height, color);
    }
    if let Some(from) = unknown {
        flat(ui, theme, (from, place.right), middle);
    }
}

/// A line where nothing is known yet, which is no silence: that is a row of dots.
fn flat<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (from, to): (f32, f32),
    middle: f32,
) {
    let half = theme.width.thin / 2.0;
    let line = Rect::new(from, middle - half, to, middle + half);
    ui.backend.fill(line, 0.0, theme.outline);
}

/// One bar around the middle: a dot for silence, and for the loudest as high as there is room.
fn bar_at<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    (left, middle): (f32, f32),
    (wide, high): (f32, f32),
    height: f32,
    color: Color,
) {
    // The root, the same for every sound: speech that was recorded low is seen as well as music, and what stands stays as more
    // of the sound is read.
    let high = (height.clamp(0.0, 1.0).sqrt() * high).max(wide);
    let corner = Point::new(left, middle - high / 2.0);
    ui.backend
        .fill(Rect::sized(corner, wide, high), wide / 2.0, color);
}
