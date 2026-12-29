//! How far an item's ingest is, stage by stage, as its events tell it.
//!
//! [`Events::of_item`](crate::events::Events::of_item) gives the events from the oldest on, and [`Stages`]
//! takes each. A retry starts every stage over but the upload. A stage that a later one passed is complete,
//! without a time when its own event is no longer kept. An event that comes after its end, is of a job that was
//! given up, or names no job where the service always does, changes nothing.
//!
//! The service follows the same job on after a retry, when the job itself didn't fail, and says so in no event. Else
//! another job is queued. Its own events come in order after the retry, and each names its job. Bunrei's come by a
//! stream of their own, by another clock, so one of the old job can come after the retry and yet be of the run before.
//! What Bunrei says of that job is held back until an event of the service's own, or another job's `queued`, tells
//! which job goes on. Where no job was known before the retry, as after a submission that was refused, the first `queued`
//! tells.
//!
//! A `completed` of before the retry that comes late looks the same as one that came in its order. Where the same job goes
//! on, it counts, with the time that it bears: the job has done its part either way.
//!
//! The events are told from the oldest each time, and nothing says where those from before the item was read end. So they
//! tell what happened, and when, and the item as read tells how it stands now. A client reads it again at each retry and
//! end that the [feed](crate::events::Events::feed) tells of, which starts at the end, and where it doesn't
//! [agree](Stages::agree) with these events. What is left: where an ingest was
//! retried and waits, the events of its first run say for a moment that it runs.
//!
//! The service keeps its own events for a week, and Bunrei's of the job for longer. So of an ingest that is over there may
//! be nothing but its job's, or the last of its batches. How it ended is therefore the item's to say, and [`Stages::each`]
//! takes that: no stage goes on or waits then, whatever is missing.
//!
//! How many batches there were is told as the whole only where the run itself proves it. The number of a batch doesn't: it
//! is its event's place among all of the job's, so the first may be 4 and the next 7. Each stream lets go of its oldest
//! first. So where an event of the service's own is kept from before a job's `queued`, all that the service told of that job
//! is kept as well. The item's making alone proves nothing: it can be of this week, over content that was ingested long ago.
//! Where the same job goes on after a retry, what it committed before that counts too.
//!
//! The two streams have clocks of their own. So a [`Stage`] that says when it began and when it ended has both from one of them,
//! which is Bunrei's: it tells of the queue, of each attempt and of the job's end. Where it is only the service that tells of an
//! end, that stands without a beginning.

use std::collections::BTreeSet;

use serde::de::Error;

use crate::entry::Entry;
use crate::events::{Sent, read_event};
use crate::ingest::{Reading, Said, read_ingest};
use crate::items::IngestState;
use crate::time::Timestamp;

/// The types of the events that stages are made of. The service has others of a running job, which say nothing
/// here and can be many thousands.
pub const STAGE_TYPES: [&str; 11] = [
    "mikoshi.item.created",
    "bunrei.job.queued",
    "bunrei.job.started",
    "bunrei.job.attempt.failed",
    "bunrei.job.completed",
    "bunrei.job.failed",
    "bunrei.job.cancelled",
    "mikoshi.content.batch.committed",
    "mikoshi.content.ingested",
    "mikoshi.content.ingest.ended",
    "mikoshi.content.ingest.retried",
];

/// One step of an item's ingest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// When.
    pub time: Option<Timestamp>,
    /// The job it is of, when it is of one.
    pub job: Option<String>,
    /// What.
    pub step: Step,
}

/// What a [`Progress`] says happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The item was made.
    Uploaded,
    /// Its job was put in the queue.
    Queued,
    /// An attempt at the job began.
    Started {
        /// Its number, counted from 1.
        attempt: Option<u32>,
        /// The machine that makes it.
        replica: Option<String>,
    },
    /// An attempt failed, and another follows.
    AttemptFailed(Option<String>),
    /// The job has done its part.
    Completed,
    /// The job failed for good.
    Failed(Option<String>),
    /// The job was stopped.
    Cancelled,
    /// A part of the text was made searchable, by its number.
    Committed(u64),
    /// All of it is searchable.
    Ingested,
    /// The ingest ended in another way.
    Ended {
        /// How.
        outcome: IngestState,
        /// Why, when the service says.
        reason: Option<String>,
    },
    /// Someone had it start again.
    Retried,
    /// Something this client has no name for.
    Unknown,
}

