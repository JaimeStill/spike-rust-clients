//! How ingest jobs cross the architecture, as the relay's events tell it: what the signal-flow view shows.
//!
//! [`Events::signals`](crate::events::Events::signals) gives each event, and a [`Flow`] takes it with the moment it
//! arrived. The files here build that one type (C18): `signal` is an event as it was read, `log` the latest of them,
//! `job` what a job's own events add up to, `contents` which file each content is, `waterfall` a job's lanes
//! and their axis, and `pressure` what waits and what was tried again.
//!
//! # What it owns, derives, and keeps (C14)
//!
//! The flow owns what was read of the relay, and which job a person chose. Everything it answers was added up as each
//! event came, so an answer costs by what it holds and not by how many events there were: a view may ask at every frame.
//! It reads no clock. What depends on now, an open bar and a wait, is asked with the moment.
//!
//! It is handed two facts that it doesn't own: what the items read called a content ([`Flow::name_content`]), and this
//! client's uploads, with each [`Flow::waterfall`].
//!
//! # What it lets go of
//!
//! A relay can be left open for days, so there is a limit to each thing that is kept:
//!
//! | What | How much | What goes first |
//! |---|---|---|
//! | Events, for the log | [`KEPT_EVENTS`], or [`KEPT_BYTES`] | The oldest |
//! | One event's data | [`DATA_BYTES`] | All of it, and its length is kept |
//! | Jobs | [`KEPT_JOBS`], or [`KEPT_BARS`] in all | Those that are over, then those not heard of for longest, never the chosen one |
//! | One job's bars in a lane | [`LANE_BARS`] | The oldest |
//! | Attempts of one job | 64 | Those with the lowest numbers |
//! | Items made | [`KEPT_ITEMS`] | The oldest |
//!
//! What is counted stays true through it: how many events were read, how many retries there were, and how many calls a job
//! made and how long they took count what is gone too, and what counts only what is kept says so. A job is added up apart
//! from the log, so it loses nothing when its events leave that.
//!
//! The sizes are from this experiment's own service, read on 2026-12-24: 13,047 events of 5 days, 42.7 MB, 3.3 KB each on
//! average and the largest 108 KB; 215 jobs, half of them of 10 events or fewer, and the largest of 2,021.
//!
//! # What it is given
//!
//! Events come in any order, with any member missing. One counts for what it says: without a time it is in no lane, and
//! without a job in no job. What a job's event says is read by `ingest`, for the stages of an item too. The [`Feed`](crate::events::Feed) leaves out one that comes again, and nothing here does.

mod contents;
mod job;
mod log;
mod pressure;
mod signal;
mod waterfall;

pub use contents::KEPT_ITEMS;
pub use job::Job;
pub use log::{Arrival, KEPT_BYTES, KEPT_EVENTS, Log};
pub use pressure::{Pressure, Retry, Waiting};
pub use signal::{DATA_BYTES, Data, JobId, Signal};
pub use waterfall::{Axis, Bar, LANE_BARS, Lane, LaneKind, Waterfall, duration_text};

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

use crate::digest::Sha256;
use crate::entry::Entry;
use crate::id::ItemId;
use crate::ingest::Said;
use crate::time::Timestamp;
use contents::Contents;
use job::{Track, Tried};
use pressure::LISTED;

/// How many jobs are kept: over four times what a service of our own had in five days.
pub const KEPT_JOBS: usize = 1_000;

/// How many bars and ticks the jobs have together, of about 32 bytes each.
pub const KEPT_BARS: usize = 200_000;

/// What was read of the relay, added up as it came.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flow {
    log: Log,
    contents: Contents,
    jobs: HashMap<JobId, Track>,
    chosen: Option<JobId>,
    /// The number of the job heard of last, counted up with each event of a job.
    heard: u64,
    bars: usize,
    let_go: u64,
    retried: u64,
    index: Index,
}

/// The jobs in the orders they are asked in. Each entry is derived from one [`Track`], and changes with it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Index {
    /// By their start, the latest first.
    by_start: BTreeSet<(Reverse<Timestamp>, JobId)>,
    /// Those that wait, the one that waits longest first.
    waiting: BTreeSet<(Timestamp, JobId)>,
    /// Those that waited as events were missed.
    doubted: BTreeSet<JobId>,
    /// By what is let go of first: whether it is still going, and when it was heard of last.
    leaving: BTreeSet<(bool, u64, JobId)>,
    /// What was tried again, the latest first.
    tried: BTreeSet<(Reverse<Timestamp>, JobId, Tried)>,
}

