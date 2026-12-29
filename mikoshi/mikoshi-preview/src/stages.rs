//! The ingest of the made-up service's file, by how far it is.

use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::items::IngestState;
use mikoshi_domain::stages::{Progress, Step};
use mikoshi_state::request::Heard;
use native_core::error::Error as ServiceError;

/// How it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ingest {
    /// Nothing is told of it yet, so nobody knows its job.
    Untold,
    Queued,
    Processing,
    /// It has committed batches.
    Committing,
    /// Its second attempt goes on.
    Again,
    /// Its job has done its part, and the ingest isn't over.
    Worked,
    /// It failed at length.
    Failed,
    Cancelled,
    Completed,
    /// It failed, and was started again: its job goes on.
    RetriedSame,
    /// The same, and another job was queued.
    RetriedOther,
    /// It was never queued, since the queue refused it, and was started again: its first job goes on.
    RetriedNew,
    /// What happens isn't heard any more.
    Lost,
    /// It ended, and the service keeps no event of it.
    Unkept,
    /// It is complete, and only what its job told is kept.
    HalfKept,
    /// The same of one that failed after its job had done its part.
    HalfKeptFailed,
    /// Its job did its part, and the service couldn't keep what that made.
    Unsaved,
}

const JOB: &str = "01a2a0c0-0000-7000-8000-00000000000a";
const OTHER: &str = "01a2a0c0-0000-7000-8000-00000000000b";
const REPLICAS: [&str; 2] = [
    "bunrei-worker-5d9c7b8f6-harbor",
    "bunrei-worker-5d9c7b8f6-quay",
];
const SHORT: &str = "The model didn't answer in 60 s.";
const REFUSED: &str = "The queue is full.";
const LONG: &str = "embedding batch 3 of 41: POST https://models.example/v1/embeddings: 422 Unprocessable Entity: \
     input 17 has 9113 tokens, and this model takes 8192 at the most; the text begins \
     \"Lagervereinbarungen-und-Zusatzvereinbarungen-für-Gefahrgut-im-Nordhafen\" and is not cut, since the chunker \
     found no place to break it";

const UNSAVED: &str =
    "the follow failed its final attempt, 5: ingest: follow job: no space left on device";

/// This many seconds after it was uploaded, which is when the item says that it was made.
fn at(seconds: u32, job: Option<&str>, step: Step) -> Heard {
    let since = 28 + seconds;
    let time = format!("2026-12-19T16:{:02}:{:02}Z", 3 + since / 60, since % 60);
    Heard::Stage(Told::Event(Ok(Progress {
        time: time.parse().ok(),
        job: job.map(str::to_owned),
        step,
    })))
}

fn started(attempt: u32) -> Step {
    Step::Started {
        attempt: Some(attempt),
        replica: Some(REPLICAS[(attempt as usize - 1) % 2].to_owned()),
    }
}

fn ended(outcome: IngestState, reason: Option<&str>) -> Step {
    let reason = reason.map(str::to_owned);
    Step::Ended { outcome, reason }
}

impl Ingest {
    /// What the read of the item says of it.
    pub fn read(self) -> IngestState {
        match self {
            Self::Untold | Self::Queued => IngestState::Pending,
            Self::Failed | Self::HalfKeptFailed | Self::Unsaved => IngestState::Failed,
            Self::Cancelled => IngestState::Cancelled,
            Self::Completed | Self::Unkept | Self::HalfKept => IngestState::Completed,
            _ => IngestState::Running,
        }
    }

    /// What is told of it, from its beginning.
    pub fn told(self) -> Vec<Heard> {
        let mut told = vec![Heard::Stage(Told::Connected { missed: true })];
        if matches!(self, Self::Untold | Self::Unkept) {
            return told;
        }
        let own = |seconds, step| at(seconds, Some(JOB), step);
        if matches!(self, Self::HalfKept | Self::HalfKeptFailed) {
            let job = [Step::Queued, started(1), Step::Completed];
            told.extend([1, 2, 31].into_iter().zip(job).map(|(at, it)| own(at, it)));
            return told;
        }
        told.push(at(0, None, Step::Uploaded));
        if self == Self::RetriedNew {
            told.push(at(1, None, ended(IngestState::Failed, Some(REFUSED))));
            told.push(at(90, None, Step::Retried));
            told.push(own(91, Step::Queued));
            told.push(own(92, started(1)));
            return told;
        }
        told.push(own(1, Step::Queued));
        let goes = [own(2, started(1)), own(9, Step::Committed(1))];
        let fails = |why: &str| {
            [
                own(41, Step::Failed(Some(why.to_owned()))),
                own(42, ended(IngestState::Failed, Some(why))),
            ]
        };
        match self {
            Self::Untold
            | Self::Unkept
            | Self::HalfKept
            | Self::HalfKeptFailed
            | Self::Queued
            | Self::RetriedNew => {}
            Self::Processing => told.push(own(2, started(1))),
            Self::Committing | Self::Lost => {
                told.extend(goes);
                told.push(own(16, Step::Committed(2)));
            }
            Self::Again => {
                told.extend(goes);
                told.push(own(62, Step::AttemptFailed(Some(SHORT.to_owned()))));
                told.push(own(65, started(2)));
            }
            Self::Worked => {
                told.extend(goes);
                told.push(own(31, Step::Completed));
            }
            Self::Failed => {
                told.extend(goes);
                told.extend(fails(LONG));
            }
            Self::Cancelled => {
                told.extend(goes);
                told.push(own(12, Step::Cancelled));
                told.push(own(12, ended(IngestState::Cancelled, None)));
            }
            Self::Completed => {
                told.extend(goes);
                told.push(own(31, Step::Completed));
                told.push(own(32, Step::Ingested));
            }
            Self::Unsaved => {
                told.extend(goes);
                told.push(own(31, Step::Completed));
                told.push(own(42, ended(IngestState::Failed, Some(UNSAVED))));
            }
            Self::RetriedSame => {
                told.extend(goes);
                told.extend(fails(SHORT));
                told.push(at(90, None, Step::Retried));
                told.push(own(95, Step::Committed(2)));
            }
            Self::RetriedOther => {
                told.extend(goes);
                told.extend(fails(SHORT));
                told.push(at(90, None, Step::Retried));
                told.push(at(91, Some(OTHER), Step::Queued));
                told.push(at(92, Some(OTHER), started(1)));
            }
        }
        if self == Self::Lost {
            let lost = ServiceError::Network("the connection was lost".to_owned());
            told.push(Heard::Stage(Told::Lost(lost.into())));
        }
        told
    }
}
