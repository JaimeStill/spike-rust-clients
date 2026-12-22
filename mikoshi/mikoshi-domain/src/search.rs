//! Search over the text of the items a context covers.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::num::NonZeroU16;

use native_http::client::Client;
use serde::Deserialize;

use crate::digest::Sha256;
use crate::entry::{Entry, Listed, Unreadable, rows};
use crate::error::Error;
use crate::filter::{Condition, Field, FieldKind, Op};
use crate::id::{ContextId, ItemId};
use crate::occurrence::Occurrence;
use crate::word::words;

const SNIPPET_WIDTH: usize = 200;
const WORD_SLACK: usize = 30;

/// The fields a search's conditions may name. `source` narrows by the kind of source a text comes
/// from, and the others by the item.
pub const SEARCH_FIELDS: &[Field] = &[
    Field {
        name: "type",
        kind: FieldKind::Word(&["file", "record", "analysis"]),
        ops: &[Op::Eq, Op::Ne, Op::In],
    },
    Field {
        name: "source",
        kind: FieldKind::Word(&["output", "metadata", "vision", "transcript"]),
        ops: &[Op::Eq, Op::Ne, Op::In],
    },
    Field {
        name: "route",
        kind: FieldKind::Text,
        ops: &[Op::Eq, Op::Ne, Op::Like, Op::In],
    },
    Field {
        name: "kind",
        kind: FieldKind::Text,
        ops: &[Op::Eq, Op::Ne, Op::Like, Op::In, Op::Null, Op::NotNull],
    },
    Field {
        name: "duration",
        kind: FieldKind::Number,
        ops: &[
            Op::Eq,
            Op::Ne,
            Op::Gt,
            Op::Ge,
            Op::Lt,
            Op::Le,
            Op::In,
            Op::Null,
            Op::NotNull,
        ],
    },
    Field {
        name: "created_at",
        kind: FieldKind::Time,
        ops: &[Op::Gt, Op::Ge, Op::Lt, Op::Le],
    },
];

/// What to search for, which is never blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query(String);

impl Query {
    /// Takes `text` as it is, unless it is blank.
    pub fn new(text: impl Into<String>) -> Result<Self, Error> {
        let text = text.into();
        if text.trim().is_empty() {
            return Err(Error::Invalid(
                "a search needs something to find".to_owned(),
            ));
        }
        Ok(Self(text))
    }

    /// The query as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Conditions that all have to hold for a hit. There may be none, and no two with the same field and
/// operator, unless it is [`Op::In`], whose lists the service joins.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conditions(Vec<Condition>);

impl Conditions {
    /// Takes `conditions`, or says which of them repeat an earlier one's field and operator.
    pub fn new(conditions: Vec<Condition>) -> Result<Self, Error> {
        let mut seen = HashSet::new();
        let refused: Vec<usize> = conditions
            .iter()
            .enumerate()
            .filter(|(_, condition)| condition.op() != Op::In)
            .filter(|(_, condition)| !seen.insert((condition.field(), condition.op())))
            .map(|(index, _)| index)
            .collect();
        if refused.is_empty() {
            return Ok(Self(conditions));
        }
        Err(Error::Conditions {
            refused,
            detail: "a search takes one condition for each field and operator".to_owned(),
        })
    }

    /// The conditions, in the order they were given.
    pub fn as_slice(&self) -> &[Condition] {
        &self.0
    }

    fn at_service_index(&self, index: usize) -> Vec<usize> {
        let mut sorted: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (given, condition) in self.0.iter().enumerate() {
            let key = (condition.field(), condition.op().as_str());
            sorted.entry(key).or_default().push(given);
        }
        sorted.into_values().nth(index).unwrap_or_default()
    }
}

/// One search, as plain data.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// The context whose items it covers, those in the contexts below it included.
    pub context: ContextId,
    /// What to find.
    pub query: Query,
    /// What narrows it.
    pub conditions: Conditions,
    /// The most hits to return. The service has a default, and a largest size it refuses to pass.
    pub size: Option<NonZeroU16>,
}

