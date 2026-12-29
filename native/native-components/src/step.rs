//! The mark of a step of something that goes on in steps, with the line that leads from it to the next. It names nothing to
//! an accessibility tool: the words beside it say how the step stands.

use crate::glyph::octicons;
use crate::{Scale, Theme, glyph};
use native_surface::{Color, Point, Rect};
use native_view::Ui;
use std::hash::Hash;

/// How much of the mark its sign is wide.
const SIGN: f32 = 0.7;
/// How much of it the dot is wide.
const DOT: f32 = 0.35;

/// How a step stands. Each has a sign of its own, so that none is told by its color alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepMark {
    /// It hasn't begun: its number.
    Waiting(usize),
    /// It goes on: a dot. It holds still, since a step can take long and a window that moves never rests.
    Active,
    /// It is done: a check.
    Done,
    /// It failed: a cross.
    Failed,
    /// Somebody had it stopped: a cross in a ring, without the color of what failed.
    Stopped,
    /// Nobody can say how it stands: a question mark. It isn't one that waits, whose number says that it is still to come.
    Unknown,
    /// It came only so far: a dash, as of a box that is checked in part.
    Partly,
}

impl StepMark {
    /// Its color, where a step has begun.
    fn scale(self, theme: &Theme) -> Option<&Scale> {
        match self {
            Self::Waiting(_) | Self::Stopped | Self::Unknown | Self::Partly => None,
            Self::Active => Some(&theme.accent),
            Self::Done => Some(&theme.success),
            Self::Failed => Some(&theme.danger),
        }
    }

    /// The ink of the words that say how the step stands, in the mark's own color.
    pub fn ink(self, theme: &Theme) -> Color {
        self.scale(theme).map_or(theme.muted, |scale| scale.ink)
    }
}

/// How wide and high the mark is: as high as the line of the step's name, which stands beside it.
pub fn step_size(theme: &Theme) -> f32 {
    theme.reading(theme.ink).line.round()
}

/// Paints the mark with its top left corner at a place, and the line from it down to `next`, the top of the next step's.
pub fn step<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    at: Point,
    (mark, next): (StepMark, Option<f32>),
) {
    let size = step_size(theme);
    let place = Rect::sized(Point::new(at.x.round(), at.y.round()), size, size);
    let (middle, round, thick) = (place.center(), size / 2.0, theme.width.thick);
    if let Some(next) = next {
        let gap = theme.space.xs3;
        let left = (middle.x - thick / 2.0).round();
        let line = Rect::new(left, place.bottom + gap, left + thick, next - gap);
        if line.height() > 0.0 {
            ui.backend.fill(line, thick / 2.0, theme.outline);
        }
    }
    let sign = (size * SIGN).round();
    let corner = middle.moved(-sign / 2.0, -sign / 2.0);
    let scale = mark.scale(theme);
    match (mark, scale) {
        (StepMark::Waiting(number), _) => ring(ui, theme, place, &number.to_string()),
        (StepMark::Unknown, _) => ring(ui, theme, place, "?"),
        (StepMark::Partly, _) => ring(ui, theme, place, "\u{2013}"),
        (StepMark::Stopped, _) => {
            ui.backend.edge(place, round, thick, theme.outline);
            glyph(ui.backend, octicons::X, corner, sign, theme.muted);
        }
        (StepMark::Active, Some(scale)) => {
            ui.backend.edge(place, round, thick, scale.stroke);
            let half = (size * DOT / 2.0).round();
            let dot = Rect::sized(middle.moved(-half, -half), half * 2.0, half * 2.0);
            ui.backend.fill(dot, half, scale.solid);
        }
        (_, Some(scale)) => {
            let icon = match mark {
                StepMark::Failed => octicons::X,
                _ => octicons::CHECK,
            };
            ui.backend.fill(place, round, scale.solid);
            glyph(ui.backend, icon, corner, sign, scale.on);
        }
        (_, None) => {}
    }
}

/// A sign in letters, in a ring without a color of its own.
fn ring<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, place: Rect, sign: &str) {
    let round = place.height() / 2.0;
    ui.backend
        .edge(place, round, theme.width.thick, theme.outline);
    let mut style = theme.small(theme.muted);
    style.size = theme.size.xs;
    let words = ui.words(sign, style);
    let at = place
        .center()
        .moved(-words.width / 2.0, -words.height / 2.0);
    ui.backend.text(at, &words, None);
}
