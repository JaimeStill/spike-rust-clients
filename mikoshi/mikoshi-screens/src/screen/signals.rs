//! The signal flow: how one ingest job crosses the layers, in lanes on one axis, with what waits and what was tried again, in the
//! web client's order and words. What was read, which job shows and how it all stands is the state's.
//!
//! All of it is one layout of what the page has in the view, which scrolls as one. What is said of a lane stands in one list of
//! [parts](LanePart), which the page is declared from and which is laid out.

use super::body::VIEW;
use super::page::Leave;
use super::view::Banner;
use super::{Command, Id, LanePart, Region, Screen};
use crate::Feed;
use mikoshi_domain::signals::{Lane, LaneKind, duration_text};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::signals::{Chart, Shown};
use native_components::layout::{Align, Part, Room};
use native_components::{Body, Contents, Layout, Theme, Track, Waterfall, hint_all, line, said};
use native_interface::aria::Role;
use native_interface::{Control, Text};
use native_surface::{Rect, Style};
use native_view::{Page, Ui, width_inside};

/// How wide the choice of a job is, in em: whatever its jobs are called, as the web client's.
pub(super) const JOBS: f32 = 30.0;

/// How wide what is said of the read is at least, in em, beside that choice or else under it.
const STANDING: f32 = 24.0;
/// How much of that the count of the events has at least, so that it goes under what is long.
const COUNTED: f32 = 8.0;

/// What is said of a lane, in order.
fn parts_of(lane: &Lane<'_>, chart: &Chart<'_>) -> Vec<(LanePart, String)> {
    let summary = [Some(lane.summary.clone()), lane.let_go_text()];
    let summary: Vec<_> = summary.into_iter().flatten().collect();
    let summary: Vec<_> = summary.into_iter().filter(|it| !it.is_empty()).collect();
    let parts = [
        (LanePart::Name, lane.kind.to_string()),
        (LanePart::Track, chart.axis.when_text(lane)),
        (LanePart::Summary, summary.join(", ")),
    ];
    let parts = parts.into_iter();
    parts.filter(|(_, said)| !said.is_empty()).collect()
}

/// What stands on a lane's track.
fn track_of(lane: &Lane<'_>, chart: &Chart<'_>) -> Track {
    let bars = lane.bars().map(|bar| {
        let (from, to) = chart.axis.span(&bar);
        (from as f32, to as f32, bar.is_open())
    });
    let ticks = lane.ticks().map(|at| chart.axis.place(at) as f32);
    Track {
        bars: bars.collect(),
        ticks: ticks.collect(),
    }
}

