//! The ways to the areas, where the layout has them: at the left of a wide window, one under the other, and at the bottom of a
//! narrow one, one beside the other. Each has its icon over its name, and the one that a person is in is marked as the chosen row
//! of a list is.

use super::{Id, Region, Screen};
use crate::Feed;
use crate::arrangement::Arrangement;
use mikoshi_state::area::Area;
use mikoshi_state::command::Command as Asked;
use mikoshi_state::focus::Part;
use native_components::glyph::{glyph, octicons};
use native_components::layout::Breadth;
use native_components::{Theme, ring};
use native_surface::{Backend, Job, Point, Rect, Segment};
use native_view::Ui;

/// How wide the strip is at the least, and how large an icon in it, in em: layout, not tokens.
const WIDE: f32 = 4.5;
const ICON: f32 = 1.25;

fn icon(area: Area) -> &'static [Segment] {
    match area {
        Area::Files => octicons::FOLDER,
        Area::Chats => octicons::CHATS,
    }
}

impl<F: Feed> Screen<F> {
    /// Which part stands where in this window.
    fn arrangement(&self) -> &'static Arrangement {
        let state = self.feed.state();
        let breadth = if state.is_wide() {
            Breadth::Wide
        } else {
            Breadth::Narrow
        };
        Arrangement::of(state.settings().layout, breadth)
    }

    /// Tells the state what the layout has, as that is chosen or the window has another width.
    pub(super) fn tell_of_areas(&mut self) {
        let has_areas = self.arrangement().has(Part::Areas);
        if self.feed.state().has_areas() != has_areas {
            let _ = self.feed.run(Asked::SetAreas(has_areas));
        }
    }

    /// How wide the ways to the areas are where they stand beside the rest, and else nothing.
    pub(super) fn beside_areas(&self, backend: &mut dyn Backend) -> f32 {
        let is_beside = self.arrangement().are_beside(Part::Areas, Part::View);
        if !is_beside || !self.feed.state().has_areas() {
            return 0.0;
        }
        let theme = &self.theme;
        let name = theme.small(theme.ink);
        let names = Area::ALL.map(|it| backend.lay(Job::new(it.name(), name.clone())).width);
        let widest = names.into_iter().fold(0.0, f32::max) + 2.0 * theme.space.xs2;
        widest.max(theme.em(WIDE)).ceil()
    }

    /// Shows the ways to the areas at the edge of this `room` where the layout has them, and returns what is left of it.
    pub(super) fn areas(&self, ui: &mut Ui<'_, Id>, room: Rect) -> Rect {
        let arrangement = self.arrangement();
        if !self.feed.state().has_areas() {
            return room;
        }
        let theme = self.theme.clone();
        let (space, thin) = (theme.space, theme.width.thin);
        let name = theme.small(theme.ink);
        let large = theme.em(ICON).round();
        let high = 2.0 * space.xs2 + large + space.xs3 + name.line;
        let each = Area::ALL.len() as f32;
        let is_beside = arrangement.are_beside(Part::Areas, Part::View);
        let (strip, line, rest) = if is_beside {
            let right = room.left + self.beside_areas(ui.backend);
            let strip = Rect { right, ..room };
            let line = Rect {
                left: right - thin,
                ..strip
            };
            (
                strip,
                line,
                Rect {
                    left: right,
                    ..room
                },
            )
        } else {
            let top = room.bottom - high - thin;
            let strip = Rect { top, ..room };
            let line = Rect {
                bottom: top + thin,
                ..strip
            };
            (
                strip,
                line,
                Rect {
                    bottom: top,
                    ..room
                },
            )
        };
        ui.place(&Id::Region(Region::Areas), strip);
        ui.backend.fill(strip, 0.0, theme.bg.raised);
        for (index, area) in Area::ALL.into_iter().enumerate() {
            let index = index as f32;
            let place = if is_beside {
                let top = strip.top + space.xs2 + index * high;
                Rect::new(strip.left, top, strip.right - thin, top + high)
            } else {
                let wide = strip.width() / each;
                let left = strip.left + (index * wide).round();
                let right = strip.left + ((index + 1.0) * wide).round();
                Rect::new(left, strip.top + thin, right, strip.bottom)
            };
            self.way_to_area(ui, &theme, area, (place, is_beside));
        }
        ui.backend.fill(line, 0.0, theme.rule);
        rest
    }

    fn way_to_area(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        area: Area,
        (place, is_beside): (Rect, bool),
    ) {
        let id = Id::Area(area);
        let Some(control) = ui.control(&id) else {
            return;
        };
        ui.place(&id, place);
        let is_here = self.feed.state().area() == Some(area);
        let color = if is_here { theme.ink } else { theme.muted };
        let ground = if is_here {
            Some(theme.accent.tint)
        } else {
            ui.pointer_on(&id).map(|_| theme.bg.hover)
        };
        if let Some(ground) = ground {
            ui.backend.fill(place, 0.0, ground);
        }
        if is_here {
            // At the outer edge, where the chosen row of a list has it.
            let thick = 2.0 * theme.width.thick;
            let bar = if is_beside {
                Rect {
                    right: place.left + thick,
                    ..place
                }
            } else {
                Rect {
                    bottom: place.top + thick,
                    ..place
                }
            };
            ui.backend.fill(bar, 0.0, theme.accent.ink);
        }
        let large = theme.em(ICON).round();
        let middle = place.center().x;
        let at = Point::new((middle - large / 2.0).round(), place.top + theme.space.xs2);
        glyph(ui.backend, icon(area), at, large, color);
        let words = ui.words(&control.name, theme.small(color));
        let top = at.y + large + theme.space.xs3;
        let at = Point::new((middle - words.width / 2.0).round(), top);
        ui.backend.text(at, &words, None);
        if ui.is_marked(&id) {
            ring(ui, theme, place.inset(theme.width.thick, theme.width.thick));
        }
    }
}
