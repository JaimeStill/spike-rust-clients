//! What the events of one job add up to.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::time::Duration;

use super::contents::Made;
use super::signal::{About, JobId, Layer, Signal};
use super::waterfall::{Bar, Bars, LANE_BARS, Lane, LaneKind, Waterfall, duration_text};
use crate::digest::Sha256;
use crate::time::{Timestamp, Zone};

/// How many attempts of one job are kept, the latest of them. Bunrei makes a few.
const ATTEMPTS: usize = 64;

/// A job, for a list of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Job<'a> {
    /// What names it.
    pub id: &'a JobId,
    /// Its file's name, where one is known.
    pub file: Option<&'a str>,
    /// Its content, where an event says.
    pub content: Option<Sha256>,
    /// When it started, as far as was read: the time of its earliest event.
    pub start: Timestamp,
}

impl Job<'_> {
    /// What it is called: its file's name, or the beginning of its content's digest, or that of its own id.
    pub fn name(&self) -> Cow<'_, str> {
        match (self.file, self.content) {
            (Some(file), _) => Cow::Borrowed(file),
            (None, Some(content)) => {
                let digest = content.to_string();
                Cow::Owned(format!("content {}", &digest[..12]))
            }
            (None, None) => {
                let short: String = self.id.as_str().chars().take(8).collect();
                Cow::Owned(format!("job {short}"))
            }
        }
    }

    /// What it is in a list: its name, and when it started by a clock in `zone`.
    pub fn option(&self, zone: &Zone) -> String {
        let start = self.start.local(zone).in_words_to_the_second();
        format!("{} \u{b7} {start}", self.name())
    }
}

/// A job as its events have come.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Track {
    content: Option<Sha256>,
    queued_name: Option<String>,
    start: Option<Timestamp>,
    queued: Option<Timestamp>,
    started: Option<Timestamp>,
    /// Whether an attempt began, which can be known without when.
    is_started: bool,
    is_over: bool,
    /// Its number among all the events of jobs, which says when it was heard of last.
    heard: u64,
    docproc: Option<Bar>,
    docinfer: Option<Bar>,
    calls: Calls,
    batches: Batches,
    relay: Relay,
    has_making: bool,
    attempts: BTreeMap<u32, Attempt>,
    tried: u64,
    /// The earliest and the latest time that a lane has.
    reach: Option<(Timestamp, Timestamp)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Attempt {
    started: Option<Timestamp>,
    failed: Option<Timestamp>,
    replica: Option<String>,
}

/// An attempt after the first that began, or one that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Tried {
    pub(super) attempt: u32,
    pub(super) has_failed: bool,
}

impl Track {
    pub(super) fn take(&mut self, signal: &Signal, at: Timestamp, heard: u64) {
        self.heard = heard;
        self.content = self.content.or(signal.content);
        let time = signal.time;
        if let Some(time) = time {
            self.start = Some(self.start.map_or(time, |start| start.min(time)));
            self.arrive(Bar::closed(time, at.max(time)));
            let layer = match signal.layer {
                Some(Layer::Docproc) => Some(&mut self.docproc),
                Some(Layer::Docinfer) => Some(&mut self.docinfer),
                None => None,
            };
            if let Some(span) = layer {
                let own = span.get_or_insert(Bar::closed(time, time));
                own.from = own.from.min(time);
                own.to = own.to.max(Some(time));
            }
        }
        match &signal.about {
            About::Queued(name) => {
                self.queued_name = self.queued_name.take().or_else(|| name.clone());
                self.queued = earliest(self.queued, time);
            }
            About::Started(attempt, replica) => {
                self.is_started = true;
                self.started = earliest(self.started, time);
                self.attempt(*attempt, |attempt| {
                    attempt.started = attempt.started.or(time);
                    attempt.replica = attempt.replica.take().or_else(|| replica.clone());
                });
            }
            About::AttemptFailed(attempt) => {
                self.attempt(*attempt, |attempt| attempt.failed = attempt.failed.or(time));
            }
            About::Over => self.is_over = true,
            About::Inferred(Some(took)) => {
                if let Some(to) = time
                    && let Some(from) = to.before(*took)
                {
                    let call = Bar::closed(from, to);
                    self.reach(call);
                    self.calls.put(call, *took);
                }
            }
            About::Batch(number) => self.batches.make(*number, time),
            About::Committed(number) => self.batches.commit(*number, time),
            About::Inferred(None) | About::Made(_) | About::Item(_) | About::Other => {}
        }
    }

