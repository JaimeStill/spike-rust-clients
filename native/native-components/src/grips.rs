//! What a finger selects text with: a handle at each end of the selection, and a menu that copies it.
//!
//! Whatever shows text that can be selected declares them while a finger made the selection, shows them at
//! its ends, and takes the handles' drags. The toolkit gives a finger that stays still as a press that
//! selects a word.

use crate::{Kind, Theme, button};
use native_interface::aria::Role;
use native_interface::{Control, Stop};
use native_surface::{Point, Rect};
use native_view::{Page, Ui};
use std::hash::Hash;

/// A part of them, to name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grip {
    /// The handle at the start of the selection.
    Start,
    /// The one at its end.
    End,
    /// The menu's Copy.
    Copy,
}

/// How wide a handle is drawn, and how wide a finger can miss it by, in em: layout, not a token.
const HANDLE: (f32, f32) = (22.0 / 15.0, 48.0 / 15.0);

/// Declares them. `copy` is what the menu's Copy does.
pub fn declare_grips<'a, I: Clone + PartialEq + Hash + 'a, C: Clone + 'a>(
    page: &mut Page<'a, I, C>,
    name: fn(Grip) -> I,
    copy: C,
) {
    for (grip, label) in [
        (Grip::Start, "Selection start"),
        (Grip::End, "Selection end"),
    ] {
        page.add(name(grip), Control::inert(label, Role::Button));
    }
    // A tap on it leaves the focus where it was, as it's gone once it has copied, and the focus would
    // otherwise go on to the next control and bring that into view.
    let copy = Control {
        stop: Stop::Never,
        ..Control::new("Copy", native_interface::Kind::Button(copy))
    };
    page.add(name(Grip::Copy), copy);
}

/// Shows them at the ends of a selection: each end is the line of text it stands on, from its top to its
/// bottom, at the gap between letters. An end out of `clip` has no handle.
pub fn show_grips<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: fn(Grip) -> I,
    clip: Rect,
    ends: [Option<(Point, f32)>; 2],
) {
    let (drawn, reach) = (theme.em(HANDLE.0), theme.em(HANDLE.1));
    let mut top = None;
    for (grip, end) in [(Grip::Start, ends[0]), (Grip::End, ends[1])] {
        let Some((at, height)) = end.filter(|(at, _)| clip.contains(*at)) else {
            continue;
        };
        let below = Point::new(at.x, at.y + height);
        top = top.or(Some(at));
        let handle = Rect::sized(below.moved(-drawn / 2.0, 0.0), drawn, drawn);
        let touched = Rect::sized(below.moved(-reach / 2.0, 0.0), reach, reach);
        ui.place_handle(&name(grip), touched.cut(&clip));
        ui.backend.fill(handle, drawn / 2.0, theme.primary.solid);
        ui.backend.fill(
            Rect::new(at.x - 1.0, at.y, at.x + 1.0, below.y),
            0.0,
            theme.primary.solid,
        );
    }
    let Some(top) = top else {
        return;
    };
    let gap = theme.space.xs2;
    button(
        ui,
        theme,
        Kind::Plain,
        &name(Grip::Copy),
        |width, height| {
            let x = (top.x - width / 2.0).clamp(clip.left, (clip.right - width).max(clip.left));
            // Above the selection, or below its handles where there is no room.
            let y = top.y - height - gap;
            let y = if y < clip.top { top.y + reach + gap } else { y };
            Point::new(x, y)
        },
    );
}
