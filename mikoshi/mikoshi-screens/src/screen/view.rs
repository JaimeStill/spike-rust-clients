//! The main view: what holds atop it, and its controls. One with a conversation is in
//! `session`, and a context's lists are in `sessions` and `items`.

use super::names::is_below;
use super::session::Placed;
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::InView;
use native_components::{Theme, flow, link_size};
use native_toolkit::{Job, Point, Rect, Ui};

impl<F: Feed> Screen<F> {
    pub(super) fn view(&mut self, ui: &mut Ui<'_, Id>, view: Rect) {
        let is_wide = self.feed.state().is_wide();
        let space = self.theme.space;
        let mut inside = view.inset(if is_wide { space.s } else { space.xs }, space.xs);
        inside.top = self.banners(ui, inside);
        let is_chat = self.has_conversation()
            || self.has_list()
            || self.is_nowhere()
            || self.item().is_some();
        let tools = self.ids(|id| matches!(id, Id::View(_)) && !(is_chat && is_below(id)));
        if is_chat {
            self.session(ui, (view, inside), tools);
        } else {
            self.scroll_view(ui, view, inside, &tools);
        }
    }

    /// Shows a view with no conversation: its controls, why its Try again is there, and how it stands, in a region that
    /// scrolls as one where they are taller than the window, as a list's are at 390 px or at the largest text. The
    /// focus going to one brings it into view.
    fn scroll_view(&mut self, ui: &mut Ui<'_, Id>, view: Rect, inside: Rect, tools: &[Id]) {
        let theme = self.theme.clone();
        // The ring around what has the keyboard needs some room.
        let reach = 6.0;
        let gap = theme.space.xs2;
        let width = inside.width();
        let sizes: Vec<_> = tools.iter().map(|id| self.size(ui, id, width)).collect();
        let (places, mut end) = flow(Rect::new(0.0, 0.0, width, 0.0), (gap, gap), sizes);
        let mut said = Vec::new();
        // Why the view's Try again is there, under the tools, as wide as the view.
        let again = ui.control(&Id::View(InView::Reload));
        if let Some(why) = again.and_then(|it| it.about) {
            let mut job = Job::new(&why, theme.words(theme.danger.ink));
            job.width = width;
            let words = ui.backend.lay(job);
            said.push((0.0, end + 10.0, words.height, words));
            end += 10.0 + said[0].2;
        }
        let shown = Rect {
            top: inside.top - reach,
            ..view
        };
        let height = end + 2.0 * reach;
        let focus = tools.iter().position(|id| ui.focus() == Some(id));
        let focus = focus.map(|index| (places[index].top, places[index].bottom + 2.0 * reach));
        let main = Id::Region(Region::View);
        ui.place(&main, shown);
        let top = self.here.scrolled.settle(ui, &theme, shown, height, focus) + reach;
        let left = inside.left;
        ui.within(shown, |ui| {
            for (id, place) in tools.iter().zip(&places) {
                self.put(ui, id, place.moved(left, top));
            }
            for (from, below, _, words) in &said {
                ui.backend
                    .text(Point::new(left + from, top + below), words, None);
            }
        });
        self.here
            .scrolled
            .frame(ui, &theme, &main, (shown, theme.focus_reach));
    }

    /// Finds the place of what is said where nothing lives at the address, and of the way out.
    pub(super) fn arrange_nowhere(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
        tools: Vec<Id>,
    ) -> Placed {
        let mut placed = Placed::default();
        let (reach, space) = (theme.focus_reach, theme.space);
        let mut top = space.m;
        for id in tools {
            let name = ui.control(&id).map(|it| it.name).unwrap_or_default();
            if id != Id::View(InView::Top) {
                let (wide, high) = link_size(ui, theme, &id, width - 2.0 * reach);
                let place = Rect::sized(Point::new(reach, top), wide, high);
                top = place.bottom + space.s;
                placed.links.push((id, place));
                continue;
            }
            let mut job = Job::new(&name, theme.title(theme.size.xl2));
            job.width = width;
            let words = ui.backend.lay(job);
            let place = Rect::sized(Point::new(0.0, top), words.width.ceil(), words.height);
            placed.said.push((place.corner(), words));
            placed.controls.push((id, place));
            top = place.bottom + space.xs2;
            if let Some(why) = ui.control(&Id::Region(Region::Empty)) {
                let mut job = Job::new(&why.name, theme.reading(theme.ink));
                job.width = width - 2.0 * reach;
                let words = ui.backend.lay(job);
                let bottom = top + words.height;
                placed.said.push((Point::new(reach, top), words));
                top = bottom + space.s;
            }
        }
        placed.bottom = top;
        placed
    }

    /// Shows what holds atop the main view, each across it, and returns the bottom of the last.
    fn banners(&self, ui: &mut Ui<'_, Id>, inside: Rect) -> f32 {
        let theme = self.theme.clone();
        let (edge, gap) = (theme.space.xs, theme.space.xs2);
        let mut top = inside.top;
        for (banner, scale) in [
            (Region::Unreachable, theme.warning),
            (Region::ReadOnly, theme.accent),
        ] {
            let id = Id::Region(banner);
            let Some(control) = ui.control(&id) else {
                continue;
            };
            let inner = inside.width() - 2.0 * edge - theme.width.thick;
            let mut job = Job::new(&control.name, theme.words(theme.ink));
            job.width = inner;
            let words = ui.backend.lay(job);
            let about = control.about.map(|about| {
                let mut job = Job::new(&about, theme.notes());
                job.width = inner;
                ui.backend.lay(job)
            });
            let below = about.as_ref().map_or(0.0, |it| it.height + theme.space.xs3);
            let rect = Rect::new(
                inside.left,
                top,
                inside.right,
                top + words.height + below + 2.0 * edge,
            );
            ui.place(&id, rect);
            ui.backend.fill(rect, theme.radius.s, scale.tint);
            let mark = Rect {
                right: rect.left + theme.width.thick,
                ..rect
            };
            ui.backend.fill(mark, 0.0, scale.stroke);
            let left = mark.right + edge;
            ui.backend
                .text(Point::new(left, rect.top + edge), &words, None);
            if let Some(about) = &about {
                let at = Point::new(left, rect.top + edge + words.height + theme.space.xs3);
                ui.backend.text(at, about, None);
            }
            top = rect.bottom + gap;
        }
        top
    }
}
