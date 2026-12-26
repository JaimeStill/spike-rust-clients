//! Search over the text of the items a context covers.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::num::NonZeroU16;

use native_http::client::Client;
use serde::Deserialize;

use crate::digest::Sha256;
use crate::entry::{Entry, Listed, Unreadable, rows};
use crate::error::{Error, numbered_in};
use crate::filter::{Condition, Field, FieldKind, Op};
use crate::id::{ContextId, ItemId};
use crate::occurrence::{Occurrence, SourceKind};
use crate::phrase::{Phrase, collapsed};
use crate::word::words;

const SNIPPET_WIDTH: usize = 200;
const WORD_SLACK: usize = 30;
/// How many matches a list has at the most, for each of which its item's name is read: the service says no limit to how
/// many items one text is in.
const MOST: usize = 200;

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

/// Why a condition is refused that [repeats](repeated) another.
pub const REPEATED: &str = "a search takes one condition for each field and operator";

/// The places of those that repeat an earlier one's field and operator, which a search takes one of, unless that is
/// [`Op::In`].
pub fn repeated<'a>(conditions: impl IntoIterator<Item = (&'a str, Op)>) -> Vec<usize> {
    let mut seen = HashSet::new();
    let places = conditions.into_iter().enumerate();
    places
        .filter(|(_, (_, op))| *op != Op::In)
        .filter(|(_, own)| !seen.insert(*own))
        .map(|(index, _)| index)
        .collect()
}

impl Conditions {
    /// Takes `conditions`, or says which of them repeat an earlier one's field and operator.
    pub fn new(conditions: Vec<Condition>) -> Result<Self, Error> {
        let refused = repeated(conditions.iter().map(|it| (it.field(), it.op())));
        if refused.is_empty() {
            return Ok(Self(conditions));
        }
        Err(Error::Conditions {
            refused,
            detail: REPEATED.to_owned(),
        })
    }

    /// The conditions, in the order they were given.
    pub fn as_slice(&self) -> &[Condition] {
        &self.0
    }

    /// The places of those that a refusal names, by its own order of them or as the parameters they were sent as.
    fn named_in(&self, detail: &str) -> Vec<usize> {
        let numbered = numbered_in(detail).flat_map(|index| self.at_service_index(index));
        let is_named = |condition: &Condition| {
            let param = format!("{}[{}]=", condition.field(), condition.op().as_str());
            detail.match_indices(&param).any(|(at, _)| {
                let before = detail[..at].chars().next_back();
                before.is_none_or(|it| !it.is_alphanumeric() && it != '_')
            })
        };
        let given = self.0.iter().enumerate();
        let named = given.filter(|(_, it)| is_named(it)).map(|(at, _)| at);
        numbered.chain(named).collect()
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
    /// The source of the text in the item.
    pub source: SourceKind,
}

/// An [`Answer`] as a list of results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matches {
    /// One for each hit and each item it occurs in, in the hits' order: the first of them, where there are very many.
    pub found: Vec<Match>,
    /// How many there are in all.
    pub total: usize,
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
        let phrase = Phrase::new(query);
        let (mut found, mut unreadable, mut total) = (Vec::new(), Vec::new(), 0);
        for hit in &self.hits {
            let hit = match hit {
                Ok(hit) => hit,
                Err(hit) => {
                    unreadable.push(hit.clone());
                    continue;
                }
            };
            let items = distinct(hit.occurrences.iter());
            total += items.len();
            let room = MOST - found.len();
            let snippet = snippet(&hit.text, &phrase);
            for item in items.into_iter().take(room) {
                let sources = hit.occurrences.iter().filter(|it| it.item == item);
                found.push(Match {
                    item,
                    name: names.get(&item).map(|&name| name.clone()),
                    text_sha256: hit.text_sha256,
                    snippet: snippet.clone(),
                    source: SourceKind::told(sources.map(|it| &it.source)),
                });
            }
        }
        Matches {
            found,
            total,
            unreadable,
        }
    }

    /// The items of the [matches](Self::matches) there are, each once, in the hits' order, such as to read their names.
    pub fn items(&self) -> Vec<ItemId> {
        let hits = self.hits.iter().flatten();
        let matches = hits.flat_map(|hit| distinct(hit.occurrences.iter()));
        let mut seen = HashSet::new();
        matches
            .take(MOST)
            .filter(|item| seen.insert(*item))
            .collect()
    }
}

fn distinct<'a>(occurrences: impl Iterator<Item = &'a Occurrence>) -> Vec<ItemId> {
    let mut seen = HashSet::new();
    occurrences
        .map(|occurrence| occurrence.item)
        .filter(|item| seen.insert(*item))
        .collect()
}

fn snippet(text: &str, phrase: &Phrase) -> String {
    let letters = collapsed(text);
    if letters.len() <= SNIPPET_WIDTH {
        return letters.into_iter().collect();
    }
    let found = phrase.first_in(&letters, |letter| *letter);
    let (at, length) = found.map_or((0, 0), |at| (at, phrase.len().min(SNIPPET_WIDTH)));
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
            Error::from(error).or_conditions(|detail| search.conditions.named_in(detail))
        })
    }
}