    /// Takes how long the news of its item took, which belongs to no job by itself.
    pub(super) fn take_making(&mut self, made: &Made) {
        if !self.has_making
            && let Some(bar) = made.bar
        {
            self.has_making = true;
            self.arrive(bar);
        }
    }

    fn arrive(&mut self, bar: Bar) {
        self.reach(bar);
        self.relay.put(bar);
    }

    fn reach(&mut self, bar: Bar) {
        let to = bar.to.unwrap_or(bar.from);
        let (from, latest) = self.reach.unwrap_or((bar.from, to));
        self.reach = Some((from.min(bar.from), latest.max(to)));
    }

    /// Changes what is known of an attempt. One without a number can't be told from the others.
    fn attempt(&mut self, number: Option<u32>, change: impl FnOnce(&mut Attempt)) {
        let Some(number) = number else {
            return;
        };
        let attempt = self.attempts.entry(number).or_default();
        let count = |attempt: &Attempt| tried_by(number, attempt).count();
        let before = count(attempt);
        change(attempt);
        self.tried += u64::try_from(count(attempt) - before).unwrap_or_default();
        if self.attempts.len() > ATTEMPTS {
            self.attempts.pop_first();
        }
    }

    pub(super) fn content(&self) -> Option<Sha256> {
        self.content
    }

    pub(super) fn queued_name(&self) -> Option<&str> {
        self.queued_name.as_deref()
    }

    pub(super) fn start(&self) -> Option<Timestamp> {
        self.start
    }

    pub(super) fn is_over(&self) -> bool {
        self.is_over
    }

    pub(super) fn heard(&self) -> u64 {
        self.heard
    }

    /// Since when it waits in the queue, while it does.
    pub(super) fn waits_since(&self) -> Option<Timestamp> {
        self.queued.filter(|_| !self.is_started && !self.is_over)
    }

    /// The attempts after the first, and those that failed, each with when.
    pub(super) fn tried(&self) -> impl Iterator<Item = (Timestamp, Tried)> {
        let each = self.attempts.iter();
        each.flat_map(|(&number, attempt)| tried_by(number, attempt))
    }

    /// How many of those there were, with the ones that aren't kept.
    pub(super) fn tried_in_all(&self) -> u64 {
        self.tried
    }

    pub(super) fn replica(&self, attempt: u32) -> Option<&str> {
        self.attempts.get(&attempt)?.replica.as_deref()
    }

    /// How many bars and ticks it has.
    pub(super) fn bars(&self) -> usize {
        self.calls.bars.kept.len() + self.batches.each.len() + self.relay.bars.kept.len()
    }

    pub(super) fn waterfall(&self, upload: Option<Bar>) -> Option<Waterfall<'_>> {
        let (origin, latest) = self.reach?;
        let queue = match (self.queued, self.started) {
            (Some(from), Some(to)) => (from <= to).then(|| Bar::closed(from, to)),
            _ => self.waits_since().map(|from| Bar { from, to: None }),
        };
        let own = [
            Lane::of_one(LaneKind::Queue, queue),
            Lane::of_one(LaneKind::Docproc, self.docproc),
            Lane::of_one(LaneKind::Docinfer, self.docinfer),
            Lane::of_many(
                LaneKind::ModelCalls,
                &self.calls.bars,
                self.calls.to_string(),
            ),
            Lane {
                summary: self.batches.summary(),
                let_go: self.batches.let_go,
                batches: Some(&self.batches),
                ..Lane::of_one(LaneKind::BatchCommit, None)
            },
            Lane::of_many(LaneKind::Relay, &self.relay.bars, self.relay.summary()),
        ];
        let of_upload = upload.map(|bar| Lane::of_one(LaneKind::Upload, Some(bar)));
        Some(Waterfall {
            origin: upload.map_or(origin, |bar| origin.min(bar.from)),
            latest: latest.max(upload.and_then(|bar| bar.to).unwrap_or(latest)),
            lanes: of_upload.into_iter().chain(own).collect(),
        })
    }
}

fn tried_by(number: u32, attempt: &Attempt) -> impl Iterator<Item = (Timestamp, Tried)> + use<> {
    let tried = |has_failed| {
        move |at| {
            let attempt = number;
            (
                at,
                Tried {
                    attempt,
                    has_failed,
                },
            )
        }
    };
    let again = attempt.started.filter(|_| number > 1).map(tried(false));
    let failed = attempt.failed.map(tried(true));
    again.into_iter().chain(failed)
}

