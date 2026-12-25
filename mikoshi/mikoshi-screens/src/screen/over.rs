//! What lies over the rest beside the open dialog (`dialog`): the notices, and why the last thing couldn't be done.

use super::{Id, InNotice, PANE, Region, Screen};
use crate::Feed;
use native_components::button_size;
use native_surface::{Job, Point, Rect, Style};
use native_view::Ui;

impl<F: Feed> Screen<F> {
    /// The list of notices, under the bell: each says what it is about as a link to it, with a button that takes
    /// it away below.
    pub(super) fn notices(&mut self, ui: &mut Ui<'_, Id>, window: Rect, top: f32) {
        let theme = self.theme.clone();
        let wide = theme.em(PANE).min(window.width() - 24.0);
        let (edge, gap) = (theme.space.s, theme.space.xs);
        let inner = wide - 2.0 * edge;
        let corner = Point::new(window.right - wide - theme.space.xs, top + theme.space.xs3);
        let count = self.feed.state().notices().len();
        if count == 0 {
            let mut job = Job::new("No notices", theme.words(theme.muted));
            job.width = inner;
            let words = ui.backend.lay(job);
            let sheet = Rect::sized(corner, wide, words.height + 2.0 * edge);
            self.sheet(ui, &Id::Region(Region::Notices), sheet);
            ui.backend.text(corner.moved(edge, edge), &words, None);
            return;
        }
        // Laid out first, to know how high the sheet is.
        let mut laid = Vec::new();
        let mut height = edge;
        for at in 0..count {
            let follow = Id::Notice(at, InNotice::Follow);
            let said = ui.control(&follow).map(|it| it.name).unwrap_or_default();
            let style = Style {
                underline: true,
                ..theme.words(theme.primary.ink)
            };
            let mut job = Job::new(&said, style);
            job.width = inner;
            let words = ui.backend.lay(job);
            let dismiss = Id::Notice(at, InNotice::Dismiss);
            let button = button_size(ui, &theme, &dismiss);
            let top = height;
            height += words.height + gap + button.1 + edge;
            laid.push((top, words, button));
        }
        let sheet = Rect::sized(corner, wide, height);
        self.sheet(ui, &Id::Region(Region::Notices), sheet);
        let left = corner.x + edge;
        for (at, (top, words, button)) in laid.into_iter().enumerate() {
            if at > 0 {
                let rule = corner.y + top - edge / 2.0;
                let line = Rect::new(left, rule - theme.width.thin, left + inner, rule);
                ui.backend.fill(line, 0.0, theme.rule);
            }
            let follow = Id::Notice(at, InNotice::Follow);
            let place = Rect::sized(Point::new(left, corner.y + top), inner, words.height);
            ui.place(&follow, place);
            ui.backend.text(place.corner(), &words, None);
            if ui.is_marked(&follow) {
                native_components::ring(ui, &theme, place);
            }
            let dismiss = Id::Notice(at, InNotice::Dismiss);
            let corner = Point::new(left + inner - button.0, place.bottom + gap);
            self.put(ui, &dismiss, Rect::sized(corner, button.0, button.1));
        }
    }

    /// Says at the bottom, over everything, why the last thing couldn't be done.
    pub(super) fn refusal(&self, ui: &mut Ui<'_, Id>, window: Rect) {
        let Some((count, _)) = &self.refusal.last else {
            return;
        };
        let id = Id::Refused(*count);
        let Some(why) = ui.control(&id) else {
            return;
        };
        let theme = self.theme.clone();
        let (edge, most) = (theme.space.xs, window.width() - 24.0);
        let mut job = Job::new(why.name, theme.words(theme.danger.ink));
        job.width = most - 2.0 * edge;
        let words = ui.backend.lay(job);
        let (wide, high) = (words.width + 2.0 * edge, words.height + 2.0 * edge);
        let corner = Point::new(window.center().x - wide / 2.0, window.bottom - high - 12.0);
        let sheet = ui.clear_of_fields(Rect::sized(corner, wide, high), edge);
        self.sheet(ui, &id, sheet);
        ui.backend
            .text(sheet.corner().moved(edge, edge), &words, None);
    }

    /// Says over everything, while files are over the window, what a drop does with them.
    pub(super) fn over(&self, ui: &mut Ui<'_, Id>, window: Rect) {
        let Some(said) = self.said_of_over() else {
            return;
        };
        let theme = self.theme.clone();
        ui.backend.fill(window, 0.0, theme.bg.scrim);
        let edge = theme.space.m;
        let most = theme.em(PANE).min(window.width() - 2.0 * theme.space.s);
        let mut job = Job::new(said, theme.reading(theme.ink));
        job.width = most - 2.0 * edge;
        let words = ui.backend.lay(job);
        let (wide, high) = (words.width.ceil() + 2.0 * edge, words.height + 2.0 * edge);
        let corner = window.center().moved(-wide / 2.0, -high / 2.0);
        let sheet = Rect::sized(Point::new(corner.x.round(), corner.y.round()), wide, high);
        self.sheet(ui, &Id::Region(Region::Over), sheet);
        ui.backend
            .text(sheet.corner().moved(edge, edge), &words, None);
    }

    /// The ground of something that lies over the rest. A press on it is a press on nothing.
    pub(super) fn sheet(&self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        ui.place(id, rect);
        let theme = &self.theme;
        ui.backend.fill(rect, theme.radius.m, theme.bg.raised);
        ui.backend
            .edge(rect, theme.radius.m, theme.width.thin, theme.outline);
    }
}
