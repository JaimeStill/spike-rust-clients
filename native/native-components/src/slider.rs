//! A value between two ends as a track with a thumb on it, which a person drags, or moves by the keys of a slider.

use crate::wave::{Loudness, bars};
use crate::{Theme, glyph_button_size, ring};
use native_interface::Kind;
use native_surface::{Color, Point, Rect};
use native_view::{Track, Ui};
use std::hash::Hash;

/// How thick the track is, in em.
const TRACK: f32 = 0.375;
/// How high a slider is at the least, for a finger.
const LEAST: f32 = 24.0;
/// How far the bars are from each other on a track that has the shape of a sound, in em; how much of the slider's height the
/// loudest takes; and how wide the thumb is there, and the gap at each side of it: both wider than a bar and what is between two,
/// so that it stands out by its form where all the bars are high.
const APART: f32 = 0.25;
const HIGH: f32 = 0.9;
const THUMB: f32 = 0.45;
const GAP: f32 = 0.25;

/// How high a slider is: as high as a glyph's button, which it stands beside.
pub fn slider_height<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme) -> f32 {
    glyph_button_size(ui, theme, None).1.max(LEAST)
}

/// Shows a slider of the page in a place of [`slider_height`], as wide as asked. While a person drags it, its thumb is where
/// they have it, whatever the page says. One that `rests` is set for later, as how loud it is while there is no sound.
pub fn slider<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, rests): (Rect, bool),
) {
    show(ui, theme, id, (rect, rests), None);
}

/// Shows one whose values are the seconds of a sound, from 0 on: its track is as high at each place as the sound is loud there.
/// Its thumb is narrower, for that to be seen beside it, and as high as the slider. Beside it a gap shows the ground that the slider
/// stands on.
pub fn shaped_slider<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    rect: Rect,
    shape: (Loudness<'_>, Color),
) {
    show(ui, theme, id, (rect, false), Some(shape));
}

fn show<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, rests): (Rect, bool),
    shape: Option<(Loudness<'_>, Color)>,
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let Kind::Slider(slider) = &control.kind else {
        return;
    };
    let half = theme.size.m / 2.0;
    let track = Track {
        ends: (rect.left + half, (rect.right - half).max(rect.left + half)),
        reach: half,
    };
    ui.place_slider(id, rect, track);
    let held = ui.slid(id);
    let is_usable = control.refused.is_none();
    let is_under = is_usable && (held.is_some() || ui.pointer_on(id).is_some());
    let thumb = Point::new(
        track.at(slider.share(held.unwrap_or(slider.now))),
        rect.center().y,
    );
    let look = Look {
        is_usable,
        is_under,
        is_held: held.is_some(),
        rests,
    };
    match shape {
        Some(shape) => {
            let end = slider.ends.1;
            let at = held.unwrap_or(slider.now);
            let way = Rect::new(track.ends.0, rect.top, track.ends.1, rect.bottom);
            shaped(ui, theme, look, (way, thumb.x), (end, at), shape);
        }
        None => plain(ui, theme, look, (rect, thumb)),
    }
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
}

/// How a slider stands.
#[derive(Clone, Copy)]
struct Look {
    is_usable: bool,
    is_under: bool,
    is_held: bool,
    rests: bool,
}

/// A track that is the same all along, with a disc on it.
fn plain<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    look: Look,
    (rect, thumb): (Rect, Point),
) {
    let half = theme.size.m / 2.0;
    let thick = theme.em(TRACK).round();
    let top = (thumb.y - thick / 2.0).round();
    let line = Rect::new(rect.left, top, rect.right, top + thick);
    let (ground, edge) = match (look.is_usable, look.is_under) {
        (false, _) => (theme.bg.base, theme.outline),
        (true, true) => (theme.bg.hover, theme.primary.stroke),
        (true, false) => (theme.bg.control, theme.outline),
    };
    let (round, thin) = (thick / 2.0, theme.width.thin);
    ui.backend.fill(line, round, ground);
    ui.backend.edge(line, round, thin, edge);
    let disc = |reach: f32| {
        let corner = thumb.moved(-reach, -reach);
        Rect::sized(corner, 2.0 * reach, 2.0 * reach)
    };
    if look.is_usable {
        let full = if look.rests {
            theme.muted
        } else {
            theme.primary.solid
        };
        let before = Rect {
            right: thumb.x,
            ..line
        };
        ui.backend.fill(before, round, full);
        if look.is_held {
            let reach = half + theme.space.xs3;
            ui.backend.fill(disc(reach), reach, theme.primary.tint);
        }
        ui.backend.fill(disc(half), half, full);
    } else {
        ui.backend.fill(disc(half), half, ground);
        ui.backend.edge(disc(half), half, thin, edge);
    }
}

/// A track of a sound's bars, from side to side of `way`, with an upright thumb on it.
fn shaped<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    look: Look,
    (way, thumb): (Rect, f32),
    (length, at): (f64, f64),
    (loudness, ground): (Loudness<'_>, Color),
) {
    let coming = if look.is_under {
        theme.muted
    } else {
        theme.outline
    };
    let place = way.inset(0.0, way.height() * (1.0 - HIGH) / 2.0);
    // One that can't be used has nothing heard.
    let at = if look.is_usable { at } else { 0.0 };
    bars(
        ui,
        theme,
        loudness,
        (length, at),
        (place, theme.em(APART)),
        coming,
    );
    let half = theme.em(THUMB) / 2.0;
    let upright = |more: f32| {
        let (left, right) = (thumb - half - more, thumb + half + more);
        Rect::new(left, way.top, right, way.bottom)
    };
    // It stands apart from the bars on both sides, so that where the sound is isn't told by a color alone.
    let around = if look.is_held {
        theme.primary.tint
    } else {
        ground
    };
    ui.backend.fill(upright(theme.em(GAP)), 0.0, around);
    let full = if look.is_usable {
        theme.primary.solid
    } else {
        theme.outline
    };
    ui.backend.fill(upright(0.0), half, full);
}