impl Step {
    /// Whether the ingest ended or began again with it, so that an item which was read before says otherwise.
    pub fn ends_or_retries(&self) -> bool {
        matches!(self, Self::Ingested | Self::Ended { .. } | Self::Retried)
    }
}

impl Progress {
    pub(crate) fn read(json: &str) -> (Option<String>, Entry<Self, String>) {
        read_event(json, |_, sent| step(&sent))
    }
}

fn step(sent: &Sent<'_>) -> serde_json::Result<Progress> {
    let reading = read_ingest(sent.kind, sent.correlation, None, sent.data);
    let Reading { job, said, .. } = reading;
    let lacks = |what| serde_json::Error::custom(format!("it has no {what} that can be read"));
    // Without its job it would be taken for the one that goes on, which may not be over.
    if reading.is_job_unread {
        return Err(lacks("job"));
    }
    let step = match said {
        Said::Made => Step::Uploaded,
        Said::Queued(_) => Step::Queued,
        Said::Started { attempt, replica } => Step::Started { attempt, replica },
        Said::AttemptFailed { reason, .. } => Step::AttemptFailed(reason),
        Said::Completed => Step::Completed,
        Said::Failed(reason) => Step::Failed(reason),
        Said::Cancelled => Step::Cancelled,
        Said::Committed(number) => Step::Committed(number.ok_or_else(|| lacks("sequence"))?),
        Said::Ingested => Step::Ingested,
        Said::Ended { outcome, reason } => Step::Ended {
            outcome: outcome.ok_or_else(|| lacks("outcome"))?,
            reason,
        },
        Said::Retried => Step::Retried,
        Said::Worked | Said::Inferred(_) | Said::Batch(_) | Said::Other => Step::Unknown,
    };
    Ok(Progress {
        time: sent.time,
        job,
        step,
    })
}

/// The stages, as far as their events have come.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stages {
    uploaded: Option<Moment>,
    job: Option<String>,
    run: Run,
    held: Option<Held>,
}

/// What there is since a retry, while nobody knows whether the job of before it goes on.
#[derive(Debug, Clone, Default, PartialEq)]
struct Held {
    /// What Bunrei said of that job.
    said: Run,
    /// The run before the retry.
    before: Run,
}

/// What happened, though not always when.
type Moment = Option<Timestamp>;

/// What became of the ingest since it was last started.
#[derive(Debug, Clone, Default, PartialEq)]
struct Run {
    /// Whether every batch that it committed is still told of.
    is_whole: bool,
    /// Whether it ended without a job, so that nothing of one is missing.
    has_no_job: bool,
    queued: Option<Moment>,
    first_start: Option<Moment>,
    attempt: Option<Attempt>,
    /// Why the attempt before failed.
    failed_before: Option<String>,
    worked: Option<(Moment, Work)>,
    committed: BTreeSet<u64>,
    ended: Option<(Moment, IngestState, Option<String>)>,
}

/// How the job ended.
#[derive(Debug, Clone, PartialEq)]
enum Work {
    Done,
    /// Why, where that is said.
    Failed(Option<String>),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq)]
struct Attempt {
    started: Moment,
    number: Option<u32>,
    replica: Option<String>,
}

/// One stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    /// What it is called.
    pub name: &'static str,
    /// How it stands.
    pub standing: Standing,
    /// When it began, for a stage that takes time, by the same clock as its end.
    pub began: Option<Timestamp>,
    /// When it ended.
    pub ended: Option<Timestamp>,
    /// More about it, such as how many batches there are.
    pub note: Option<String>,
    /// The number of the attempt, for the processing.
    pub attempt: Option<u32>,
    /// Why it failed, or why the attempt before did, in the service's own words. Where that is why the stage before failed too,
    /// it is that one's alone.
    pub reason: Option<String>,
    /// Whether what the service told of it is no longer kept.
    pub is_unkept: bool,
}

