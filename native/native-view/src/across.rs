//! How far to the side a person has moved what is wider than its view, and the bar beneath it.

use crate::list::{BAR, GLIDE, LINE, Look, STEP, divide};
use crate::{Lines, List, Ui};
use native_interaction::{Stroke, Turn};
use native_surface::{Point, Rect};
use std::hash::Hash;

/// How low a view may be to give some of itself to the bar.
const LEAST: f32 = 8.0 * BAR;

/// Moves what a [`List`] shows to the side, where that is wider than the view: by the wheel with Shift, a touchpad, a finger,
/// the bar and the arrows.
///
/// It owns how far that is, and derives how far it can go from how wide its owner says that all is. The list owns the way
/// down: each takes its own part of what the person does, so a finger moves both at once. It counts from the middle, where
/// what is narrower than the view stands.
#[derive(Clone, Debug, Default)]
pub struct Across {
    /// How far to the right of the middle of everything the middle of the view is.
    aside: f64,
    /// How much wider everything is than the view.
    over: f64,
    /// How far into the bar's handle the pointer holds it.
    held: Option<f32>,
    /// Where a finger that scrolls was.
    finger: Option<Point>,
    /// How far the wheel has still to take it.
    glide: f64,
}

impl Across {
    /// How far to the right of the middle of everything the middle of the view is.
    pub fn aside(&self) -> f64 {
        self.aside
    }

    /// Divides the place of a list into what is the list's and the strip of the bar beneath, which is there only while
    /// everything is wider than the view. A view that is very low keeps all of itself.
    pub fn divide(&self, rect: Rect) -> (Rect, Rect) {
        let is_there = self.over > 0.0 && rect.height() >= LEAST;
        let split = rect.bottom - if is_there { BAR } else { 0.0 };
        let list = Rect {
            bottom: split,
            ..rect
        };
        (list, Rect { top: split, ..rect })
    }

    /// Takes in by how much everything is wider than the view now, and how many times as wide it is as it was: what was in the
    /// window this far to the right of the view's middle stays there, as far as there is anything beside it.
    pub fn resize(&mut self, over: f64, by: f64, at: f64) {
        self.over = over.max(0.0);
        self.go((self.aside + at) * by - at);
    }

    /// Follows what the person does to the side in a list's place, and says for the next frame how far it can go.
    pub fn follow<I, K, T>(&mut self, ui: &mut Ui<'_, I>, list: &List<K, T>, rect: Rect)
    where
        I: Clone + PartialEq + Hash,
        K: Clone + PartialEq + Hash,
        T: Lines,
    {
        let (view, strip) = self.divide(rect);
        // A finger on the other bar is that one's.
        let (view, _) = divide(view);
        let Some(strokes) = ui.strokes(list.name, rect) else {
            (self.held, self.finger, self.glide) = (None, None, 0.0);
            return;
        };
        for stroke in strokes {
            match stroke {
                Stroke::Across(wheel) => {
                    self.go(self.aside - f64::from(wheel.points));
                    self.glide -= f64::from(wheel.lines) * LINE;
                }
                Stroke::Turn(Turn::Across(count)) => {
                    self.glide = 0.0;
                    self.go(self.aside + STEP * count);
                }
                Stroke::Down { at, scrolls } => {
                    if strip.contains(at) {
                        let (handle, _) = self.handle(strip);
                        // A press beside the handle brings it there.
                        let into = at.x - handle.left;
                        let is_on = (0.0..=handle.width()).contains(&into);
                        self.held = Some(if is_on { into } else { handle.width() / 2.0 });
                        self.drag_bar(strip, at);
                    } else if scrolls && view.contains(at) {
                        self.finger = Some(at);
                    }
                }
                Stroke::Moved { at, .. } => {
                    self.drag_bar(strip, at);
                    if let Some(finger) = &mut self.finger {
                        let from = std::mem::replace(finger, at);
                        self.go(self.aside + f64::from(from.x - at.x));
                    }
                }
                Stroke::Up => (self.held, self.finger) = (None, None),
                Stroke::Wheel(_) | Stroke::Turn(_) | Stroke::Zoom { .. } => {}
            }
        }
        if self.glide != 0.0 {
            let left = GLIDE.0.powf(f64::from(ui.step()) / GLIDE.1);
            let part = if self.glide.abs() < 1.0 {
                self.glide
            } else {
                self.glide * (1.0 - left)
            };
            self.glide -= part;
            self.go(self.aside + part);
            ui.backend.wake();
        }
        let half = self.over / 2.0;
        if self.over > 0.0 {
            ui.show_beside(list.name, (half + self.aside, half - self.aside));
        }
        if strip.height() > 0.0 {
            // The wheel turns the list there too.
            list.turn_over(ui, strip);
        }
    }

    /// Paints the bar, where there is one, in the place of its list.
    pub fn paint<I: Clone + PartialEq + Hash>(
        &self,
        ui: &mut Ui<'_, I>,
        list: &'static str,
        (rect, look): (Rect, &Look),
    ) {
        let (_, strip) = self.divide(rect);
        if strip.height() > 0.0 {
            let is_hot = self.held.is_some() || ui.hovers(list, strip);
            let color = if is_hot { look.bar.1 } else { look.bar.0 };
            ui.backend.fill(self.handle(strip).0, 4.0, color);
        }
    }

    fn go(&mut self, aside: f64) {
        let half = self.over / 2.0;
        self.aside = aside.clamp(-half, half);
    }

    fn drag_bar(&mut self, strip: Rect, at: Point) {
        if let Some(held) = self.held {
            let (_, travel) = self.handle(strip);
            let along = (at.x - held - bar_in(strip).left) / travel.max(1.0);
            self.go(self.over * f64::from(along - 0.5));
        }
    }

    /// Where the bar's handle is, and how far it can go.
    fn handle(&self, strip: Rect) -> (Rect, f32) {
        let track = bar_in(strip);
        let room = track.width();
        let share = f64::from(room) / (self.over + f64::from(room));
        let size = (room * share as f32).clamp(28.0_f32.min(room), room);
        let travel = room - size;
        let along = (self.aside / self.over.max(1.0)) as f32 + 0.5;
        let left = track.left + travel * along;
        let handle = Rect::sized(Point::new(left, track.top), size, track.height());
        (handle, travel)
    }
}

/// The strip but for the corner that is the other bar's, and the space around.
fn bar_in(strip: Rect) -> Rect {
    let strip = Rect {
        right: (strip.right - BAR).max(strip.left + 1.0),
        ..strip
    };
    strip.inset(4.0, 2.0)
}
