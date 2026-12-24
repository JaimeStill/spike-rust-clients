//! The relay's events of ingest jobs, each with when it arrives, as the signal-flow view hears them: Bunrei's and
//! Mikoshi's own, with the members that a read of our own service of 2026-12-24 had (`docs/events.md`).
//!
//! [`busy`] is a relay with much to tell, and [`retried`] one job that took two attempts. One that tells nothing is
//! [`open_events`](crate::server::open_events) alone, and one that can't be read is [`refuse`]. A preview reads the JSON
//! itself; [`send`] passes it on over a connection.

use std::net::TcpStream;

use crate::answers::problem;
use crate::server::{respond, resumable};

/// An event, and when it arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passed {
    /// It, as JSON.
    pub json: String,
    /// The moment, as RFC 3339.
    pub at: String,
}

/// The moment this many milliseconds after 2026-12-19T16:03:00Z, or before it. All of them are on that day.
pub fn at(ms: i64) -> String {
    let of_day = (16 * 60 + 3) * 60_000 + ms;
    let (seconds, ms) = (of_day.div_euclid(1_000), of_day.rem_euclid(1_000));
    let (hour, minute, second) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    format!("2026-12-19T{hour:02}:{minute:02}:{second:02}.{ms:03}Z")
}

/// One file's way through the ingest. Each of its events is given the milliseconds after the file's start at which it
/// happens, and arrives two later.
#[derive(Debug, Clone)]
pub struct Run {
    number: u32,
    /// The file's name.
    pub file: String,
    /// When it starts, in milliseconds as [`at`] takes them.
    pub start: i64,
}

impl Run {
    /// One of its own content, item, and job, by `number`.
    pub fn new(number: u32, file: &str, start: i64) -> Self {
        let file = file.to_owned();
        Self {
            number,
            file,
            start,
        }
    }

    /// The job's id.
    pub fn job(&self) -> String {
        format!("{:08x}-0000-7000-8000-0000000000a1", self.number)
    }

    /// The item's id.
    pub fn item(&self) -> String {
        format!("{:08x}-0000-7000-8000-0000000000c3", self.number)
    }

    /// The content's SHA-256.
    pub fn content(&self) -> String {
        format!("{:064x}", self.number)
    }

    fn passed(&self, ms: i64, json: impl Fn(&str, &str) -> String) -> Passed {
        let sent = self.start + ms;
        let id = format!("{:08x}-{ms}", self.number);
        Passed {
            json: json(&id, &at(sent)),
            at: at(sent + 2),
        }
    }

    /// An event of Bunrei's, by the last part of its type, the layer that sent it, its number in the job, and its data.
    pub fn bunrei(&self, ms: i64, kind: &str, layer: &str, sequence: u32, data: &str) -> Passed {
        let job = self.job();
        self.passed(ms, |id, time| {
            format!(
                r#"{{"specversion":"1.0","id":"{id}-{kind}-{sequence}","source":"bunrei","type":"bunrei.job.{kind}","subject":"{job}","datacontenttype":"application/json","dataschema":"urn:standards-lab:bunrei:client:1","time":"{time}","correlationid":"{job}","jobsequence":"{sequence}","layer":"{layer}","data":{data}}}"#
            )
        })
    }

    /// An event of Mikoshi's, by the rest of its type, what it is about, and its data. It names the request that asked for
    /// what happened.
    pub fn mikoshi(&self, ms: i64, kind: &str, subject: &str, data: &str) -> Passed {
        self.correlated(ms, kind, subject, data, "b49468d7ae6fdbd742971b2c4096fcba")
    }

    fn correlated(
        &self,
        ms: i64,
        kind: &str,
        subject: &str,
        data: &str,
        correlation: &str,
    ) -> Passed {
        self.passed(ms, |id, time| {
            format!(
                r#"{{"specversion":"1.0","id":"{id}-{kind}","source":"mikoshi","type":"mikoshi.{kind}","subject":"{subject}","datacontenttype":"application/json","time":"{time}","correlationid":"{correlation}","layer":"mikoshi","data":{data}}}"#
            )
        })
    }

    /// The item is made.
    pub fn made(&self, ms: i64) -> Passed {
        let (item, content, file) = (self.item(), self.content(), &self.file);
        let data = format!(
            r#"{{"id":"{item}","type":"file","name":"{file}","media_type":"application/pdf","sha256":"{content}","size":745752,"route":"document","kind":"pdf","duration":null}}"#
        );
        self.mikoshi(ms, "item.created", &item, &data)
    }

    /// The job is queued.
    pub fn queued(&self, ms: i64) -> Passed {
        let (content, file) = (self.content(), &self.file);
        let data = format!(
            r#"{{"profile":"standard@v1","name":"{file}","media_type":"application/pdf","size":745752,"sha256":"{content}"}}"#
        );
        self.bunrei(ms, "queued", "bunrei", 1, &data)
    }