/// How a [`Stage`] stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It hasn't begun.
    Pending,
    /// It is under way.
    Active,
    /// It is done.
    Complete,
    /// It ended in a failure.
    Failed,
    /// Somebody had it stopped, which is no failure.
    Cancelled,
    /// It came as far as its note says, and no further, since the ingest failed or was stopped.
    Partly,
    /// The ingest is over without being complete, and nothing that is kept says how far this came.
    Unknown,
}

impl Stages {
    /// Takes the next event.
    pub fn take(&mut self, progress: Progress) {
        let Progress { time, job, step } = progress;
        match step {
            Step::Uploaded => self.uploaded = Some(time),
            Step::Retried => self.begin_again(),
            Step::Unknown => {}
            // It may end without a job: when it was refused, or its content went.
            Step::Ended { .. } if job.is_none() => {
                let has_no_job = self.run == Run::default();
                self.run.has_no_job |= has_no_job;
                self.run.is_whole |= has_no_job;
                self.run.take(time, step);
            }
            _ => {
                let Some(job) = job else { return };
                if let Some(run) = self.run_of(job, &step) {
                    run.take(time, step);
                }
            }
        }
    }

    fn begin_again(&mut self) {
        let run = std::mem::take(&mut self.run);
        // A person's own retry is told of twice: by the answer to it, and by its event.
        let before = self.held.take().map_or(run, |it| it.before);
        self.held = Some(Held {
            said: Run::default(),
            before,
        });
    }

    /// Lets go of a run that is over, as the service answers that it was started again. The event of that may have come
    /// first, and then what came after it stays.
    pub fn start_over(&mut self) {
        if self.run.ended.is_some() || self.run.worked.is_some() {
            self.begin_again();
        }
    }

    /// The run that a step of `job` counts for, if any does.
    fn run_of(&mut self, job: String, step: &Step) -> Option<&mut Run> {
        let is_first = self.job.is_none() && *step == Step::Queued;
        let is_its = self.job.as_ref().is_none_or(|own| *own == job);
        let is_ours = matches!(
            step,
            Step::Committed(_) | Step::Ingested | Step::Ended { .. }
        );
        match &mut self.held {
            Some(_) if is_ours => {
                let held = self.held.take().unwrap_or_default();
                self.run = match &self.job {
                    Some(_) if is_its => held.goes_on(),
                    // It was queued after the retry, which is kept.
                    Some(_) => Run::new(true),
                    // Whether it is the one of before the retry isn't told.
                    None => held.said,
                };
            }
            Some(_) if is_its && !is_first => {
                self.job = Some(job);
                return self.held.as_mut().map(|it| &mut it.said);
            }
            // Another job takes the place of the one before.
            _ if is_first || !is_its && *step == Step::Queued => {
                self.run = Run::new(self.has_own());
                self.held = None;
            }
            _ if !is_its => return None,
            _ => {}
        }
        self.job = Some(job);
        Some(&mut self.run)
    }

    /// Whether an event of the service's own is kept, so that all of its later ones are.
    fn has_own(&self) -> bool {
        let run = &self.run;
        let has_run = !run.committed.is_empty() || run.ended.is_some();
        self.uploaded.is_some() || self.held.is_some() || has_run
    }

    /// Whether the ingest is over, as far as the events tell.
    pub fn is_over(&self) -> bool {
        self.run.ended.is_some()
    }

    /// Whether an ingest that was read as `read` ended as the events tell, or goes on as they do.
    pub fn agree(&self, read: &IngestState) -> bool {
        match &self.run.ended {
            Some((_, outcome, _)) => outcome == read,
            None => !read.is_ended(),
        }
    }

    /// The state of an ingest that was read as `read`. The events add one thing that no read is asked for: that one which
    /// waited runs. Its end is the read's to say, since these events may be from before it.
    pub fn lifted(&self, read: &IngestState) -> IngestState {
        let run = &self.run;
        let is_running =
            run.ended.is_none() && (run.attempt.is_some() || !run.committed.is_empty());
        match read {
            IngestState::Pending if is_running => IngestState::Running,
            _ => read.clone(),
        }
    }

