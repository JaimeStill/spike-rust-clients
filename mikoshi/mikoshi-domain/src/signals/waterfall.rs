//! A job's lanes on the axis they share: which bars and ticks each has, and where on the axis one stands.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use super::job::Batches;
use crate::time::Timestamp;

/// How many bars a lane keeps: twice the events of the largest job of a service of our own, and more than a screen has
/// columns for.
pub const LANE_BARS: usize = 4_096;

/// The shortest time an axis spans, so that one with nothing on it has ticks.
const SHORTEST: Duration = Duration::from_secs(1);

/// The most intervals between an axis' ticks.
const INTERVALS: u32 = 4;

/// Something that took time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    /// When it began.
    pub from: Timestamp,
    /// When it ended, or `None` while it goes on: it ends now, and grows.
    pub to: Option<Timestamp>,
}

impl Bar {
    pub(super) fn closed(from: Timestamp, to: Timestamp) -> Self {
        Self { from, to: Some(to) }
    }

    /// Whether it goes on.
    pub fn is_open(&self) -> bool {
        self.to.is_none()
    }

    /// How long it took, or has taken by `now`.
    pub fn lasts(&self, now: Timestamp) -> Duration {
        self.to.unwrap_or(now).since(self.from)
    }
}

/// The bars of one lane, the oldest of which go when there are too many.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Bars {
    pub(super) kept: VecDeque<Bar>,
    pub(super) let_go: u64,
}

impl Bars {
    /// Puts one at the end, and gives the one that has to go for it.
    pub(super) fn put(&mut self, bar: Bar) -> Option<Bar> {
        self.kept.push_back(bar);
        let goes = self.kept.len() > LANE_BARS;
        let gone = goes.then(|| self.kept.pop_front()).flatten();
        self.let_go += u64::from(gone.is_some());
        gone
    }
}

/// How a job crossed the layers.
#[derive(Debug, Clone, PartialEq)]
pub struct Waterfall<'a> {
    /// Where the axis has its zero: the earliest time of any lane.
    pub origin: Timestamp,
    /// The lanes, from the top.
    pub lanes: Vec<Lane<'a>>,
    pub(super) latest: Timestamp,
}

impl Waterfall<'_> {
    /// Whether a bar grows as time goes by, so that it has to be drawn again without an event.
    pub fn is_open(&self) -> bool {
        self.lanes
            .iter()
            .any(|lane| lane.one.is_some_and(|bar| bar.is_open()))
    }

    /// The axis at `now`: from the origin to the latest time of any lane, and a second at the least.
    pub fn axis(&self, now: Timestamp) -> Axis {
        let latest = if self.is_open() {
            self.latest.max(now)
        } else {
            self.latest
        };
        Axis {
            origin: self.origin,
            range: latest.since(self.origin).max(SHORTEST),
            now,
        }
    }
}

/// What a lane is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LaneKind {
    /// This client's upload of the file, until the item was made. Only a job of such an upload has it.
    Upload,
    /// The wait in the queue.
    Queue,
    /// Reading the file.
    Docproc,
    /// Making its text searchable.
    Docinfer,
    /// Each answer of a model.
    ModelCalls,
    /// Each batch until it was committed, or a tick where that wasn't heard.
    BatchCommit,
    /// Each event until it arrived here.
    Relay,
}

impl fmt::Display for LaneKind {
    /// What the lane is called.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Upload => "upload",
            Self::Queue => "queue",
            Self::Docproc => "docproc",
            Self::Docinfer => "docinfer",
            Self::ModelCalls => "model calls",
            Self::BatchCommit => "batch commit",
            // The web client's says "relay to browser".
            Self::Relay => "relay to client",
        })
    }
}

/// One lane.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane<'a> {
    /// What it is of. Its text is the lane's name.
    pub kind: LaneKind,
    /// What its bars come to, such as "2 calls, 200ms total". Empty where there is nothing to say.
    pub summary: String,
    /// How many of its oldest bars and ticks aren't here, for there being too many.
    pub let_go: u64,
    pub(super) one: Option<Bar>,
    pub(super) many: Option<&'a VecDeque<Bar>>,
    pub(super) batches: Option<&'a Batches>,
}

impl<'a> Lane<'a> {
    pub(super) fn of_one(kind: LaneKind, one: Option<Bar>) -> Self {
        Self {
            kind,
            summary: String::new(),
            let_go: 0,
            one,
            many: None,
            batches: None,
        }
    }

    pub(super) fn of_many(kind: LaneKind, bars: &'a Bars, summary: String) -> Self {
        Self {
            summary,
            let_go: bars.let_go,
            many: Some(&bars.kept),
            ..Self::of_one(kind, None)
        }
    }

    /// What is said of the bars and ticks that aren't here, where there are any.
    pub fn let_go_text(&self) -> Option<String> {
        (self.let_go > 0).then(|| format!("{} earlier not shown", self.let_go))
    }

    /// Its bars.
    pub fn bars(&self) -> impl Iterator<Item = Bar> + 'a {
        let many = self.many.into_iter().flatten().copied();
        let batches = self.batches.into_iter().flat_map(Batches::bars);
        self.one.into_iter().chain(many).chain(batches)
    }

    /// Its ticks: what happened at one moment.
    pub fn ticks(&self) -> impl Iterator<Item = Timestamp> + 'a {
        self.batches.into_iter().flat_map(Batches::ticks)
    }
}

