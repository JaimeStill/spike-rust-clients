//! One event of the relay's, as the log shows it and as a job takes it.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

use crate::digest::Sha256;
use crate::entry::{Entry, Unreadable};
use crate::events::job_of;
use crate::id::ItemId;
use crate::time::Timestamp;

/// The longest data of one event that is kept, in bytes. The longest of a service of our own was 108 KB.
pub const DATA_BYTES: usize = 128 << 10;

/// The longest text that is kept of any other member, in bytes. The rest of one is cut off. A file's name has 255 at the
/// most on most systems.
const TEXT_BYTES: usize = 1 << 10;

/// The longest id of a job. Bunrei's have 36 bytes.
const JOB_BYTES: usize = 128;

/// How many extensions are kept. Bunrei's events have up to nine.
const EXTENSIONS: usize = 32;

/// What names a job of Bunrei's.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(Arc<str>);

impl JobId {
    /// None for what can't be one: nothing, or more than any id has.
    fn new(id: &str) -> Option<Self> {
        let is_one = !id.trim().is_empty() && id.len() <= JOB_BYTES;
        is_one.then(|| Self(id.into()))
    }

    /// As the service has it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An event, with the members that the log shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    /// Its id.
    pub id: String,
    /// Its type, as the service has it.
    pub kind: String,
    /// What sent it.
    pub source: String,
    /// What it is about, where it says.
    pub subject: Option<String>,
    /// When it happened, where it says so in a form that can be read.
    pub time: Option<Timestamp>,
    /// Its other members by their names, in the order of those.
    pub extensions: Vec<(String, String)>,
    /// What it carries.
    pub data: Data,
    pub(super) job: Option<JobId>,
    pub(super) content: Option<Sha256>,
    pub(super) layer: Option<Layer>,
    pub(super) about: About,
    /// What the item is called that it made.
    pub(super) made_name: Option<String>,
}

/// What an event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Data {
    /// Nothing.
    None,
    /// This JSON, as it was sent.
    Json(Box<str>),
    /// More than is kept: this many bytes.
    TooLong(usize),
}

/// The layers that have a lane of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Layer {
    Docproc,
    Docinfer,
}

/// What an event says that a job or a content takes.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum About {
    /// The job was put in the queue, under this file's name.
    Queued(Option<String>),
    /// An attempt began.
    Started(Option<u32>, Option<String>),
    /// An attempt failed.
    AttemptFailed(Option<u32>),
    /// The job is over.
    Over,
    /// A model answered, after this long.
    Inferred(Option<Duration>),
    /// A batch was made, by its number.
    Batch(Option<u64>),
    /// A batch was committed, by its number.
    Committed(Option<u64>),
    /// An item was made.
    Made(ItemId),
    /// Something else became of an item.
    Item(ItemId),
    /// Nothing that is added up.
    Other,
}

type Members<'a> = BTreeMap<String, &'a RawValue>;

impl Signal {
    /// Reads one as the service sends it. A member that is missing, or that can't be read, costs what it says and no more,
    /// but for the id and the type.
    pub fn read(json: &str) -> Entry<Self, String> {
        Self::read_named(json).1
    }

    /// The same, with its id where that could be read, whole.
    pub(crate) fn read_named(json: &str) -> (Option<String>, Entry<Self, String>) {
        let members: Members<'_> = match serde_json::from_str(json) {
            Ok(members) => members,
            Err(error) => return (None, Err(unreadable(None, &error.to_string()))),
        };
        let member = |name: &str| members.get(name).copied().and_then(text);
        let Some(id) = member("id") else {
            return (None, Err(unreadable(None, "it has no id")));
        };
        let Some(kind) = member("type") else {
            let without = unreadable(Some(&id), "it has no type");
            return (Some(id), Err(without));
        };
        let subject = member("subject");
        let raw = members.get("data").map_or("null", |data| data.get());
        let given: Members<'_> = if is_added_up(&kind) {
            serde_json::from_str(raw).unwrap_or_default()
        } else {
            Members::new()
        };
        let named = given.get("job").copied().and_then(text);
        let correlation = member("correlationid");
        let job = job_of(&kind, correlation.as_deref(), named.as_deref());
        let made_name = given.get("name").copied().and_then(text);
        let made_name = made_name.filter(|_| kind == "mikoshi.item.created");
        let signal = Self {
            made_name: made_name.map(|it| clipped(&it)),
            job: job.and_then(JobId::new),
            content: content(&kind, &given, subject.as_deref()),
            layer: member("layer").and_then(|layer| match layer.as_str() {
                "docproc" => Some(Layer::Docproc),
                "docinfer" => Some(Layer::Docinfer),
                _ => None,
            }),
            about: about(&kind, &given, &members, subject.as_deref()),
            id: clipped(&id),
            kind: clipped(&kind),
            source: member("source").map(|it| clipped(&it)).unwrap_or_default(),
            subject: subject.map(|it| clipped(&it)),
            time: members.get("time").copied().and_then(read),
            extensions: extensions(&members),
            data: match raw {
                "null" => Data::None,
                long if long.len() > DATA_BYTES => Data::TooLong(long.len()),
                json => Data::Json(json.into()),
            },
        };
        (Some(id), Ok(signal))
    }

    /// About how many bytes it takes.
    pub(super) fn weight(&self) -> usize {
        let data = match &self.data {
            Data::Json(json) => json.len(),
            Data::None | Data::TooLong(_) => 0,
        };
        let each = self.extensions.iter();
        let extensions: usize = each
            .map(|(name, value)| size_of::<(String, String)>() + name.len() + value.len())
            .sum();
        let subject = self.subject.as_ref().map_or(0, String::len);
        let own = self.id.len() + self.kind.len() + self.source.len() + subject;
        size_of::<Self>() + own + extensions + data
    }
}

