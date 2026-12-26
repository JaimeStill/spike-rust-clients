//! The line above a message: who it is from, or which step it is, and how that stands.

use crate::{Theme, busy};
use native_markdown::{Title, Tone};
use native_surface::{Backend, Job, Laid, Point, Style, TextAlign};

/// What stands before a title that folds, open or folded, as a tree's row has it.
const OPEN: &str = "\u{2304} ";
const FOLDED: &str = "\u{203a} ";
/// Where the mark of what is under way stands: letters that show nothing, as wide as it needs.
const ROOM: &str = "\u{2002} ";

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
        align: TextAlign::Start,
    };
    if title.folds {
        job.push(if is_open { OPEN } else { FOLDED }, quiet.clone());
    }
    for (index, (tone, words)) in title.pieces.iter().enumerate() {
        if index > 0 {
            job.push(" ", quiet.clone());
        }
        let color = match tone {
            Tone::Name | Tone::Busy | Tone::Quiet => theme.muted,
            Tone::Code => theme.success.ink,
            Tone::Urgent => theme.accent.ink,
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
    let middle = at.moved(left, (line.top + line.bottom) / 2.0);
    busy(backend, theme, middle, time);
}