fn earliest(one: Option<Timestamp>, other: Option<Timestamp>) -> Option<Timestamp> {
    one.into_iter().chain(other).min()
}

/// The answers of models.
#[derive(Debug, Clone, Default, PartialEq)]
struct Calls {
    bars: Bars,
    count: u64,
    total: Duration,
}

impl Calls {
    fn put(&mut self, call: Bar, took: Duration) {
        self.bars.put(call);
        self.count += 1;
        self.total = self.total.saturating_add(took);
    }
}

impl std::fmt::Display for Calls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let calls = match self.count {
            0 => return Ok(()),
            1 => "call",
            _ => "calls",
        };
        write!(
            f,
            "{} {calls}, {} total",
            self.count,
            duration_text(self.total)
        )
    }
}

/// The batches, by their numbers, which a batch and its commit share.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Batches {
    each: BTreeMap<Number, Batch>,
    let_go: u64,
    committed: u64,
    total: Duration,
}

/// What tells a batch from the others. One whose event gives no number has its own place, and no commit finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Number {
    Missing(u64),
    Given(u64),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Batch {
    made: Option<Timestamp>,
    committed: Option<Timestamp>,
}

impl Batch {
    fn bar(&self) -> Option<Bar> {
        let (from, to) = (self.made?, self.committed?);
        (from <= to).then(|| Bar::closed(from, to))
    }
}

impl Batches {
    fn make(&mut self, number: Option<u64>, time: Option<Timestamp>) {
        // As many as came before it: with one let go of for each beyond the limit, no two get the same.
        let missing = u64::try_from(self.each.len()).unwrap_or(u64::MAX);
        let missing = Number::Missing(missing.saturating_add(self.let_go));
        let number = number.map_or(missing, Number::Given);
        self.change(number, |batch| batch.made = batch.made.or(time));
    }

    fn commit(&mut self, number: Option<u64>, time: Option<Timestamp>) {
        if let Some(number) = number {
            self.change(Number::Given(number), |batch| {
                batch.committed = batch.committed.or(time);
            });
        }
    }

    fn change(&mut self, number: Number, change: impl FnOnce(&mut Batch)) {
        let batch = self.each.entry(number).or_default();
        let was_whole = batch.bar().is_some();
        change(batch);
        if let Some(Bar { from, to: Some(to) }) = batch.bar().filter(|_| !was_whole) {
            self.committed += 1;
            self.total = self.total.saturating_add(to.since(from));
        }
        if self.each.len() > LANE_BARS {
            self.each.pop_first();
            self.let_go += 1;
        }
    }

    fn summary(&self) -> String {
        if self.committed == 0 {
            return String::new();
        }
        let average = self.total.div_f64(self.committed as f64);
        format!("avg {}", duration_text(average))
    }

    pub(super) fn bars(&self) -> impl Iterator<Item = Bar> {
        self.each.values().filter_map(Batch::bar)
    }

    pub(super) fn ticks(&self) -> impl Iterator<Item = Timestamp> {
        let whole = |batch: &&Batch| batch.bar().is_none();
        self.each.values().filter(whole).filter_map(|it| it.made)
    }
}

/// Its events on their way here.
#[derive(Debug, Clone, Default, PartialEq)]
struct Relay {
    bars: Bars,
    /// How long each of the bars is, the shortest first.
    sorted: Vec<Duration>,
}

impl Relay {
    fn put(&mut self, bar: Bar) {
        let length = |bar: Bar| bar.to.unwrap_or(bar.from).since(bar.from);
        let place = |sorted: &[Duration], length| sorted.partition_point(|it| *it < length);
        let took = length(bar);
        self.sorted.insert(place(&self.sorted, took), took);
        if let Some(gone) = self.bars.put(bar) {
            let gone = place(&self.sorted, length(gone));
            self.sorted.remove(gone);
        }
    }

    /// The value that this many hundredths of them don't pass, by the nearest rank.
    fn percentile(&self, hundredths: usize) -> Option<Duration> {
        let rank = (self.sorted.len() * hundredths).div_ceil(100);
        self.sorted.get(rank.checked_sub(1)?).copied()
    }

    fn summary(&self) -> String {
        let (Some(half), Some(most)) = (self.percentile(50), self.percentile(95)) else {
            return String::new();
        };
        let of = match self.bars.let_go {
            0 => String::new(),
            _ => format!(" of the latest {LANE_BARS}"),
        };
        format!(
            "p50 {}, p95 {}{of}",
            duration_text(half),
            duration_text(most)
        )
    }
}
