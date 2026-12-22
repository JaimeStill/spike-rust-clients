//! The line above a message: who it is from, or which step it is, and how that stands.

use crate::Theme;
use native_markdown::{Title, Tone};
use native_toolkit::{Backend, Color, Job, Laid, Point, Rect, Style};
use std::time::Duration;

/// What stands before a title that folds, open or folded, as a tree's row has it.
const OPEN: &str = "\u{2304} ";
const FOLDED: &str = "\u{203a} ";
/// Where the mark of what is under way stands: letters that show nothing, as wide as it needs.
const ROOM: &str = "\u{2002} ";
/// How much of an em that mark is wide.
const DOT: f32 = 0.55;
/// How faint it gets.
const FAINT: f32 = 0.3;
/// How often it is drawn again, in seconds: a slow change needs no more.
const EACH: f64 = 0.1;

/// The title as text.
pub fn job(theme: &Theme, title: &Title, is_open: bool, width: f32) -> Job {
    let quiet = Style {
        family: theme.font.code.clone(),
        ..theme.notes()
    };
    let mut job = Job {
        text: String::new(),
        styles: Vec::new(),
        width,
    };
    if title.folds {
        job.push(if is_open { OPEN } else { FOLDED }, quiet.clone());
    }
    for (index, (tone, words)) in title.pieces.iter().enumerate() {
        if index > 0 {
            job.push(" ", quiet.clone());
        }
        let color = match tone {
            Tone::Name | Tone::Busy => theme.muted,
            Tone::Code => theme.success.ink,
            Tone::Quiet => theme.faint,
            Tone::Cut => theme.warning.ink,
            Tone::Failed => theme.danger.ink,
        };
        let style = Style {
            color,
            ..quiet.clone()
        };
        if *tone == Tone::Busy {
            job.push(ROOM, style.clone());
        }
        let style = if *tone == Tone::Name {
            style.weighing(theme.strong)
        } else {
            style
        };
        job.push(words, style);
    }
    job
}

/// Paints a title. What is under way has a mark that comes and goes, and asks for the frames it needs.
pub fn paint(
    backend: &mut dyn Backend,
    theme: &Theme,
    title: &Title,
    laid: &Laid,
    (at, time): (Point, f64),
) {
    backend.text(at, laid, None);
    if title.pieces.iter().all(|(tone, _)| *tone != Tone::Busy) {
        return;
    }
    // The last, since a name before it is whatever the service sent.
    let Some(from) = laid.job.text.rfind(ROOM) else {
        return;
    };
    let line = laid.lines().iter().find(|line| {
        let ends = (line.stops.first(), line.stops.last());
        matches!(ends, (Some(first), Some(last)) if first.0 <= from && from < last.0)
    });
    let Some((line, left)) = line.and_then(|line| {
        let stop = line.stops.iter().find(|stop| stop.0 == from)?;
        Some((line, stop.1))
    }) else {
        return;
    };
    let size = (theme.size.s * DOT).round();
    let middle = (line.top + line.bottom) / 2.0;
    let corner = at.moved(left, middle - size / 2.0);
    let color = pulse(theme, time);
    backend.fill(Rect::sized(corner, size, size), size / 2.0, color);
    if theme.duration.cycle > 0.0 {
        backend.wake_after(Duration::from_secs_f64(EACH));
    }
}

/// The accent as the mark of what is under way has it at a time: it fades and comes back once a cycle.
pub fn pulse(theme: &Theme, time: f64) -> Color {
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
