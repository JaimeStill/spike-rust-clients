//! The relay of the made-up service, by what its signal flow has told so far.

use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::signals::Signal;
use mikoshi_domain::time::Timestamp;
use mikoshi_fixture::relay::{Passed, Run, at, busy};
use mikoshi_state::request::Heard;
use native_core::error::Error as ServiceError;

/// What the view has read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relay {
    /// Nothing: it connects still.
    Unread,
    /// It connected, and no event came.
    Quiet,
    /// Much: jobs that went through, one that was tried again, one that goes on, and two that wait, the last of which shows.
    Busy,
    /// The same, with one shown that is over.
    Over,
    /// The same, with one shown that was tried again.
    Retried,
    /// The same, with one shown that was cancelled.
    Cancelled,
    /// Much, until the relay couldn't be read any more.
    Lost,
    /// Much, until the read broke down.
    Ended,
    /// More jobs than are kept, and more retries than are named.
    Many,
}

/// When it is in the preview, whatever the time is: whole seconds after the waiting jobs were queued, so that the window
/// comes to rest.
const NOW: i64 = 70_060;

/// The preview's own clock, which stands still.
pub(crate) fn now() -> Timestamp {
    moment(&at(NOW))
}

fn moment(text: &str) -> Timestamp {
    text.parse().unwrap_or_else(|_| Timestamp::now())
}

fn heard(told: Told<Signal>) -> Heard {
    Heard::Signal(told, now())
}

impl Relay {
    /// What the read tells, from its beginning.
    pub fn told(self) -> Vec<Heard> {
        let mut events = match self {
            Self::Unread | Self::Quiet => Vec::new(),
            Self::Many => many(),
            Self::Cancelled => {
                let mut events = busy();
                events.extend(cancelled());
                events
            }
            _ => busy(),
        };
        events.sort_by(|one, other| one.at.cmp(&other.at));
        let mut told: Vec<_> = events
            .iter()
            .map(|it| Heard::Signal(Told::Event(Signal::read(&it.json)), moment(&it.at)))
            .collect();
        if self != Self::Unread {
            told.insert(0, heard(Told::Connected { missed: true }));
        }
        if self == Self::Lost {
            let lost = ServiceError::Network("the connection was lost".to_owned());
            told.push(heard(Told::Lost(lost.into())));
        }
        if self == Self::Ended {
            told.push(Heard::Lost);
        }
        told
    }

    /// The file of the job that a person has chosen, where they have.
    pub fn chosen(self) -> Option<&'static str> {
        match self {
            Self::Over => Some("tape-7.ogg"),
            Self::Cancelled => Some(CANCELLED),
            Self::Retried | Self::Lost => Some("ghost-tape-3.ogg"),
            _ => None,
        }
    }
}

const CANCELLED: &str =
    "soundings of the northern approach, with every plate and all of its notes.pdf";

/// A job that somebody cancelled as it ran.
fn cancelled() -> Vec<Passed> {
    let run = Run::new(12, CANCELLED, 53_000);
    let mut events = vec![run.made(0), run.queued(100), run.started(400, 1)];
    events.extend(run.work(400, 2));
    events.push(run.bunrei(1_400, "cancelled", "bunrei", 9, "{}"));
    events
}

/// So many jobs that not all are kept, a few of which were tried again.
fn many() -> Vec<Passed> {
    let each = (1..1_010).flat_map(|number| {
        let file = format!("page-{number:04}-of-the-harbor-master-s-log.pdf");
        let run = Run::new(number, &file, i64::from(number) * 60);
        let mut events = vec![run.made(0), run.queued(5), run.started(20, 1)];
        if number % 40 == 0 {
            events.extend([run.attempt_failed(30, 1), run.started(40, 2)]);
        }
        events.extend(run.done(45));
        events
    });
    each.collect()
}
