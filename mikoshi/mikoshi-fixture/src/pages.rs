//! The pages of a list, as `web.ParseQuery` reads what a query asks for with the limits of `config.json`, and as
//! `sqlate` goes on from a cursor: after the entry it names, whatever has come or gone since. A cursor here is plain
//! JSON, where the service's says nothing to a reader.

use serde_json::{Value, json};

use crate::answers::problem;
use crate::contexts::Refusal;

/// The most entries a page holds when a query names no size, as `config.json` has it.
pub const USUAL: usize = 20;
const MOST: usize = 100;

fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'+' => b' ',
            b'%' => {
                let digits = [rest.next().unwrap(), rest.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
            }
            byte => byte,
        });
    }
    String::from_utf8(bytes).unwrap()
}

/// The parameters of `query` and their texts, decoded.
pub(crate) fn params(query: &str) -> impl Iterator<Item = (String, String)> {
    let pairs = query.split('&').filter_map(|it| it.split_once('='));
    pairs.map(|(name, text)| (decoded(name), decoded(text)))
}

/// The parameter `name` of `query`, or `None` when it is missing or empty, which the service doesn't tell apart.
pub(crate) fn param(query: &str, name: &str) -> Option<String> {
    let (_, text) = params(query).find(|it| it.0 == name)?;
    Some(text).filter(|it| !it.is_empty())
}

/// A list that is read a page at a time.
pub(crate) struct List<T> {
    /// What a cursor of it says it is from.
    pub base: &'static str,
    /// All of it, in any order.
    pub all: Vec<T>,
    /// What it is ordered by, which no two of its entries share.
    pub key: fn(&T) -> Vec<String>,
    /// Whether the last key comes first.
    pub is_descending: bool,
}

/// The part of a list that a query asks for.
pub(crate) struct Part {
    /// The most entries it holds.
    pub size: usize,
    page: usize,
    cursor: Option<String>,
}

impl Part {
    /// What `query` asks for, `usual` entries when it names no size.
    pub fn of(query: &str, usual: usize) -> Result<Self, Refusal> {
        let refused = |name: &str, text: &str, why: &str| {
            problem(400, &format!("query {name}={text:?}: {why}"), "")
        };
        let number = |name, other| match param(query, name) {
            None => Ok(other),
            Some(text) => match text.parse() {
                Ok(number) if number > 0 => Ok(number),
                _ => Err(refused(name, &text, "must be an integer of at least 1")),
            },
        };
        let (page, size) = (number("page", 1)?, number("size", usual)?);
        if size > MOST {
            return Err(refused("size", &size.to_string(), "must be at most 100"));
        }
        let cursor = param(query, "cursor");
        if let Some(cursor) = &cursor
            && param(query, "page").is_some()
        {
            return Err(refused("cursor", cursor, "cannot be combined with page"));
        }
        Ok(Self { size, page, cursor })
    }

    /// The answer with this part of `list`, each entry as `json` writes it. A read by cursor is counted too, and has no
    /// number.
    pub fn answer<T>(&self, list: List<T>, json: fn(&T) -> String) -> Result<String, Refusal> {
        let List { base, key, .. } = list;
        let mut all: Vec<(Vec<String>, T)> =
            list.all.into_iter().map(|it| (key(&it), it)).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        if list.is_descending {
            all.reverse();
        }
        let from = match &self.cursor {
            None => (self.page - 1).saturating_mul(self.size),
            Some(cursor) => {
                let last = after(cursor, base)?;
                all.partition_point(|(key, _)| *key == last || (*key < last) != list.is_descending)
            }
        };
        let here: Vec<&(Vec<String>, T)> = all.iter().skip(from).take(self.size).collect();
        let more = from.saturating_add(here.len()) < all.len();
        let mut end = String::new();
        if self.cursor.is_none() {
            end += &format!(r#","page":{}"#, self.page);
        }
        if let Some((last, _)) = here.last()
            && more
        {
            let next = json!({ "base": base, "values": last }).to_string();
            end += &format!(r#","next":{}"#, Value::from(next));
        }
        let here: Vec<String> = here.iter().map(|(_, it)| json(it)).collect();
        let (here, size, total) = (here.join(","), self.size, all.len());
        Ok(format!(
            r#"{{"items":[{here}],"size":{size},"total":{total},"more":{more}{end}}}"#
        ))
    }
}

/// The key of the entry that `cursor` goes on after, in the list `base`.
fn after(cursor: &str, base: &str) -> Result<Vec<String>, Refusal> {
    let refused = |detail| problem(400, detail, "");
    let malformed = || refused("query: cursor is malformed");
    let cursor: Value = serde_json::from_str(cursor).unwrap_or_default();
    let from = cursor["base"].as_str().ok_or_else(malformed)?;
    if from != base {
        let foreign = "query: cursor was issued for another base, ordering, or filters";
        return Err(refused(foreign));
    }
    let values = cursor["values"].as_array().ok_or_else(malformed)?;
    let values = values.iter().map(|it| it.as_str().map(str::to_owned));
    values.collect::<Option<_>>().ok_or_else(malformed)
}