impl Search {
    /// The search as parameters, all but its context: what is sent, and what a route or a saved
    /// location holds. [`from_params`](Self::from_params) reads them.
    pub fn to_params(&self) -> Vec<(String, String)> {
        let mut params = vec![("q".to_owned(), self.query.0.clone())];
        let size = self.size.map(|size| ("size".to_owned(), size.to_string()));
        params.extend(size);
        params.extend(self.conditions.0.iter().map(Condition::to_param));
        params
    }

    /// Reads the search of `context` that [`to_params`](Self::to_params) wrote. A parameter it can't
    /// read is refused, since leaving out a condition would find more than was asked for.
    pub fn from_params<'a>(
        context: ContextId,
        params: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, Error> {
        let (mut query, mut size, mut conditions) = (None, None, Vec::new());
        for (name, text) in params {
            let repeated = match name {
                "q" => query.replace(Query::new(text)?).is_some(),
                "size" => {
                    let read = text
                        .parse()
                        .map_err(|_| Error::Invalid(format!("{text:?} isn't a number of hits")));
                    size.replace(read?).is_some()
                }
                _ => {
                    conditions.push(Condition::from_param(SEARCH_FIELDS, name, text)?);
                    false
                }
            };
            if repeated {
                return Err(Error::Invalid(format!("a search takes one {name:?}")));
            }
        }
        Ok(Self {
            context,
            query: query.map_or_else(|| Query::new(""), Ok)?,
            conditions: Conditions::new(conditions)?,
            size,
        })
    }
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Answer {
    /// The texts found, the best first.
    #[serde(deserialize_with = "rows")]
    pub hits: Vec<Entry<Hit, Sha256>>,
    /// Whether they were also ranked by meaning.
    pub semantic: Semantic,
}

/// One text a search found.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hit {
    /// The text's SHA-256, which no other hit of the answer has.
    pub text_sha256: Sha256,
    /// The text.
    pub text: String,
    /// Its score from both rankings.
    pub score: f64,
    /// Its place in each.
    pub ranks: Ranks,
    /// Every place it occurs in what was searched.
    pub occurrences: Vec<Occurrence>,
}

impl Listed for Hit {
    type Id = Sha256;
    const ID: &'static str = "text_sha256";
}

/// A hit's place in each ranking, counted from 1, or `None` where it has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Ranks {
    /// By its words.
    pub lexical: Option<u32>,
    /// By its meaning.
    pub semantic: Option<u32>,
}

/// Whether a search was also ranked by meaning.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "SentSemantic")]
pub enum Semantic {
    /// It was.
    Ran,
    /// It was ranked by words alone.
    LexicalOnly(Reason),
}

words! {
    /// Why a search was ranked by words alone. It shows as a short phrase.
    pub enum Reason {
        /// The service has no embedding endpoint.
        NoEndpoint = "no_endpoint",
        /// No embedding space is active.
        NoActiveSpace = "no_active_space",
        /// The endpoint wasn't reached, or took too long.
        EndpointUnreachable = "endpoint_unreachable",
        /// The endpoint answered with an error.
        EndpointError = "endpoint_error",
        /// The endpoint's vectors don't fit the active space.
        DimensionMismatch = "dimension_mismatch",
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoEndpoint => "no embedding endpoint",
            Self::NoActiveSpace => "no active embedding space",
            Self::EndpointUnreachable => "endpoint unreachable",
            Self::EndpointError => "endpoint error",
            Self::DimensionMismatch => "embedding size mismatch",
            Self::Unknown(_) => "the service gave a reason this client doesn't know",
        })
    }
}

#[derive(Deserialize)]
struct SentSemantic {
    ran: bool,
    #[serde(default)]
    reason: String,
}

impl From<SentSemantic> for Semantic {
    fn from(sent: SentSemantic) -> Self {
        if sent.ran {
            Self::Ran
        } else {
            Self::LexicalOnly(sent.reason.into())
        }
    }
}

/// One item a text was found in, for a list of results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// The item.
    pub item: ItemId,
    /// The item's name, or `None` when it couldn't be read.
    pub name: Option<String>,
    /// The SHA-256 of the text, which with the item names the match.
    pub text_sha256: Sha256,
    /// The part of the text around the query.
    pub snippet: String,
}