impl Index {
    fn put(&mut self, id: &JobId, job: &Track) {
        if let Some(start) = job.start() {
            self.by_start.insert((Reverse(start), id.clone()));
        }
        if let Some(since) = job.waits_since() {
            self.waiting.insert((since, id.clone()));
        }
        if job.may_wait() {
            self.doubted.insert(id.clone());
        }
        self.leaving
            .insert((!job.is_over(), job.heard(), id.clone()));
        let tried = job.tried();
        self.tried
            .extend(tried.map(|(at, tried)| (Reverse(at), id.clone(), tried)));
    }

    fn take(&mut self, id: &JobId, job: &Track) {
        if let Some(start) = job.start() {
            self.by_start.remove(&(Reverse(start), id.clone()));
        }
        if let Some(since) = job.waits_since() {
            self.waiting.remove(&(since, id.clone()));
        }
        self.doubted.remove(id);
        self.leaving
            .remove(&(!job.is_over(), job.heard(), id.clone()));
        for (at, tried) in job.tried() {
            self.tried.remove(&(Reverse(at), id.clone(), tried));
        }
    }
}

/// Commands.
impl Flow {
    /// Takes the next event, which arrived at `at`. One that can't be read has its place in the log.
    pub fn take(&mut self, event: Entry<Signal, String>, at: Timestamp) {
        if let Ok(signal) = &event {
            self.follow(signal, at);
        }
        self.log.put(event, at);
    }

    /// Takes that events may have been missed. Of a job that waited until now, nobody knows any more whether it does.
    pub fn miss(&mut self) {
        let waiting = self.index.waiting.iter().map(|(_, id)| id.clone());
        for id in waiting.collect::<Vec<_>>() {
            self.change(&id, Track::miss);
        }
    }

    /// Says what the items call `content`, or that nothing is to be found, after which it is no more among the
    /// [unnamed](Self::unnamed).
    pub fn name_content(&mut self, content: Sha256, name: Option<String>) {
        self.contents.find(content, name);
    }

    /// Has the contents that nothing was found for be [unnamed](Self::unnamed) again, as when a person reads all again.
    pub fn look_again(&mut self) {
        self.contents.look_again();
    }

    /// Has `job` be the one that [shows](Self::shown) from now on, and says whether it is there to be chosen.
    pub fn choose(&mut self, job: &JobId) -> bool {
        let is_there = self.job(job).is_some();
        if is_there {
            self.chosen = Some(job.clone());
        }
        is_there
    }

    fn follow(&mut self, signal: &Signal, at: Timestamp) {
        if signal.said == Said::Made
            && let Some(item) = signal.item
            && let Some((content, made)) = self.contents.make(item, signal, at)
        {
            for id in self.contents.jobs_of(content) {
                self.change(&id, |job| job.take_making(&made));
            }
        }
        let Some(id) = &signal.job else {
            return;
        };
        self.heard += 1;
        let heard = self.heard;
        let known = |job: &Track| (job.content(), job.queued_name().is_some());
        let before = self.jobs.get(id).map(known);
        self.change(id, |job| job.take(signal, at, heard));
        if let Some(job) = self.jobs.get(id)
            && let Some(content) = job.content()
            && before != Some(known(job))
        {
            let queued = job.queued_name().map(str::to_owned);
            if let Some(made) = self.contents.belong(content, id, queued) {
                self.change(id, |job| job.take_making(&made));
            }
        }
        while self.jobs.len() > KEPT_JOBS || (self.bars > KEPT_BARS && self.jobs.len() > 1) {
            let mut leaving = self.index.leaving.iter().map(|(.., id)| id);
            let goes = leaving.find(|&id| Some(id) != self.chosen.as_ref());
            let Some(id) = goes.cloned() else {
                break;
            };
            self.let_go(&id);
        }
    }

    fn change(&mut self, id: &JobId, change: impl FnOnce(&mut Track)) {
        let job = self.jobs.entry(id.clone()).or_default();
        self.index.take(id, job);
        let (bars, tried) = (job.bars(), job.tried_in_all());
        change(job);
        self.bars = self.bars - bars + job.bars();
        self.retried += job.tried_in_all() - tried;
        self.index.put(id, job);
    }

    fn let_go(&mut self, id: &JobId) {
        if let Some(job) = self.jobs.remove(id) {
            self.index.take(id, &job);
            self.bars -= job.bars();
            self.let_go += 1;
            if let Some(content) = job.content() {
                self.contents.leave(content, id);
            }
        }
    }
}

/// Queries.
impl Flow {
    /// The latest events, each with when it arrived.
    pub fn log(&self) -> &Log {
        &self.log
    }