    /// The five stages in their order, of an ingest that was read as `read`. Where that says that it is over, no stage waits
    /// or goes on, and one of which nothing is told is complete only where all of it is.
    pub fn each(&self, read: &IngestState) -> [Stage; 5] {
        let outcome = Some(read).filter(|it| it.is_ended());
        let another = Run::default();
        // A run that ended in another way was before the one that was read.
        let is_its = outcome.is_none_or(|it| self.run.may_end(it));
        let run = if is_its { &self.run } else { &another };
        let is_whole = run.is_whole;
        let untold = match outcome {
            None => Standing::Pending,
            Some(IngestState::Completed) => Standing::Complete,
            Some(_) => Standing::Unknown,
        };
        let has_begun = run.attempt.is_some() || run.worked.is_some() || run.ended.is_some();
        let is_queued = run.queued.is_some() || has_begun;
        let passed = |is_passed: bool| {
            if is_passed {
                Standing::Complete
            } else {
                untold
            }
        };
        let plain = |name, standing, ended: Option<Moment>| Stage {
            name,
            standing,
            began: None,
            ended: ended.flatten(),
            note: None,
            attempt: None,
            reason: None,
            is_unkept: !is_whole && ended.is_none() && standing != Standing::Pending,
        };
        let is_there = self.uploaded.is_some() || is_queued || outcome.is_some();
        let uploaded = if is_there {
            Standing::Complete
        } else {
            Standing::Pending
        };
        let over = run.ended.as_ref();
        let (end, reason) = match over {
            Some((at, IngestState::Completed, _)) => (Some((*at, Standing::Complete)), None),
            Some((at, IngestState::Cancelled, reason)) => {
                (Some((*at, Standing::Cancelled)), reason.clone())
            }
            Some((at, _, reason)) => (Some((*at, Standing::Failed)), reason.clone()),
            None => (None, None),
        };
        let count = run.committed.len();
        // That there are none is known only once it is over.
        let is_counted = count > 0 || is_whole && over.is_some();
        let committing = match over {
            Some((_, IngestState::Completed, _)) => Standing::Complete,
            Some(_) if is_counted => Standing::Partly,
            Some(_) => Standing::Unknown,
            None if run.first_start.is_some() && outcome.is_none() => Standing::Active,
            None if count > 0 && untold == Standing::Unknown => Standing::Partly,
            None => untold,
        };
        let (began, committed) = match (committing, &run.worked) {
            (Standing::Active, _) => (run.first_start, None),
            (Standing::Complete, Some((at, Work::Done))) => (run.first_start, over.and(Some(*at))),
            (Standing::Complete, _) => (None, over.map(|(at, ..)| *at)),
            _ => (None, None),
        };
        let is_failed = outcome.is_some_and(|it| *it != IngestState::Cancelled);
        let processing = run.processing(end, reason.as_ref(), (untold, is_failed));
        let ends = matches!(processing.standing, Standing::Failed | Standing::Cancelled);
        let is_said = ends && processing.reason == reason;
        let batches = match count {
            0 => "No batches committed".to_owned(),
            1 if is_whole => "1 batch committed".to_owned(),
            1 => "At least 1 batch committed".to_owned(),
            _ if is_whole => format!("{count} batches committed"),
            _ => format!("At least {count} batches committed"),
        };
        [
            Stage {
                // It comes before a retry too.
                is_unkept: is_there && self.uploaded.is_none(),
                ..plain("Uploaded", uploaded, self.uploaded)
            },
            Stage {
                is_unkept: run.lacks_queued() && passed(is_queued) != Standing::Pending,
                ..plain("Queued", passed(is_queued), run.queued)
            },
            processing,
            Stage {
                note: is_counted.then_some(batches),
                began: began.flatten(),
                is_unkept: count == 0 && !is_whole && committing != Standing::Pending,
                ..plain("Batches committed", committing, committed)
            },
            Stage {
                reason: reason.filter(|_| !is_said),
                ..plain(
                    "Ingested",
                    end.map_or(untold, |(_, standing)| standing),
                    end.map(|(at, _)| at),
                )
            },
        ]
    }
}

impl Held {
    /// The run of the job of before the retry, which goes on. It has committed what it had.
    fn goes_on(self) -> Run {
        Run {
            is_whole: self.before.is_whole,
            committed: self.before.committed,
            ..self.said
        }
    }
}

impl Run {
    fn new(is_whole: bool) -> Self {
        Self {
            is_whole,
            ..Self::default()
        }
    }

