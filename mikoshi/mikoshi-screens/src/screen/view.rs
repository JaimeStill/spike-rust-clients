//! The main view: what holds atop it, and its controls. One with a conversation is in `session`.

use super::names::is_below;
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::InView;
use native_components::flow;
use native_toolkit::{Job, Point, Rect, Ui};

impl<F: Feed> Screen<F> {
    pub(super) fn view(&mut self, ui: &mut Ui<'_, Id>, view: Rect) {
        let is_wide = self.feed.state().is_wide();
        let space = self.theme.space;
        let mut inside = view.inset(if is_wide { space.s } else { space.xs }, space.xs);
        inside.top = self.banners(ui, inside);
        let has_conversation = self.has_conversation();
        let tools = self.ids(|id| matches!(id, Id::View(_)) && !(has_conversation && is_below(id)));
        if !has_conversation {
            self.scroll_view(ui, view, inside, &tools);
            return;
        }
        self.session(ui, (view, inside), tools);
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
        let standing = ui.control(&Id::Region(Region::Standing));
        let standing = standing.map(|it| it.name).unwrap_or_default();
        let shown = Rect {
            top: inside.top - reach,
            ..view
        };
        if !standing.is_empty() {
            let words = ui.words(&standing, theme.words(theme.muted));
            // In the middle of what is left, where there is room.
            let room = shown.height() - 2.0 * reach - end - 10.0;
            let below = end + 10.0 + ((room - words.height) / 2.0).max(0.0);
            let left = ((width - words.width) / 2.0).max(0.0);
            said.push((left, below, words.height, words));
            end = below + said[said.len() - 1].2;
        }
        let height = end + 2.0 * reach;
        let focus = tools.iter().position(|id| ui.focus() == Some(id));
        let focus = focus.map(|index| (places[index].top, places[index].bottom + 2.0 * reach));
        let main = Id::Region(Region::View);
        ui.place(&main, shown);
        let top = self.scrolled.settle(ui, &theme, shown, height, focus) + reach;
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
        self.scrolled
            .frame(ui, &theme, &main, (shown, theme.focus_reach));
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