    /// The jobs, the latest to start first. One that no event gives a time for isn't among them.
    pub fn jobs(&self) -> impl Iterator<Item = Job<'_>> {
        let ids = self.index.by_start.iter().map(|(_, id)| id);
        ids.filter_map(|id| self.job(id))
    }

    /// How many [jobs](Self::jobs) there are.
    pub fn job_count(&self) -> usize {
        self.index.by_start.len()
    }

    /// How many jobs were let go of, for there being too many.
    pub fn jobs_let_go(&self) -> u64 {
        self.let_go
    }

    /// One job.
    pub fn job(&self, id: &JobId) -> Option<Job<'_>> {
        let (id, job) = self.jobs.get_key_value(id)?;
        Some(Job {
            id,
            file: self.file_of_job(job),
            content: job.content(),
            start: job.start()?,
            is_from_its_middle: !job.was_queued(),
            is_cancelled: job.is_cancelled(),
        })
    }

    /// The job that shows: the one a person [chose](Self::choose), or else the latest to start.
    pub fn shown(&self) -> Option<Job<'_>> {
        let chosen = self.chosen.as_ref().and_then(|id| self.job(id));
        chosen.or_else(|| self.jobs().next())
    }

    /// Whether a person chose the job that shows.
    pub fn is_chosen(&self) -> bool {
        self.chosen.is_some()
    }

    /// The lanes of `job`. `uploads` are the items that this client's own uploads became, each with when its upload began.
    pub fn waterfall(
        &self,
        job: &JobId,
        uploads: impl IntoIterator<Item = (ItemId, Timestamp)>,
    ) -> Option<Waterfall<'_>> {
        let job = self.jobs.get(job)?;
        let own = |(item, began): (ItemId, Timestamp)| {
            let made = self.contents.made(item, job.content()?)?;
            Some(Bar::closed(began, made.max(began)))
        };
        job.waterfall(uploads.into_iter().find_map(own))
    }

    /// What waits at `now`, and what was tried again.
    pub fn pressure(&self, now: Timestamp) -> Pressure<'_> {
        let oldest = self.index.waiting.first();
        let oldest = oldest.and_then(|(since, id)| {
            Some(Waiting {
                job: self.job(id)?,
                since: *since,
                wait: now.since(*since),
            })
        });
        let latest = self.index.tried.iter().take(LISTED);
        let latest = latest.filter_map(|(Reverse(at), id, tried)| {
            Some(Retry {
                job: self.job(id)?,
                attempt: tried.attempt,
                has_failed: tried.has_failed,
                replica: self.jobs.get(id)?.replica(tried.attempt),
                at: *at,
            })
        });
        Pressure {
            waiting: self.index.waiting.len(),
            doubted: self.index.doubted.len(),
            oldest,
            retries: self.retried,
            latest: latest.collect(),
        }
    }

    /// The name of the file an event is about, where one is known: the item's it made or names, its job's, or its
    /// content's.
    pub fn file_of<'a>(&'a self, signal: &'a Signal) -> Option<&'a str> {
        if let Some(item) = signal.item {
            let own = signal.made_name.as_deref();
            return own.or_else(|| self.contents.item_name(item));
        }
        let job = signal.job.as_ref().and_then(|id| self.jobs.get(id));
        let of_job = job.and_then(|job| self.file_of_job(job));
        of_job.or_else(|| self.contents.name(signal.content?))
    }

    /// What a row of the log says an event is about: its subject, after the name of the [file](Self::file_of) where one is
    /// known.
    pub fn subject_of<'a>(&'a self, signal: &'a Signal) -> Option<Cow<'a, str>> {
        match (self.file_of(signal), signal.subject.as_deref()) {
            (Some(file), Some(subject)) => Some(Cow::Owned(format!("{file} \u{b7} {subject}"))),
            (one, other) => one.or(other).map(Cow::Borrowed),
        }
    }

    /// The contents of jobs that no file's name is known for yet and that nobody has looked for, each once.
    pub fn unnamed(&self) -> impl Iterator<Item = Sha256> {
        self.contents.unnamed()
    }

    /// How many events were read, and how many of them are kept where that isn't all, as in "7214 events read, the
    /// latest 5000 kept".
    pub fn counted(&self) -> String {
        let (read, kept) = (self.log.read(), self.log.len());
        let events = if read == 1 { "event" } else { "events" };
        let is_all = u64::try_from(kept).is_ok_and(|kept| kept == read);
        if is_all {
            format!("{read} {events} read")
        } else {
            format!("{read} {events} read, the latest {kept} kept")
        }
    }

    /// What is said of the jobs that were let go of, where there are any.
    pub fn jobs_let_go_text(&self) -> Option<String> {
        match self.let_go {
            0 => None,
            1 => Some("1 more job is no longer kept".to_owned()),
            more => Some(format!("{more} more jobs are no longer kept")),
        }
    }

    fn file_of_job<'a>(&'a self, job: &'a Track) -> Option<&'a str> {
        let queued = job.queued_name();
        queued.or_else(|| self.contents.name(job.content()?))
    }
}
