//! Lanes on one axis: how long each of several things took, each beside its name and what it comes to. It is a picture, whose
//! words are the page's: a tool is told of each lane by its name, by a text in place of its track, and by its summary.
//!
//! In a narrow place the track has all of the width, with the name over it and the summary under it: in the order that they are
//! read in, wide or narrow.

use crate::layout::{Align, Part};
use crate::{Theme, said};
use native_surface::{Backend, Color, Point, Rect};
use native_view::Ui;
use std::hash::Hash;

/// From how wide it is, in em, a lane is one row.
const ROW: f32 = 36.0;
/// How much of that width the names take at the most.
const NAMES: f32 = 1.0 / 3.0;
/// How wide the summaries' column is, in digits.
const SUMMARY: f32 = 24.0;
/// How high a track is, in em, and with it what stands on it.
const TRACK: f32 = 1.5;
/// How much of its color a bar has that goes on.
const OPEN: f32 = 0.6;

/// The names of a lane's parts in the page, which has them [as one text](native_view::Page::text).
#[derive(Clone, Debug)]
pub struct Lane<I> {
    /// All of it.
    pub whole: I,
    /// What it is called.
    pub name: I,
    /// Its track, whose text says when what is on it was, for who can't see it.
    pub track: I,
    /// What it comes to, where there is something to say.
    pub summary: Option<I>,
}

/// What stands on a lane's track, from 0 at the axis' beginning to 1 at its end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    /// What took time: from where to where, and whether it goes on. They come by where they begin.
    pub bars: Vec<(f32, f32, bool)>,
    /// What happened at one moment.
    pub ticks: Vec<f32>,
}

/// The labels of an axis, the first at its beginning, each with where it stands from 0 to 1.
pub type Axis = [(f32, String)];

/// Lanes laid out as wide as this.
#[derive(Clone, Copy, Debug)]
pub struct Waterfall {
    width: f32,
}

impl Waterfall {
    /// One in a place this wide.
    pub fn new(width: f32) -> Self {
        Self { width }
    }

    /// Whether a lane is one row, as it is where there is room for that.
    pub fn is_wide(self, theme: &Theme) -> bool {
        self.width >= theme.em(ROW)
    }

    /// Its parts: the axis, by this name, over the lanes from the top. What isn't text of these is painted by [`Self::axis`],
    /// [`Self::lane`] and [`Self::track`].
    pub fn parts<I: Clone + PartialEq + Hash>(
        self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        axis: I,
        lanes: &[Lane<I>],
    ) -> Part<I> {
        let names = lanes.iter().filter_map(|lane| ui.control(&lane.name));
        let names: Vec<_> = names.map(|it| it.name.clone()).collect();
        let name = theme.small(theme.ink).weighing(theme.strong);
        let quiet = theme.small(theme.muted);
        let gap = theme.space.xs;
        let widest = names
            .iter()
            .map(|it| ui.words(it, name.clone()).width.ceil());
        let widest = widest.fold(0.0, f32::max).min(self.width * NAMES);
        let digits = (ui.words("0", quiet.clone()).width * SUMMARY).ceil();
        let is_wide = self.is_wide(theme);
        let line = Part::sized(axis, (0.0, quiet.line.ceil()));
        let line = if is_wide {
            Part::row().gap(gap).with([
                Part::column().width(widest).shrink(0.0),
                line.flex_share(1.0),
                Part::column().width(digits).shrink(0.0),
            ])
        } else {
            line
        };
        let lane = |lane: &Lane<I>| {
            let own = said(ui, &lane.name, name.clone());
            let track = Part::sized(lane.track.clone(), (0.0, theme.em(TRACK).round()));
            let sum = lane
                .summary
                .as_ref()
                .map(|it| said(ui, it, quiet.clone()));
            let whole = if is_wide {
                let sum = Part::column().width(digits).shrink(0.0).with(sum);
                let own = Part::column().width(widest).shrink(0.0).with([own]);
                let row = Part::row().gap(gap).align_items(Align::Center);
                row.with([own, track.flex_share(1.0), sum])
            } else {
                Part::column().with([own, track]).with(sum)
            };
            whole
                .padding(0.0, theme.space.xs3)
                .key(lane.whole.clone())
        };
        let lanes: Vec<_> = lanes.iter().map(lane).collect();
        Part::column().with([line]).with(lanes)
    }

    /// Paints the axis' labels in their place, each over where it stands. One that has no room beside the one before it is
    /// left out.
    pub fn axis<I: Clone + PartialEq + Hash>(
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        rect: Rect,
        axis: &Axis,
    ) {
        let mut from = rect.left;
        for (at, text) in axis {
            let words = ui.words(text, theme.small(theme.muted));
            let middle = rect.left + rect.width() * at;
            let last = (rect.right - words.width).max(rect.left);
            let left = (middle - words.width / 2.0).clamp(rect.left, last).round();
            if left >= from {
                ui.backend.text(Point::new(left, rect.top), &words, None);
                from = left + words.width + theme.space.xs2;
            }
        }
    }

    /// Paints what tells a lane from the one before it.
    pub fn lane(backend: &mut dyn Backend, theme: &Theme, rect: Rect) {
        let rule = Rect {
            bottom: rect.top + theme.width.thin,
            ..rect
        };
        backend.fill(rule, 0.0, theme.rule);
    }

    /// Paints a track in its place, with the axis' lines behind what stands on it. It costs at the most by how many pixels wide
    /// it is, however much stands on it.
    pub fn track(backend: &mut dyn Backend, theme: &Theme, rect: Rect, axis: &Axis, track: &Track) {
        backend.fill(rect, theme.radius.s, theme.bg.raised);
        let thick = theme.width.thick;
        let at = |share: f32| rect.left + rect.width() * share.clamp(0.0, 1.0);
        let mut stand = |x: f32, wide: f32, radius: f32, color: Color| {
            let left = x.round().min(rect.right - wide).max(rect.left);
            let place = Rect::sized(Point::new(left, rect.top), wide, rect.height());
            // Corners larger than the half of it would meet.
            backend.fill(place, radius.min(wide / 2.0), color);
        };
        for (share, _) in axis {
            stand(at(*share), theme.width.thin, 0.0, theme.rule);
        }
        let mut painted: Option<(f32, f32)> = None;
        for (from, to, is_open) in &track.bars {
            let left = at(*from).round();
            let wide = (at(*to).round() - left).max(thick);
            let is_in = |(from, to): (f32, f32)| from <= left && left + wide <= to;
            if painted.is_some_and(is_in) && !is_open {
                continue;
            }
            let color = theme.primary.solid;
            let color = if *is_open { color.faded(OPEN) } else { color };
            stand(left, wide, theme.radius.s, color);
            let before = painted.filter(|(_, to)| *to >= left);
            let (first, last) = before.unwrap_or((left, left));
            painted = Some((first, last.max(left + wide)));
        }
        let mut last = None;
        for share in &track.ticks {
            let x = at(*share).round();
            if last.replace(x) != Some(x) {
                stand(x, thick, 0.0, theme.muted);
            }
        }
    }
}
