//! The ways to the areas, where the layout has them: at the left of a wide window, one under the other, and at the bottom of a
//! narrow one, one beside the other. Each has its icon over its name, and the one that a person is in is marked as the chosen row
//! of a list is.

use super::{Id, PANE, Region, Screen};
use crate::Feed;
use crate::arrangement::{Arrangement, Takes};
use mikoshi_state::area::{Area, Areas};
use mikoshi_state::command::Command as Asked;
use mikoshi_state::focus::{Focus, Part};
use native_components::glyph::{glyph, octicons};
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

/// Where what is beneath the header stands.
pub(super) struct Rooms {
    /// The ways to the areas, where there are any, and whether they are beside the view.
    pub areas: Option<(Rect, bool)>,
    /// The side pane, where it is docked.
    pub pane: Option<Rect>,
    pub view: Rect,
}

impl<F: Feed> Screen<F> {
    /// Which part stands where in this window.
    fn arrangement(&self) -> &'static Arrangement {
        let layout = self.feed.state().settings().layout;
        Arrangement::of(layout, self.wide / self.theme.em(1.0))
    }

    /// Tells the state what has a place in this window, as the layout, the window's width or the size of the text is another.
    pub(super) fn tell_of_places(&mut self) {
        let arrangement = self.arrangement();
        let is_docked = arrangement.has(Part::Pane);
        if self.feed.state().is_wide() != is_docked {
            let _ = self.feed.run(Asked::SetWide(is_docked));
        }
        let has_areas = arrangement.has(Part::Areas);
        if self.feed.state().has_areas() != has_areas {
            let areas = if has_areas {
                Areas::OneAtATime
            } else {
                Areas::Tabs
            };
            let focus = match &self.here.focus {
                Some(Id::View(control)) => Focus::View(control.clone()),
                _ => Focus::Elsewhere,
            };
            let _ = self.feed.run(Asked::SetAreas(areas, focus));
        }
    }

    /// How wide the ways to the areas are where they stand beside the rest.
    fn ways_wide(&self, backend: &mut dyn Backend) -> f32 {
        let theme = &self.theme;
        let name = theme.small(theme.ink);
        let names = Area::ALL.map(|it| backend.lay(Job::new(it.name(), name.clone())).width);
        let widest = names.into_iter().fold(0.0, f32::max) + 2.0 * theme.space.xs2;
        widest.max(theme.em(WIDE)).ceil()
    }

    /// Divides what is beneath the header among the ways to the areas, the side pane where that is docked, and the view. This
    /// alone decides it: what shows stands there, and what has to fit into the view is given its width before a frame.
    pub(super) fn rooms(&self, backend: &mut dyn Backend, room: Rect) -> Rooms {
        let state = self.feed.state();
        let arrangement = self.arrangement();
        let is_beside = arrangement.are_beside(Part::Areas, Part::View);
        let ways = is_beside.then(|| self.ways_wide(backend));
        let is_docked = state.shows_contexts() && !state.has_drawer();
        let own = |part, takes| match (part, takes) {
            (Part::Areas, Takes::Width) => ways,
            (Part::Areas, Takes::Height) => Some(self.way_high() + self.theme.width.thin),
            (Part::Pane, Takes::Width) if is_docked => Some(self.theme.em(PANE).round()),
            _ => None,
        };
        let places = arrangement.divide(room, own);
        let place = |part| places.iter().find(|it| it.0 == part).map(|it| it.1);
        let areas = place(Part::Areas).map(|it| (it, is_beside));
        let pane = place(Part::Pane);
        let view = place(Part::View).unwrap_or(room);
        Rooms { areas, pane, view }
    }

    /// How high the way to one area is.
    fn way_high(&self) -> f32 {
        let theme = &self.theme;
        let name = theme.small(theme.ink).line;
        2.0 * theme.space.xs2 + theme.em(ICON).round() + theme.space.xs3 + name
    }

    /// Shows the ways to the areas in this strip, beside the view or under it.
    pub(super) fn areas(&self, ui: &mut Ui<'_, Id>, (strip, is_beside): (Rect, bool)) {
        let theme = self.theme.clone();
        let (space, thin) = (theme.space, theme.width.thin);
        let high = self.way_high();
        let each = Area::ALL.len() as f32;
        let line = if is_beside {
            Rect {
                left: strip.right - thin,
                ..strip
            }
        } else {
            Rect {
                bottom: strip.top + thin,
                ..strip
            }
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
