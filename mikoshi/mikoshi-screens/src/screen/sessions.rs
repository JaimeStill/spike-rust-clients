//! The sessions of a context as they show: the message that starts one, and those there are, newest first, in the web
//! client's order.

use super::body::LISTED;
use super::names::{is_below, is_beside};
use super::page::Leave;
use super::page::is_row;
use super::session::{Placed, failed, fit};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::command::Address;
use mikoshi_state::focus::{Focus, InView};
use native_components::{Theme, flow, link_size};
use native_surface::{Job, Point, Rect};
use native_view::{List, Page, Ui};
use std::rc::Rc;

/// How many sessions show at the least. Where the window is too low for them under what stands over them, all of it
/// scrolls as one, as a session does.
const LEAST: f32 = 3.0;
/// By how much a browser's row is higher than its line, of the text's size, where smaller words stand on that line too.
const MORE: f32 = 1.0 / 16.0;

impl<F: Feed> Screen<F> {
    /// Declares the message that starts a session, why the last wasn't sent, and the sessions under their heading, whose
    /// rows scroll.
    pub(super) fn declare_sessions(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let state = self.feed.state();
        let is_again = |id: &Id| *id == Id::View(InView::Reload);
        let (tools, rest) = self.before(controls, |id| is_again(id) || is_row(id));
        let (heading, tools) = self.before(tools, is_below);
        let (beside, tools) = self.before(tools, |id| !is_beside(id));
        self.declare_controls(page, heading, leave);
        self.declare_beside(page, beside, leave);
        let (again, rows) = self.before(rest, is_row);
        self.declare_controls(page, tools, leave);
        let address = Address::New(state.selected());
        self.declare_said(
            page,
            [
                (Region::Sending, state.sent_to(address).is_some()),
                (Region::Failure, self.failure().is_some()),
                (Region::Sessions, true),
                (Region::Standing, !self.standing().is_empty()),
                (Region::Unlisted, self.unlisted().is_some()),
            ],
        );
        self.declare_controls(page, again, leave);
        if !rows.is_empty() {
            let listed = Region::Listed;
            page.open(Id::Region(listed), self.region(listed), Vec::new());
            page.scrolls(LISTED);
            self.declare_controls(page, rows, leave);
            page.close();
        }
    }

    /// Finds the place of everything, from the top left of `inside` down.
    pub(super) fn arrange_sessions(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
        tools: Vec<Id>,
    ) -> Placed {
        let (width, space) = (inside.width(), theme.space);
        let (mut placed, tools) = self.masthead(ui, width, tools);
        let title = |ui: &mut Ui<'_, Id>, id: &Id| {
            let name = ui.control(id).map_or("", |it| it.name.as_str());
            let mut job = Job::new(name, theme.title(theme.size.xl2));
            job.width = width;
            ui.backend.lay(job)
        };
        let mut top = placed.rule + space.s;
        // The heading that a person comes to is this one, and not the path.
        let head = Id::View(InView::Top);
        placed.controls.retain(|(id, _)| *id != head);
        let words = title(ui, &head);
        let place = Rect::sized(Point::new(0.0, top), words.width.ceil(), words.height);
        placed.controls.push((head, place));
        placed.said.push((place.corner(), words));
        top = place.bottom + space.xs;