impl<F: Feed> Screen<F> {
    /// What shows now, where the view is this one.
    fn flowing(&self) -> Option<Shown<'_>> {
        self.feed.state().signals_at(self.now)
    }

    /// What one of the lines over the lanes says, and as what.
    pub(super) fn signals_said(&self, region: Region) -> (String, Role) {
        let Some((view, shown)) = self.feed.state().signals().zip(self.flowing()) else {
            return (String::new(), Role::Text);
        };
        let said = match region {
            Region::Reading => return (view.standing(), Role::Status),
            Region::Counted => {
                let gone = view.flow().jobs_let_go_text();
                let said: Vec<_> = [Some(view.counted()), gone].into_iter().flatten().collect();
                said.join("; ")
            }
            Region::File => {
                let name = shown.job.map(|job| job.name().into_owned());
                name.unwrap_or_default()
            }
            Region::Queue => shown.pressure.queue_text(),
            Region::Retries => shown.pressure.retries_text(),
            _ => String::new(),
        };
        (said, Role::Text)
    }

    /// What more there is to say of the file that shows, by which two jobs of one file are told apart.
    pub(super) fn signals_which(&self) -> Option<String> {
        Some(self.flowing()?.job?.which())
    }

    /// Declares them: how the read stands under the choice of a job, and then the job's lanes.
    pub(super) fn declare_signals(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let (tools, again) = self.before(controls, |id| *id == Id::View(InView::Reload));
        self.declare_controls(page, tools, leave);
        self.declare_said(page, [(Region::Reading, true), (Region::Counted, true)]);
        self.declare_controls(page, again, leave);
        let Some(shown) = self.flowing() else { return };
        // Without a job the choice of one says so.
        let has_job = shown.job.is_some();
        let lines = [
            (Region::File, has_job),
            (Region::Queue, true),
            (Region::Retries, true),
        ];
        self.declare_said(page, lines);
        let Some(chart) = &shown.chart else { return };
        let whole = Control::inert(shown.title(), Role::Group);
        page.open(Id::Region(Region::Lanes), whole, Vec::new());
        for lane in &chart.waterfall.lanes {
            let parts = parts_of(lane, chart).into_iter().map(|(part, said)| {
                let id = Id::Region(Region::LanePart(lane.kind, part));
                (id, Text::from(said))
            });
            page.text(Id::Region(Region::Lane(lane.kind)), parts);
        }
        page.close();
    }

    /// Shows the view, with what holds atop it at its top: that scrolls with the rest.
    pub(super) fn signals(&mut self, ui: &mut Ui<'_, Id>, view: Rect, banners: &[Banner]) {
        let theme = self.theme.clone();
        let mut body = std::mem::replace(&mut self.here.scrolled, Body::new(VIEW));
        let own = &*self;
        let main = Id::Region(Region::View);
        ui.place(&main, view);
        let shown = own.flowing();
        let chart = shown.as_ref().and_then(|it| it.chart.as_ref());
        let axis: Vec<_> = chart.map_or(Vec::new(), |chart| {
            let labels = chart.axis.labels().into_iter();
            labels
                .map(|at| (chart.axis.place_of(at) as f32, duration_text(at)))
                .collect()
        });
        let lane = |kind: &LaneKind| {
            let chart = chart?;
            let lanes = &chart.waterfall.lanes;
            let lane = lanes.iter().find(|it| it.kind == *kind)?;
            Some(track_of(lane, chart))
        };
        let inner = width_inside(view.width()) - 2.0 * theme.space.s;
        let parts = own.signals_parts(ui, &theme, inner, banners);
        let size = |ui: &mut Ui<'_, Id>, id: &Id, room: Room| {
            ui.control(id)?;
            // As wide as there is room for, or as it would like to be.
            Some(own.size(ui, id, room.width().min(inner)))
        };
        let paint = |ui: &mut Ui<'_, Id>, id: &Id, place: Rect| match id {
            Id::Region(Region::Axis) => Waterfall::axis(ui, &theme, place, &axis),
            Id::Region(Region::Lane(_)) => Waterfall::lane(ui.backend, &theme, place),
            Id::Region(Region::LanePart(kind, LanePart::Track)) => {
                let track = lane(kind).unwrap_or_default();
                Waterfall::track(ui.backend, &theme, place, &axis, &track);
                if track != Track::default() {
                    hint_all(ui, &theme, id, place);
                }
            }
            Id::Region(region) if let Some(style) = own.line_style(*region) => {
                let said = own.signals_said(*region).0;
                line(ui, &theme, (id, &said), (place, style));
            }
            Id::Region(region @ (Region::Unreachable | Region::ReadOnly | Region::Altered)) => {
                let banner = banners.iter().find(|it| it.is_of(*region));
                own.show_banners(ui, banner, (place, view));
            }
            // Its banner shows it.
            Id::View(InView::Undo) => {}
            Id::View(_) => own.put(ui, id, place),
            _ => {}
        };
        let layout = Layout {
            parts,
            size: &size,
            paint: &paint,
        };
        body.lay(ui, &theme, (&main, view), layout);
        // At rest nothing asks for a frame: only a wait that is counted does, and a bar that grows with it.
        if let Some(stays) = shown.and_then(|it| it.stays) {
            ui.backend.wake_after(stays);
        }
        self.here.scrolled = body;
    }

    /// How a line looks that is one line whatever it says, so that nothing under it moves as events come and seconds pass. All
    /// of it is its hint where it is cut.
    fn line_style(&self, region: Region) -> Option<Style> {
        let theme = &self.theme;
        match region {
            Region::Counted | Region::Queue | Region::Retries => Some(theme.small(theme.muted)),
            Region::File => Some(theme.reading(theme.ink).weighing(theme.strong)),
            _ => None,
        }
    }

    fn signals_parts(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
        banners: &[Banner],
    ) -> Part<Id> {
        let page = Contents::of(ui, &Id::Region(Region::View));
        let has = |id: &Id| page.ids().contains(id);
        let one = |it: InView| {
            let id = Id::View(it);
            has(&id).then(|| Part::named(id))
        };
        let quiet = theme.small(theme.muted);
        let space = theme.space;
        // One line high, whether the page has it now or not.
        let line = |region: Region| {
            let id = Id::Region(region);
            let high = self.line_style(region).map_or(0.0, |it| it.line.ceil());
            let own = has(&id).then(|| Part::sized(id, (0.0, high)));
            Part::column().height(high).with(own)
        };
        let banners = banners.iter().map(|it| it.part(width, space.xs));
        let head = Part::row().gap(space.xs).align_items(Align::Center);
        let head = head.with([
            Part::column().flex_share(1.0).with(one(InView::Top)),
            Part::column().shrink(0.0).with(one(InView::Events)),
        ]);
        let choice = Part::row().wrap().gap(space.s).row_gap(space.xs2);
        let choice = choice
            .align_items(Align::Center)
            .with(one(InView::Job))
            .with([Part::row()
                .wrap()
                .gap(space.s)
                .row_gap(0.0)
                .grow(1.0)
                .width(theme.em(STANDING).min(width))
                .with([
                    said(ui, &Id::Region(Region::Reading), quiet),
                    line(Region::Counted)
                        .flex_share(1.0)
                        .min_width(theme.em(COUNTED)),
                ])])
            .with(one(InView::Reload));
        let file = line(Region::File);
        let pressure = Part::column().with([line(Region::Queue), line(Region::Retries)]);
        let rows = [head, choice, file, pressure];
        let lanes = Id::Region(Region::Lanes);
        let lanes = has(&lanes).then(|| self.lanes(ui, theme, width).key(lanes));
        let rows = Part::column().gap(space.s).with(rows).with(lanes);
        Part::column()
            .padding(space.s, space.xs)
            .with(banners)
            .with([rows])
    }

    fn lanes(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Part<Id> {
        let page = Contents::of(ui, &Id::Region(Region::Lanes));
        let lane = |id: &Id| {
            let Id::Region(Region::Lane(kind)) = id else {
                return None;
            };
            let part = |it| Id::Region(Region::LanePart(*kind, it));
            Some(native_components::Lane {
                whole: id.clone(),
                name: part(LanePart::Name),
                track: part(LanePart::Track),
                summary: Some(part(LanePart::Summary)).filter(|it| page.ids().contains(it)),
            })
        };
        let lanes: Vec<_> = page.ids().iter().filter_map(lane).collect();
        Waterfall::new(width).parts(ui, theme, Id::Region(Region::Axis), &lanes)
    }
}
