//! The sessions of a context as they show: the message that starts one, and those there are, newest first, in the web
//! client's order.

use super::actions::is_action;
use super::names::{is_below, is_beside};
use super::page::Leave;
use super::page::is_row;
use super::session::{Placed, failed, fit};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::command::Address;
use mikoshi_state::focus::{Focus, InView};
use native_components::{Row, Theme, Tone};
use native_surface::{Job, Point, Rect};
use native_view::{Page, Ui};
use std::rc::Rc;

/// How many sessions show at the least. Where the window is too low for them under what stands over them, all of it
/// scrolls as one, as a session does.
const LEAST: f32 = 3.0;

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
        let is_again = |id: &Id| matches!(id, Id::View(InView::Reload | InView::Chats));
        let (tools, rest) = self.before(controls, |id| is_again(id) || is_row(id));
        let (heading, tools) = self.before(tools, is_below);
        let (heading, actions) = self.before(heading, is_action);
        let (beside, tools) = self.before(tools, |id| !is_beside(id));
        self.declare_controls(page, heading, leave);
        self.declare_actions(page, actions, leave);
        self.declare_beside(page, beside, leave);
        let (again, rows) = self.before(rest, is_row);
        self.declare_controls(page, tools, leave);
        let address = Address::New(state.selected());
        self.declare_said(
            page,
            [
                (Region::Sending, state.sent_to(address).is_some()),
                (Region::Failure, self.failure().is_some()),
                // Those of every context are listed in one elsewhere where the layout has areas.
                (Region::Sessions, !state.has_areas()),
                (Region::Standing, !self.standing().is_empty()),
                (Region::Unlisted, self.unlisted().is_some()),
            ],
        );
        self.declare_controls(page, again, leave);
        if !rows.is_empty() {
            let listed = Region::Listed;
            page.open(Id::Region(listed), self.region(listed), Vec::new());
            if !self.here.head.scrolls {
                self.here.listed.declare(page);
            }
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
        self.here.head.is_to_scroll = false;
        let (width, space) = (inside.width(), theme.space);
        let (mut placed, tools) = self.masthead(ui, width, tools);
        let title = |ui: &mut Ui<'_, Id>, id: &Id| {
            let name = ui.control(id).map_or("", |it| it.name.as_str());
            let mut job = Job::new(name, theme.title(theme.size.l));
            job.width = width;
            ui.backend.lay(job)
        };
        let mut top = placed.under_mast(theme);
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
        if ui.control(&Id::Region(Region::Sessions)).is_none() {
            placed.bottom = top;
            return placed;
        }
        top += space.m;
        let words = title(ui, &Id::Region(Region::Sessions));
        let (wide, height) = (words.width, words.height);
        placed.says(ui, Region::Sessions, Point::new(0.0, top), words);
        let title = Rect::sized(Point::new(0.0, top), wide, height);
        // At the end of the heading's line, or under it where that has no room.
        let all = Id::View(InView::Chats);
        let (own, high) = self.size(ui, &all, width);
        let is_beside = title.right + space.xs + own <= width;
        let down = ((height - high) / 2.0).round();
        let at = match is_beside {
            true => Point::new(width - own, top + down),
            false => Point::new(0.0, top + height + space.xs2),
        };
        let all_at = Rect::sized(at, own, high);
        placed.controls.push((all.clone(), all_at));
        top = title.bottom.max(all_at.bottom) + space.xs;
        let end = if is_beside {
            all_at.left - space.xs
        } else {
            width
        };
        let quiet = theme.reading(theme.muted);
        let line = quiet.line;
        // Why they can't be listed shows instead of how that stands.
        if let Some(why) = failed(ui, theme, Region::Unlisted, width) {
            let at = Point::new(0.0, top);
            top += why.height + space.xs2;
            placed.says(ui, Region::Unlisted, at, why);
        } else if let Some(standing) = ui.control(&Id::Region(Region::Standing)) {
            let said = standing.name.clone();
            if tools.iter().any(is_row) {
                // Beside the heading, so that the list stays where it is while it is read again.
                let from = title.right + space.xs;
                let high = theme.small(theme.muted).line;
                let down = title.top + ((title.height() - high) / 2.0).round();
                let place = Rect::new(from, down, end.max(from + 1.0), down + high);
                placed.lines.push((Id::Region(Region::Standing), place));
            } else {
                let mut job = Job::new(&said, quiet);
                job.width = width;
                let words = ui.backend.lay(job);
                let at = Point::new(0.0, top);
                top += words.height + space.xs2;
                placed.says(ui, Region::Standing, at, words);
            }
        }
        let (rows, tools): (Vec<_>, Vec<_>) = tools.into_iter().partition(is_row);
        for id in tools
            .into_iter()
            .filter(|id| *id != Id::View(InView::Top) && *id != all)
        {
            top = self.put_under(ui, theme, id, (top, width), &mut placed);
        }
        let mut is_low = false;
        if !rows.is_empty() {
            // From one edge of the view to the other, beside the scroll bar.
            let margin = self.margin();
            let whole = width + 2.0 * margin;
            let mut listed = Placed::default();
            let mut end = 0.0;
            for id in rows {
                end = if matches!(id, Id::View(InView::Session(_))) {
                    self.session_row(ui, theme, id, (end, whole), &mut listed)
                } else {
                    self.more_row(ui, theme, id, (end, whole), &mut listed)
                };
            }
            listed.bottom = end;
            let row = line + theme.small(theme.muted).line + 2.0 * space.xs3;
            let least = (LEAST * row).min(listed.bottom);
            let free = inside.height() - top;
            is_low = free < least;
            if self.here.head.scrolls {
                // The view scrolls all of it, with the message over it, so there is no scroll bar beside another.
                let own = |(id, place, row): (Id, Rect, _)| (id, place.moved(-margin, top), row);
                placed.rows.extend(listed.rows.into_iter().map(own));
                let place = Rect::sized(Point::new(-margin, top), whole, end);
                placed.stands(ui, Region::Listed, place);
                top = place.bottom;
            } else {
                let room = fit(theme.focus_reach, inside, free, least);
                let place = Rect::sized(Point::new(-margin, top), whole, room);
                top = place.bottom;
                placed.listed = Some((place, Rc::new(listed)));
            }
        }
        self.here.head.is_to_scroll = is_low;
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
        let top = top + theme.space.xs2;
        let (wide, high) = self.size(ui, &id, width);
        let place = Rect::sized(Point::new(0.0, top), wide, high);
        placed.controls.push((id, place));
        place.bottom
    }

    /// Finds the place of a session's row, and returns its bottom.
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
        let Some(used) = self.said_beside(*session) else {
            return top;
        };
        let name = ui.control(&id).map_or("", |it| it.name.as_str());
        let row = Row {
            more: vec![used.into()],
            ..Row::new(name)
        };
        self.put_row(ui, theme, (id, row), (top, width), placed)
    }

    /// Finds the place of the way to those that aren't read yet, a row as in a tree, and returns its bottom.
    fn more_row(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        id: Id,
        across: (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let Some(own) = ui.control(&id) else {
            return across.0;
        };
        // While they are read it can't be used, and looks so.
        let tone = if own.refused.is_some() {
            Tone::Note
        } else {
            Tone::More
        };
        let row = Row::of(tone, own.name.as_str());
        self.put_row(ui, theme, (id, row), across, placed)
    }

    fn put_row(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (id, row): (Id, Row),
        (top, whole): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let row = row.lay_in(ui.backend, theme, (whole, self.margin()));
        let place = row.own.moved(0.0, top);
        placed.rows.push((id, place, row));
        place.bottom
    }
}