/// Whether anything but the log takes what an event of this type carries. That of a batch is most of all that is sent, and
/// nothing here asks for it.
fn is_added_up(kind: &str) -> bool {
    let is_content = kind.starts_with("mikoshi.content.") || kind.starts_with("mikoshi.item.");
    is_content
        || kind.starts_with("mikoshi.context.item.")
        || matches!(
            kind,
            "bunrei.job.queued"
                | "bunrei.job.started"
                | "bunrei.job.attempt.failed"
                | "bunrei.job.inference"
        )
}

fn about(kind: &str, given: &Members<'_>, members: &Members<'_>, subject: Option<&str>) -> About {
    let text_in = |name: &str| given.get(name).copied().and_then(text);
    let attempt = || given.get("attempt").copied().and_then(read);
    let item = |id: Option<ItemId>, about: fn(ItemId) -> About| id.map_or(About::Other, about);
    let subject = || subject.and_then(|it| it.parse().ok());
    match kind {
        "bunrei.job.queued" => About::Queued(text_in("name").map(|it| clipped(&it))),
        "bunrei.job.started" => {
            About::Started(attempt(), text_in("replica").map(|it| clipped(&it)))
        }
        "bunrei.job.attempt.failed" => About::AttemptFailed(attempt()),
        "bunrei.job.completed" | "bunrei.job.failed" | "bunrei.job.cancelled" => About::Over,
        "bunrei.job.inference" => {
            let took = given.get("took_ms").copied().and_then(read::<f64>);
            let took = took.and_then(|ms| Duration::try_from_secs_f64(ms / 1000.0).ok());
            About::Inferred(took)
        }
        "bunrei.job.batch" => About::Batch(members.get("jobsequence").copied().and_then(number)),
        "mikoshi.content.batch.committed" => {
            About::Committed(given.get("sequence").copied().and_then(number))
        }
        "mikoshi.item.created" => item(subject(), About::Made),
        kind if kind.starts_with("mikoshi.item.") => item(subject(), About::Item),
        kind if kind.starts_with("mikoshi.context.item.") => {
            item(given.get("item_id").copied().and_then(read), About::Item)
        }
        _ => About::Other,
    }
}

/// The content an event names. A content's own events have it as their subject too.
fn content(kind: &str, given: &Members<'_>, subject: Option<&str>) -> Option<Sha256> {
    let named = given.get("sha256").copied().and_then(read);
    if kind.starts_with("mikoshi.content.") {
        return named.or_else(|| subject?.parse().ok());
    }
    named.filter(|_| matches!(kind, "bunrei.job.queued" | "mikoshi.item.created"))
}

/// Its members that aren't among those CloudEvents itself has.
fn extensions(members: &Members<'_>) -> Vec<(String, String)> {
    const OWN: [&str; 10] = [
        "specversion",
        "id",
        "source",
        "type",
        "subject",
        "time",
        "datacontenttype",
        "dataschema",
        "data",
        "data_base64",
    ];
    let others = members
        .iter()
        .filter(|(name, _)| !OWN.contains(&name.as_str()));
    let shown = others.filter_map(|(name, value)| {
        let is_text = value.get().starts_with('"');
        let value = if is_text {
            text(value)?
        } else {
            value.get().to_owned()
        };
        Some((clipped(name), clipped(&value)))
    });
    shown.take(EXTENSIONS).collect()
}

fn read<T: DeserializeOwned>(raw: &RawValue) -> Option<T> {
    serde_json::from_str(raw.get()).ok()
}

/// A text that says something.
fn text(raw: &RawValue) -> Option<String> {
    read(raw).filter(|text: &String| !text.trim().is_empty())
}

/// A number, or a text that is one, as an extension has it.
fn number(raw: &RawValue) -> Option<u64> {
    read(raw).or_else(|| text(raw)?.parse().ok())
}

/// `text`, or its beginning where it is longer than anything that is meant to be read.
fn clipped(text: &str) -> String {
    if text.len() <= TEXT_BYTES {
        return text.to_owned();
    }
    let end = text.floor_char_boundary(TEXT_BYTES);
    format!("{}\u{2026}", &text[..end])
}

fn unreadable(id: Option<&str>, reason: &str) -> Unreadable<String> {
    Unreadable {
        id: id.map(clipped),
        reason: clipped(reason),
    }
}