/// An [`Answer`] as a list of results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matches {
    /// One for each hit and each item it occurs in, in the hits' order.
    pub found: Vec<Match>,
    /// The hits that can't be read, which a view says are missing from the list.
    pub unreadable: Vec<Unreadable<Sha256>>,
}

impl Answer {
    /// The answer as a list of results. `names` is what [`Items::names`](crate::items::Items::names)
    /// gives for [`items`](Self::items).
    pub fn matches(&self, query: &Query, names: &[(ItemId, Result<String, Error>)]) -> Matches {
        let names: HashMap<ItemId, &String> = names
            .iter()
            .filter_map(|(id, name)| Some((*id, name.as_ref().ok()?)))
            .collect();
        let (mut found, mut unreadable) = (Vec::new(), Vec::new());
        for hit in &self.hits {
            let hit = match hit {
                Ok(hit) => hit,
                Err(hit) => {
                    unreadable.push(hit.clone());
                    continue;
                }
            };
            let snippet = snippet(&hit.text, query.as_str());
            for item in distinct(hit.occurrences.iter()) {
                found.push(Match {
                    item,
                    name: names.get(&item).map(|&name| name.clone()),
                    text_sha256: hit.text_sha256,
                    snippet: snippet.clone(),
                });
            }
        }
        Matches { found, unreadable }
    }

    /// The items found, each once, in the hits' order, such as to read their names.
    pub fn items(&self) -> Vec<ItemId> {
        distinct(self.hits.iter().flatten().flat_map(|hit| &hit.occurrences))
    }
}

fn distinct<'a>(occurrences: impl Iterator<Item = &'a Occurrence>) -> Vec<ItemId> {
    let mut seen = HashSet::new();
    occurrences
        .map(|occurrence| occurrence.item)
        .filter(|item| seen.insert(*item))
        .collect()
}

fn snippet(text: &str, query: &str) -> String {
    let letters = collapsed(text);
    if letters.len() <= SNIPPET_WIDTH {
        return letters.into_iter().collect();
    }
    let needle = collapsed(query);
    let found = letters
        .windows(needle.len().max(1))
        .position(|window| window.iter().zip(&needle).all(|(a, b)| same_letter(*a, *b)));
    let (at, length) = found.map_or((0, 0), |at| (at, needle.len().min(SNIPPET_WIDTH)));
    let last = letters.len() - SNIPPET_WIDTH;
    let mut start = at.saturating_sub((SNIPPET_WIDTH - length) / 2).min(last);
    let mut end = start + SNIPPET_WIDTH;
    if start > 0 {
        let slack = start..at.min(start + WORD_SLACK);
        start = slack
            .into_iter()
            .find(|&index| letters[index] == ' ')
            .map_or(start, |space| space + 1);
    }
    if end < letters.len() {
        let slack = (at + length).max(end - WORD_SLACK) + 1..=end;
        end = slack
            .rev()
            .find(|&index| letters[index] == ' ')
            .unwrap_or(end);
    }
    let shown: String = letters[start..end].iter().collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if end < letters.len() { "…" } else { "" };
    format!("{before}{}{after}", shown.trim())
}

fn collapsed(text: &str) -> Vec<char> {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().collect()
}

fn same_letter(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// The search operation.
#[derive(Debug, Clone)]
pub struct Searches {
    client: Client,
}

impl Searches {
    /// Makes the service over `client`.
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

/// Queries, which change nothing.
impl Searches {
    /// Runs a search. [`Error::Conditions`] says which of its conditions the service refuses.
    pub async fn run(&self, search: &Search) -> Result<Answer, Error> {
        let params = search.to_params();
        let params: Vec<(&str, &str)> = params
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str()))
            .collect();
        let path = ["contexts", &search.context.to_string(), "search"];
        let found = self.client.get(&path, &params).await;
        found.map_err(|error| {
            Error::from(error).or_conditions(|index| search.conditions.at_service_index(index))
        })
    }
}
