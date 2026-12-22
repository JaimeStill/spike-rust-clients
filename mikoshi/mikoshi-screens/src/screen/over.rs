//! What lies over the rest: the notices, the open dialog, and why the last thing couldn't be done.

use super::{DIALOG, Id, InNotice, PANE, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::InDialog;
use native_components::{button_size, chosen_place, flow};
use native_toolkit::{Job, List, Point, Rect, Style, Ui};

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
        let sheet = Rect::sized(corner, wide, high);
        self.sheet(ui, &id, sheet);
        ui.backend.text(corner.moved(edge, edge), &words, None);
    }

    /// The ground of something that lies over the rest. A press on it is a press on nothing.
    fn sheet(&self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        ui.place(id, rect);
        let theme = &self.theme;
        ui.backend.fill(rect, theme.radius.m, theme.bg.raised);
        ui.backend
            .edge(rect, theme.radius.m, theme.width.thin, theme.outline);
    }

    pub(super) fn dialog(&mut self, ui: &mut Ui<'_, Id>, window: Rect) {
        let theme = self.theme.clone();
        let (gap, edge) = (theme.space.xs, theme.space.s);
        let width = theme.em(DIALOG).min(window.width() - 24.0);
        let inner = width - 2.0 * edge;
        let of = |control| Id::Dialog(control);
        let is_around = |id: &Id| {
            matches!(
                id,
                Id::Dialog(InDialog::Top | InDialog::Close | InDialog::Confirm)
            )
        };
        let ids = self.ids(|id| matches!(id, Id::Dialog(_)) && !is_around(id));

        // What is in it, from the top of its body.
        let said = |ui: &mut Ui<'_, Id>, region, color| {
            let control = ui.control(&Id::Region(region))?;
            let mut job = Job::new(control.name, theme.words(color));
            job.width = inner;
            Some(ui.backend.lay(job))
        };
        let subject = said(ui, Region::Subject, theme.ink);
        let trouble = said(ui, Region::Trouble, theme.danger.ink);
        let start = subject.as_ref().map_or(0.0, |it| it.height + gap);
        let body = Rect::new(0.0, start, inner, start);
        let sizes: Vec<_> = ids.iter().map(|id| self.size(ui, id, inner)).collect();
        let (places, mut end) = flow(body, (gap, gap), sizes);
        let trouble_at = end + gap;
        if let Some(trouble) = &trouble {
            end = trouble_at + trouble.height;
        }
        // The ring around what has the keyboard needs some room.
        let reach = 6.0;
        let height = end + 2.0 * reach;

        let close = of(InDialog::Close);
        let mut top = self.size(ui, &close, 0.0);
        let title = ui.control(&of(InDialog::Top));
        let mut title = Job::new(title.map_or(String::new(), |it| it.name), self.heading());
        title.width = inner - top.0 - gap;
        top.1 = ui.backend.lay(title).height.max(top.1);
        let confirm = of(InDialog::Confirm);
        let foot = if ui.control(&confirm).is_some() {
            self.size(ui, &confirm, 0.0).1 + gap
        } else {
            0.0
        };
        let around = 2.0 * edge + top.1 + gap + foot;
        let room = (window.height() - 24.0 - around).max(40.0);
        let shown = height.min(room);
        let corner = window.center().moved(-width / 2.0, -(around + shown) / 2.0);
        let corner = Point::new(corner.x.round(), corner.y.round());
        let sheet = Rect::sized(corner, width, around + shown);
        ui.backend.fill(window, 0.0, theme.bg.scrim);
        self.sheet(ui, &Id::Region(Region::Dialog), sheet);
        let inside = sheet.inset(edge, edge);

        let title = Rect {
            bottom: inside.top + top.1,
            right: inside.right - top.0 - gap,
            ..inside
        };
        self.put(ui, &of(InDialog::Top), title);
        let place = Rect::new(title.right + gap, title.top, inside.right, title.bottom);
        self.put(ui, &close, place);
        if foot > 0.0 {
            let (wide, high) = self.size(ui, &confirm, 0.0);
            let corner = Point::new(inside.right - wide, inside.bottom - high);
            self.put(ui, &confirm, Rect::sized(corner, wide, high));
        }

        let view = Rect::sized(
            Point::new(inside.left - edge, title.bottom + gap - reach),
            width,
            shown,
        );
        // What has the focus: a choice's chosen option, or the whole control.
        let focus = ids
            .iter()
            .position(|id| ui.focus() == Some(id))
            .map(|index| {
                let place = places[index];
                let part = chosen_place(ui, &theme, &ids[index], place.width());
                let part = part.map_or(place, |it| it.moved(place.left, place.top));
                // A part taller than the view, as a long list of warnings, shows from its top, with the margin a reveal keeps.
                (
                    part.top,
                    (part.bottom + 2.0 * reach).min(part.top + shown / 2.0),
                )
            });
        let warnings = ids
            .iter()
            .position(|id| *id == Id::Dialog(InDialog::Warnings));
        if let Some(index) = warnings {
            self.body.warnings = places[index].top;
        }
        let top = self.body.settle(ui, &theme, view, height, focus) + reach;
        let left = inside.left;
        ui.within(view, |ui| {
            if let Some(subject) = &subject {
                ui.backend.text(Point::new(left, top), subject, None);
            }
            for (id, place) in ids.iter().zip(&places) {
                let place = place.moved(left, top);
                if *id == Id::Dialog(InDialog::Warnings) {
                    // Lines scrolled part out of view end inside the ring, with the text's own margin from it.
                    let inside = place.cut(&view.inset(reach, reach));
                    ui.within(inside.inset(0.0, theme.space.xs), |ui| {
                        self.put(ui, id, place)
                    });
                } else {
                    self.put(ui, id, place);
                }
            }
            if let Some(trouble) = &trouble {
                let at = Point::new(left, top + trouble_at);
                ui.backend.text(at, trouble, None);
            }
            // The warnings scroll under their ring, which stays on the part in view.
            if let Some(index) = warnings.filter(|it| ui.is_marked(&ids[*it])) {
                let place = places[index].moved(left, top);
                let shown = place.cut(&view.inset(reach, reach));
                native_components::ring(ui, &theme, shown);
            }
        });
        let (_, track) = List::<u8, ()>::divide(view);
        self.body.list.paint_bar(ui, track);
    }
}
