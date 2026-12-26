//! A value between two ends as a track with a thumb on it, which a person drags, or moves by the keys of a slider.

use crate::{Theme, glyph_button_size, ring};
use native_interface::Kind;
use native_surface::{Point, Rect};
use native_view::{Track, Ui};
use std::hash::Hash;

/// How thick the track is, in em.
const TRACK: f32 = 0.375;
/// How high a slider is at the least, for a finger.
const LEAST: f32 = 24.0;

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
    let thick = theme.em(TRACK).round();
    let top = (thumb.y - thick / 2.0).round();
    let line = Rect::new(rect.left, top, rect.right, top + thick);
    let (ground, edge) = match (is_usable, is_under) {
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
    if is_usable {
        let full = if rests {
            theme.muted
        } else {
            theme.primary.solid
        };
        let before = Rect {
            right: thumb.x,
            ..line
        };
        ui.backend.fill(before, round, full);
        if held.is_some() {
            let reach = half + theme.space.xs3;
            ui.backend.fill(disc(reach), reach, theme.primary.tint);
        }
        ui.backend.fill(disc(half), half, full);
    } else {
        ui.backend.fill(disc(half), half, ground);
        ui.backend.edge(disc(half), half, thin, edge);
    }
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
}