    fn take(&mut self, time: Moment, step: Step) {
        match step {
            Step::Queued => self.queued = self.queued.or(Some(time)),
            Step::Started { attempt, replica } => {
                self.first_start = self.first_start.or(Some(time));
                self.attempt = Some(Attempt {
                    started: time,
                    number: attempt,
                    replica,
                });
            }
            Step::AttemptFailed(reason) if self.worked.is_none() => {
                self.failed_before = told(reason);
            }
            Step::Completed => self.work_ends(time, Work::Done),
            Step::Failed(reason) => self.work_ends(time, Work::Failed(told(reason))),
            Step::Cancelled => self.work_ends(time, Work::Cancelled),
            Step::Committed(sequence) => _ = self.committed.insert(sequence),
            Step::Ingested => self.ends(time, IngestState::Completed, None),
            Step::Ended { outcome, reason } => self.ends(time, outcome, told(reason)),
            Step::AttemptFailed(_) | Step::Uploaded | Step::Retried | Step::Unknown => {}
        }
    }

    fn work_ends(&mut self, time: Moment, how: Work) {
        self.worked.get_or_insert((time, how));
    }

    fn ends(&mut self, time: Moment, outcome: IngestState, reason: Option<String>) {
        self.ended.get_or_insert((time, outcome, reason));
    }

    /// Whether its job's `queued` isn't told. Where it is, all else that Bunrei told of the job is kept.
    fn lacks_queued(&self) -> bool {
        self.queued.is_none() && !self.has_no_job
    }

    /// Whether this may be a run that ended so, as far as it is told.
    fn may_end(&self, outcome: &IngestState) -> bool {
        let has_failed = matches!(self.worked, Some((_, Work::Failed(_) | Work::Cancelled)));
        match &self.ended {
            Some((_, own, _)) => own == outcome,
            None => !has_failed || *outcome != IngestState::Completed,
        }
    }

    /// The job's work, whose own end comes before the ingest's, unless that isn't kept any more. It stands as `untold` where
    /// nothing tells of its end, and `is_failed` says that the ingest was read as one that failed.
    fn processing(
        &self,
        end: Option<(Moment, Standing)>,
        reason: Option<&String>,
        (untold, is_failed): (Standing, bool),
    ) -> Stage {
        let is_told = self.attempt.is_some() || self.worked.is_some();
        let (standing, ended, reason) = match (&self.worked, end) {
            (Some((at, Work::Done)), _) => (Standing::Complete, *at, None),
            (Some((at, Work::Failed(own))), _) => {
                (Standing::Failed, *at, own.as_ref().or(reason).cloned())
            }
            // The service has a job stopped where it ends the ingest itself as failed, and says why.
            (Some((at, Work::Cancelled)), Some((_, standing))) => (standing, *at, reason.cloned()),
            (Some((at, Work::Cancelled)), None) if is_failed => (Standing::Failed, *at, None),
            (Some((at, Work::Cancelled)), None) => (Standing::Cancelled, *at, None),
            (None, Some((_, Standing::Complete))) => (Standing::Complete, None, None),
            (None, Some((at, standing))) => (standing, at, reason.cloned()),
            (None, None) if untold == Standing::Pending && self.attempt.is_some() => {
                (Standing::Active, None, self.failed_before.clone())
            }
            (None, None) => (untold, None, None),
        };
        let attempt = self.attempt.as_ref();
        let replica = attempt.and_then(|attempt| attempt.replica.clone());
        let is_awaited = matches!(standing, Standing::Pending | Standing::Active);
        let began = attempt.and_then(|attempt| attempt.started);
        Stage {
            name: "Processing",
            standing,
            // The end that the service tells of is by another clock.
            began: began.filter(|_| self.worked.is_some() || ended.is_none()),
            ended,
            note: replica.or_else(|| is_awaited.then(|| "No replica yet".to_owned())),
            attempt: attempt.and_then(|attempt| attempt.number),
            reason,
            is_unkept: !is_told && self.lacks_queued() && standing != Standing::Pending,
        }
    }
}

/// A reason that says something: the service may send an empty one.
fn told(reason: Option<String>) -> Option<String> {
    reason.filter(|it| !it.trim().is_empty())
}
