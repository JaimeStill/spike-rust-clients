//! One event of the relay's, as the log shows it and as a job takes it.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use crate::digest::Sha256;
use crate::entry::{Entry, Unreadable};
use crate::id::ItemId;
use crate::ingest::{Members, Reading, Said, read, read_ingest, text};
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
    pub(super) said: Said,
    /// The item it is about.
    pub(super) item: Option<ItemId>,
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

impl Data {
    /// What the log shows of it.
    pub fn text(&self) -> Cow<'_, str> {
        match self {
            Self::None => Cow::Borrowed(""),
            Self::Json(json) => Cow::Borrowed(json),
            Self::TooLong(bytes) => Cow::Owned(format!(
                "The data is too long to be kept here: {bytes} bytes"
            )),
        }
    }
}

/// The layers that have a lane of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Layer {
    Docproc,
    Docinfer,
}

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
        let sequence = members.get("jobsequence").copied();
        let Reading {
            job,
            said,
            data: given,
            ..
        } = read_ingest(&kind, member("correlationid").as_deref(), sequence, raw);
        let made_name = given.get("name").copied().and_then(text);
        let made_name = made_name.filter(|_| said == Said::Made);
        let signal = Self {
            made_name: made_name.map(|it| clipped(&it)),
            job: job.as_deref().and_then(JobId::new),
            content: content(&kind, &given, subject.as_deref()),
            layer: member("layer").and_then(|layer| match layer.as_str() {
                "docproc" => Some(Layer::Docproc),
                "docinfer" => Some(Layer::Docinfer),
                _ => None,
            }),
            item: item(&kind, &given, subject.as_deref()),
            said: kept(said),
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

/// What is kept of what an event says: a text that can be shown, and no reason, which its data has.
fn kept(said: Said) -> Said {
    let short = |text: Option<String>| text.map(|it| clipped(&it));
    let reason = None;
    match said {
        Said::Queued(name) => Said::Queued(short(name)),
        Said::Started { attempt, replica } => Said::Started {
            attempt,
            replica: short(replica),
        },
        Said::AttemptFailed { attempt, .. } => Said::AttemptFailed { attempt, reason },
        Said::Failed(_) => Said::Failed(reason),
        Said::Ended { outcome, .. } => Said::Ended { outcome, reason },
        other => other,
    }
}

/// The item an event is about.
fn item(kind: &str, given: &Members<'_>, subject: Option<&str>) -> Option<ItemId> {
    if kind.starts_with("mikoshi.item.") {
        return subject?.parse().ok();
    }
    let is_placing = kind.starts_with("mikoshi.context.item.");
    given
        .get("item_id")
        .copied()
        .filter(|_| is_placing)
        .and_then(read)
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