/// The time that a waterfall's lanes share, from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Axis {
    origin: Timestamp,
    range: Duration,
    now: Timestamp,
}

impl Axis {
    /// How long it spans.
    pub fn range(&self) -> Duration {
        self.range
    }

    /// Where its labels stand, as times from its beginning: zero, and each multiple of the smallest step in a person's
    /// units that leaves no more than four intervals. [`duration_text`] says each, and [`Self::place_of`] places it.
    pub fn labels(&self) -> Vec<Duration> {
        const SECOND: u64 = 1_000;
        const MINUTE: u64 = 60 * SECOND;
        const HOUR: u64 = 60 * MINUTE;
        const DAY: u64 = 24 * HOUR;
        // The range is a second at the least, so no step shorter than these leaves few enough intervals.
        const STEPS: [u64; 19] = [
            500,
            SECOND,
            2 * SECOND,
            5 * SECOND,
            10 * SECOND,
            15 * SECOND,
            30 * SECOND,
            MINUTE,
            2 * MINUTE,
            5 * MINUTE,
            10 * MINUTE,
            15 * MINUTE,
            30 * MINUTE,
            HOUR,
            2 * HOUR,
            3 * HOUR,
            6 * HOUR,
            12 * HOUR,
            DAY,
        ];
        let fits = |step: &Duration| self.range < *step * (INTERVALS + 1);
        let step = STEPS.into_iter().map(Duration::from_millis).find(fits);
        let step = step.unwrap_or_else(|| {
            let days = self
                .range
                .as_millis()
                .div_ceil(u128::from(DAY) * u128::from(INTERVALS));
            Duration::from_millis(DAY) * u32::try_from(days).unwrap_or(u32::MAX)
        });
        let each = (0..=INTERVALS).map(|count| step * count);
        each.take_while(|at| *at <= self.range).collect()
    }

    /// Where a time from its beginning is, from 0 at its left end to 1 at its right.
    pub fn place_of(&self, from_origin: Duration) -> f64 {
        from_origin.div_duration_f64(self.range).min(1.0)
    }

    /// Where a moment is.
    pub fn place(&self, at: Timestamp) -> f64 {
        self.place_of(at.since(self.origin))
    }

    /// When what is in a lane was, in words, for whoever can't see where it stands: "from 60ms to 260ms", both counted from
    /// the axis' beginning. Of one bar it says first how long that is. Of what goes on it doesn't, so that it is the same until something happens.
    pub fn when_text(&self, lane: &Lane<'_>) -> String {
        let text = |at: Timestamp| duration_text(at.since(self.origin));
        let ends = lane.bars().map(|bar| (bar.from, bar.to));
        let ticks = lane.ticks().map(|at| (at, Some(at)));
        // What goes on ends after all that has ended.
        let both = |one: (Timestamp, Option<Timestamp>), other: (Timestamp, Option<Timestamp>)| {
            let to = one.1.zip(other.1).map(|(one, other)| one.max(other));
            (one.0.min(other.0), to)
        };
        let one = lane.bars().next().filter(|_| lane.bars().count() == 1);
        let lasts = one.and_then(|bar| Some(duration_text(bar.to?.since(bar.from))));
        let lasts = lasts.filter(|_| lane.ticks().next().is_none());
        match ends.chain(ticks).reduce(both) {
            None => "nothing".to_owned(),
            Some((from, None)) => format!("from {}, goes on", text(from)),
            Some((from, Some(to))) if from == to => format!("at {}", text(from)),
            Some((from, Some(to))) => {
                let when = format!("from {} to {}", text(from), text(to));
                lasts.map_or(when.clone(), |lasts| format!("{lasts}, {when}"))
            }
        }
    }

    /// Where a bar begins and ends. One that goes on ends now.
    pub fn span(&self, bar: &Bar) -> (f64, f64) {
        let to = bar.to.unwrap_or(self.now).max(bar.from);
        (self.place(bar.from), self.place(to))
    }
}

/// How long something took, in few letters: "<1ms", "340ms", "1.5s", "1m 30s".
pub fn duration_text(time: Duration) -> String {
    let ms = (time.as_micros() + 500) / 1_000;
    let tenths = (time.as_millis() + 50) / 100;
    match (ms, tenths) {
        (0, _) if !time.is_zero() => return "<1ms".to_owned(),
        (1..1_000, _) => return format!("{ms}ms"),
        (_, ..600) if !tenths.is_multiple_of(10) => {
            return format!("{}.{}s", tenths / 10, tenths % 10);
        }
        (_, ..600) => return format!("{}s", tenths / 10),
        _ => {}
    }
    let seconds = time.as_secs().max(60);
    let parts = [
        (seconds / 86_400, "d"),
        (seconds / 3_600 % 24, "h"),
        (seconds / 60 % 60, "m"),
        (seconds % 60, "s"),
    ];
    let parts = parts.into_iter().filter(|(count, _)| *count > 0);
    let parts: Vec<String> = parts
        .map(|(count, unit)| format!("{count}{unit}"))
        .collect();
    parts.join(" ")
}
