//! How the hint of a control looks, and where it stands. Which one shows, and when, is not decided here.

use super::ui::Ui;
use native_surface::{Color, Laid, Point, Rect};
use std::hash::Hash;
use std::rc::Rc;

/// What a hint says, and how it looks.
#[derive(Clone, Debug)]
pub struct Hint {
    /// Its words, laid out.
    pub words: Rc<Laid>,
    /// What it stands on.
    pub ground: Color,
    /// The space at each side of its words, and above and below them.
    pub pad: (f32, f32),
    /// How far it stands from its control.
    pub gap: f32,
    /// Whether it waits until a person has rested on its control for half a second, as a control's name does. What a
    /// person has to see before they use the control doesn't wait, such as where a link leads.
    pub waits: bool,
}

impl Hint {
    /// Paints it for a control that stands here, over all that was shown.
    pub(crate) fn paint<I: Clone + PartialEq + Hash>(
        &self,
        id: &I,
        around: Rect,
        ui: &mut Ui<'_, I>,
    ) {
        let (across, down) = self.pad;
        let words = &self.words;
        let (wide, high) = (words.width + 2.0 * across, words.height + 2.0 * down);
        let at = stand(ui, id, around, self.gap, (wide, high));
        ui.backend
            .fill(Rect::sized(at, wide, high), 0.0, self.ground);
        ui.backend.text(at.moved(across, down), words, None);
    }
}

/// Where a hint stands: below its control, above it, or at its right or left, the first place that the window has the
/// height for and that covers no other control. Where each covers one, the one that covers least. Where the window
/// holds none, its start shows whatever it covers: a link's address starts with its host.
fn stand<I: Clone + PartialEq + Hash>(
    ui: &Ui<'_, I>,
    id: &I,
    around: Rect,
    gap: f32,
    (wide, high): (f32, f32),
) -> Point {
    let window = ui.window();
    let most = (window.right - wide).max(window.left);
    let held = |x: f32| x.clamp(window.left, most).round();
    // Under its control's middle, or from one of its sides.
    let middle = held(around.center().x - wide / 2.0);
    let along = [middle, held(around.left), held(around.right - wide)];
    let down = around.center().y - high / 2.0;
    let above = around.top - gap - high;
    let below = along.map(|x| Point::new(x, around.bottom + gap));
    let over = along.map(|x| Point::new(x, above));
    // Beside it, only where that is in the window.
    let sides = [around.right + gap, around.left - gap - wide];
    let sides = sides
        .into_iter()
        .filter(|x| *x >= window.left && x + wide <= window.right);
    let sides = sides.map(|x| Point::new(x, down));
    let mut best: Option<(f32, Point)> = None;
    for at in below.into_iter().chain(over).chain(sides) {
        let at = Point::new(at.x.round(), at.y.round());
        let place = Rect::sized(at, wide, high);
        let covers = ui.covers(id, place);
        let is_held = place.top >= window.top && place.bottom <= window.bottom;
        if is_held && best.is_none_or(|(least, _)| covers < least) {
            best = Some((covers, at));
        }
    }
    let otherwise = Point::new(middle, above.max(window.top).round());
    best.map_or(otherwise, |(_, at)| at)
}