        let (composer, height) = self.composer(ui, (width, inside.height()));
        if let Some(beside) = self.arrange_beside(ui, theme, width) {
            let free = inside.height() - top - height - space.xs2;
            let high = self.beside_height(theme, &beside, free / 2.0);
            let place = Rect::new(0.0, top, width, top + high);
            placed.beside = Some((place, Rc::new(beside)));
            top = place.bottom + space.xs2;
        }
        let composer = composer.into_iter();
        placed
            .controls
            .extend(composer.map(|(id, place)| (id, place.moved(0.0, top))));
        top += height;
        if ui.control(&Id::Region(Region::Sending)).is_some() {
            // In the space there is, so that nothing moves for it.
            let line = theme.small(theme.muted).line;
            placed.sending = Some(Rect::new(0.0, top, width, top + line));
        }
        if let Some(words) = failed(ui, theme, Region::Failure, width) {
            let at = Point::new(0.0, top);
            top += words.height;
            placed.says(ui, Region::Failure, at, words);
        }
        top += space.m;
        let words = title(ui, &Id::Region(Region::Sessions));
        let height = words.height;
        placed.says(ui, Region::Sessions, Point::new(0.0, top), words);
        top += height + space.xs;
        // As high with nothing to say, so that the list stays where it is while it is read again.
        let quiet = theme.reading(theme.muted);
        let line = quiet.line;
        let words = failed(ui, theme, Region::Unlisted, width).unwrap_or_else(|| {
            let standing = ui.control(&Id::Region(Region::Standing));
            let mut job = Job::new(standing.map_or("", |it| it.name.as_str()), quiet);
            job.width = width;
            ui.backend.lay(job)
        });
        let height = words.height.max(line);
        // Why they can't be listed shows instead of how that stands.
        let at = Point::new(0.0, top);
        let is_trouble = ui.control(&Id::Region(Region::Unlisted)).is_some();
        let region = if is_trouble {
            Region::Unlisted
        } else {
            Region::Standing
        };
        placed.says(ui, region, at, words);
        top += height + space.xs2;
        let (rows, tools): (Vec<_>, Vec<_>) = tools.into_iter().partition(is_row);
        for id in tools.into_iter().filter(|id| *id != Id::View(InView::Top)) {
            top = self.put_under(ui, theme, id, (top, width), &mut placed);
        }
        if !rows.is_empty() {
            let reach = theme.focus_reach;
            // Beside the scroll bar.
            let (within, _) = List::<u8, ()>::divide(Rect::new(0.0, 0.0, width, 0.0));
            let across = within.width();
            let mut listed = Placed::default();
            let mut end = reach;
            for id in rows {
                end = if matches!(id, Id::View(InView::Session(_))) {
                    self.session_row(ui, theme, id, (end, across), &mut listed)
                } else {
                    self.put_under(ui, theme, id, (end, across), &mut listed)
                };
            }
            listed.bottom = end + reach;
            let least = (LEAST * (line + 3.0 * space.xs3)).min(listed.bottom);
            let room = fit(theme.focus_reach, inside, inside.height() - top, least);
            let place = Rect::new(0.0, top, width, top + room);
            top = place.bottom;
            placed.listed = Some((place, Rc::new(listed)));
        }
        placed.bottom = top;
        placed
    }

    /// Finds the place of a button under what there is, and returns its bottom.
    fn put_under(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        id: Id,
        (top, width): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let around = theme.focus_reach;
        let top = top + theme.space.xs2;
        let (wide, high) = self.size(ui, &id, width - 2.0 * around);
        let place = Rect::sized(Point::new(around, top), wide, high);
        placed.controls.push((id, place));
        place.bottom
    }

    /// Finds the place of a session's row, whose parts go on the next line where they don't fit, and returns its bottom.
    fn session_row(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        id: Id,
        (top, width): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let Id::View(InView::Session(session)) = &id else {
            return top;
        };
        let Some((used, kept)) = self.said_beside(*session) else {
            return top;
        };
        let pad = theme.space.xs3;
        let quiet = ui.words(&used, theme.small(theme.muted));
        let kept = kept.map(|it| ui.words(&it, theme.small(theme.accent.ink)));
        let small: Vec<_> = [Some(quiet), kept].into_iter().flatten().collect();
        let around = theme.focus_reach;
        let size = link_size(ui, theme, &id, width - 2.0 * around);
        // Each part is as high as the link, and its letters stand on the same line.
        let high = theme.reading(theme.ink).line;
        let sizes = small.iter().map(|it| (it.width.ceil(), high));
        let sizes: Vec<_> = [size].into_iter().chain(sizes).collect();
        let row = Rect::new(around, top + pad, width - around, top + pad);
        let (places, bottom) = flow(row, (theme.space.s, pad), sizes);
        let mut places = places.into_iter();
        if let Some(place) = places.next() {
            placed.links.push((id, place));
        }
        for (place, words) in places.zip(small) {
            let down = ((place.height() - words.height) / 2.0).round() + 1.0;
            placed.said.push((place.corner().moved(0.0, down), words));
        }
        // As far from the next as an item of a list is from another.
        bottom + 2.0 * pad + theme.text * MORE
    }
}
