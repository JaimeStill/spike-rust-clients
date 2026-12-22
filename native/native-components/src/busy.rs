//! The mark of what is under way: a dot in the accent that fades and comes back, as the web client's `.status` has it.

use crate::Theme;
use native_toolkit::{Backend, Color, Point, Rect};
use std::time::Duration;

/// How much of a small letter's size the dot is wide.
const DOT: f32 = 0.55;
/// How faint it gets.
const FAINT: f32 = 0.3;
/// How often it is drawn again, in seconds: a change this slow needs no more.
const EACH: f64 = 0.1;

/// Paints the mark, its left edge's middle at a place, asks for the frames it needs, and returns how wide it is. It
/// names nothing to an accessibility tool: the words beside it say what is under way.
pub fn busy(backend: &mut dyn Backend, theme: &Theme, at: Point, time: f64) -> f32 {
    let size = (theme.size.s * DOT).round();
    let dot = Rect::sized(at.moved(0.0, -size / 2.0), size, size);
    backend.fill(dot, size / 2.0, pulse(theme, time));
    if theme.duration.cycle > 0.0 {
        backend.wake_after(Duration::from_secs_f64(EACH));
    }
    size
}

/// The accent as the mark has it at a time: once a cycle it fades and comes back.
fn pulse(theme: &Theme, time: f64) -> Color {
    let cycle = f64::from(theme.duration.cycle);
    if cycle <= 0.0 {
        return theme.accent.solid;
    }
    let turn = (time / cycle).fract() * std::f64::consts::TAU;
    let share = 0.5 + 0.5 * turn.cos();
    theme
        .accent
        .solid
        .faded(FAINT + (1.0 - FAINT) * share as f32)
}