    /// An attempt begins, on the replica with its number.
    pub fn started(&self, ms: i64, attempt: u32) -> Passed {
        let data =
            format!(r#"{{"attempt":{attempt},"replica":"replica-{attempt}","profile":{{}}}}"#);
        self.bunrei(ms, "started", "bunrei", 2, &data)
    }

    /// An attempt fails.
    pub fn attempt_failed(&self, ms: i64, attempt: u32) -> Passed {
        let data = format!(r#"{{"attempt":{attempt},"error":"the replica was lost"}}"#);
        self.bunrei(ms, "attempt.failed", "bunrei", 3, &data)
    }

    /// A part of the file is read.
    pub fn part(&self, ms: i64) -> Passed {
        self.bunrei(ms, "part", "docproc", 3, r#"{"outcome":"prepared"}"#)
    }

    /// A model has answered, after `took` milliseconds.
    pub fn inference(&self, ms: i64, took: u32) -> Passed {
        let data = format!(r#"{{"capability":"vision","outcome":"described","took_ms":{took}}}"#);
        self.bunrei(ms, "inference", "docinfer", 4, &data)
    }

    /// A batch is made.
    pub fn batch(&self, ms: i64, sequence: u32) -> Passed {
        self.bunrei(ms, "batch", "docinfer", sequence, r#"{"chunks":[]}"#)
    }

    /// An event of the content's that names the job, by the last part of its type, with more members of its data.
    pub fn of_content(&self, ms: i64, kind: &str, more: &str) -> Passed {
        let (content, job) = (self.content(), self.job());
        let data =
            format!(r#"{{"sha256":"{content}","profile":"standard@v1","job":"{job}"{more}}}"#);
        self.correlated(ms, &format!("content.{kind}"), &content, &data, &job)
    }

    /// A batch is committed.
    pub fn committed(&self, ms: i64, sequence: u32) -> Passed {
        let more = format!(r#","sequence":{sequence},"chunks":1"#);
        self.of_content(ms, "batch.committed", &more)
    }

    /// The job is done, and then the ingest.
    pub fn done(&self, ms: i64) -> [Passed; 2] {
        [
            self.bunrei(ms, "completed", "bunrei", 99, r#"{"batches":1}"#),
            self.of_content(ms + 50, "ingested", ""),
        ]
    }

    /// The work of one attempt after it has begun: a part, and `count` batches, each with a model's answer before it.
    pub fn work(&self, ms: i64, count: u32) -> Vec<Passed> {
        let each = (0..count).flat_map(|index| {
            let from = ms + 100 + i64::from(index) * 300;
            // It grows through all of a job's attempts, so no two batches have one.
            let sequence = u32::try_from(from).unwrap();
            [
                self.inference(from + 100, 80 + index % 5 * 20),
                self.batch(from + 150, sequence),
                self.committed(from + 190 + i64::from(index % 3) * 20, sequence),
            ]
        });
        [self.part(ms + 40)].into_iter().chain(each).collect()
    }

    /// All of it, with `count` batches.
    pub fn whole(&self, count: u32) -> Vec<Passed> {
        let mut events = vec![self.made(0), self.queued(60), self.started(260, 1)];
        events.extend(self.work(260, count));
        events.extend(self.done(500 + i64::from(count) * 300));
        events
    }
}

/// A relay with much to tell, in 300 events or so over a minute: files that went through, one whose beginning came before the
/// read did, one that took two attempts, one that is worked on still, and two that wait.
pub fn busy() -> Vec<Passed> {
    let mut events = Run::new(1, "field-notes.pdf", 0).whole(12).split_off(3);
    for number in 2..8 {
        let file = format!("tape-{number}.ogg");
        events.extend(Run::new(number, &file, i64::from(number) * 6_000).whole(10));
    }
    events.extend(retried());
    let goes_on = Run::new(
        9,
        "a survey of the coast, with every plate and all of its notes.pdf",
        50_000,
    );
    events.extend([goes_on.made(0), goes_on.queued(60), goes_on.started(260, 1)]);
    events.extend(goes_on.work(260, 5));
    for (number, start) in [(10, 51_000), (11, 52_000)] {
        let waits = Run::new(number, &format!("waiting-{number}.pdf"), start);
        events.extend([waits.made(0), waits.queued(60)]);
    }
    events.sort_by(|one, other| one.at.cmp(&other.at));
    events
}

/// One job whose first attempt failed, and whose second went through.
pub fn retried() -> Vec<Passed> {
    let run = Run::new(8, "ghost-tape-3.ogg", 20_000);
    let mut events = vec![run.made(0), run.queued(100), run.started(400, 1)];
    events.extend(run.work(400, 2));
    events.extend([run.attempt_failed(1_300, 1), run.started(2_300, 2)]);
    events.extend(run.work(2_300, 6));
    events.extend(run.done(4_500));
    events
}

/// Sends `events` on a stream that is open, each with a cursor.
pub fn send(stream: &mut TcpStream, events: &[Passed]) {
    for (index, passed) in events.iter().enumerate() {
        resumable(stream, &format!("1:{}:1:0", index + 1), &passed.json);
    }
}

/// Refuses a read, as the service does with too many open.
pub fn refuse(stream: &mut TcpStream) {
    let (status, body) = problem(503, "the replica serves as many reads as it may", "");
    respond(stream, status, &body);
}
