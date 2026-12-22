//! The sessions of a context as they show: the message that starts one, and those there are, newest first, in the web
//! client's order.

use super::session::{Placed, failed};
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::InView;
use native_components::{Theme, flow, link_size};
use native_toolkit::{Job, Point, Rect, Ui};

impl<F: Feed> Screen<F> {
    /// Finds the place of everything, from the top left of `inside` down.
    pub(super) fn arrange_sessions(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
        tools: Vec<Id>,
    ) -> Placed {
        let (width, space) = (inside.width(), theme.space);
        let (mut placed, tools) = self.masthead(ui, theme, width, tools);
        let title = |ui: &mut Ui<'_, Id>, id: &Id| {
            let name = ui.control(id).map(|it| it.name).unwrap_or_default();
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

        let (composer, height) = self.composer(ui, theme, width);
        let composer = composer.into_iter();
        placed
            .controls
            .extend(composer.map(|(id, place)| (id, place.moved(0.0, top))));
        top += height;
        if let Some(words) = failed(ui, theme, width) {
            top += space.xs2;
            let height = words.height;
            placed.said.push((Point::new(0.0, top), words));
            top += height;
        }
        top += space.m;
        let words = title(ui, &Id::Region(Region::Sessions));
        let height = words.height;
        placed.said.push((Point::new(0.0, top), words));
        top += height + space.xs;
        // As high with nothing to say, so that the list stays where it is while it is read again.
        let standing = ui.control(&Id::Region(Region::Standing));
        let standing = standing.map(|it| it.name).unwrap_or_default();
        let mut job = Job::new(standing, theme.reading(theme.muted));
        job.width = width;
        let words = ui.backend.lay(job);
        let height = words.height.max(theme.reading(theme.muted).line);
        placed.said.push((Point::new(0.0, top), words));
        top += height + space.xs2;
        for id in tools {
            if let Id::View(InView::Session(_)) = id {
                top = self.session_row(ui, theme, id, (top, width), &mut placed);
            } else if !matches!(id, Id::View(InView::Top)) {
                top += space.xs2;
                let (wide, high) = self.size(ui, &id, 0.0);
                let place = Rect::sized(Point::new(0.0, top), wide.min(width), high);
                top = place.bottom;
                placed.controls.push((id, place));
            }
        }
        placed.bottom = top;
        placed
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
        let Some((is_saved, used)) = self
            .feed
            .state()
            .listed(*session)
            .map(|(session, used)| (session.is_saved, used))
        else {
            return top;
        };
        let pad = theme.space.xs3;
        let quiet = ui.words(&format!("active {used}"), theme.small(theme.muted));
        let kept = is_saved.then(|| ui.words("Saved", theme.small(theme.accent.ink)));
        let small: Vec<_> = [Some(quiet), kept].into_iter().flatten().collect();
        let size = link_size(ui, theme, &id, width);
        // Each part is as high as the link, and its letters stand on the same line.
        let high = theme.reading(theme.ink).line;
        let sizes = small.iter().map(|it| (it.width.ceil(), high));
        let sizes: Vec<_> = [size].into_iter().chain(sizes).collect();
        let row = Rect::new(0.0, top + pad, width, top + pad);
        let (places, bottom) = flow(row, (theme.space.s, pad), sizes);
        let mut places = places.into_iter();
        if let Some(place) = places.next() {
            placed.links.push((id, place));
        }
        for (place, words) in places.zip(small) {
            let down = ((place.height() - words.height) / 2.0).round() + 1.0;
            placed.said.push((place.corner().moved(0.0, down), words));
        }
        bottom + pad
    }
}
