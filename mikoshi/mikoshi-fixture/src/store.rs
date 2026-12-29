//! A stand-in Mikoshi: the tree of contexts, their sessions, items with their content and their places, and the
//! uploads that make them, as `domain/contexts`, `domain/chat`, `domain/items`, and `domain/uploads` at `ce3a365`
//! serve them. Its search is plainer than the service's: an item is found by a word that is in its content.

use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use native_http::digest::Digest;
use serde_json::{Value, json};

use crate::answers::{self, DIGEST, PDF, ROOT, SHARE, TOUR, hit, item, occurrence, page, problem};
use crate::chat::TIME;
use crate::contexts::{Context, Contexts, Refusal};
use crate::ingest;
use crate::pages::{List, Part, USUAL, param, params};
use crate::server::{Connection, Received, Service, reply, respond_and_stay};
use crate::sessions::Sessions;
use crate::uploads::Uploads;

/// An item that a [`Store`] holds.
#[derive(Debug, Clone)]
pub struct Held {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its media type.
    pub media_type: String,
    /// Its content.
    pub bytes: Vec<u8>,
    /// The contexts it is placed in.
    pub contexts: Vec<String>,
    /// How far its ingest is, as the service's word for it.
    pub ingest: String,
    /// What an analysis came from, as JSON, or `None` for a file.
    pub origin: Option<String>,
}

impl Held {
    /// A file whose ingest is done.
    pub fn file(id: &str, name: &str, media_type: &str, bytes: &[u8], contexts: &[&str]) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            media_type: media_type.to_owned(),
            bytes: bytes.to_vec(),
            contexts: contexts.iter().map(|&it| it.to_owned()).collect(),
            ingest: "completed".to_owned(),
            origin: None,
        }
    }

    /// The item as a read of it gives it, with what it came from.
    pub fn detail(&self) -> String {
        let mut json = self.json();
        if let Some(origin) = &self.origin {
            json.pop();
            json += &format!(r#","origin":{origin}}}"#);
        }
        json
    }

    /// What happened to its content: one run, which ended as its ingest did.
    pub fn story(&self) -> String {
        let item: Value = serde_json::from_str(&self.json()).unwrap();
        let has_ended = !matches!(&*self.ingest, "pending" | "running");
        let ended = has_ended.then_some(TIME);
        let run = ingest::Run {
            started: Some(TIME),
            processed: ended,
            ended,
            outcome: has_ended.then_some(&*self.ingest),
            ..ingest::Run::queued(0)
        };
        ingest::story(
            item["sha256"].as_str().unwrap(),
            Some(&self.ingest),
            &[run.json()],
        )
    }

    /// The item as a list has it.
    pub fn json(&self) -> String {
        let digest = Digest::of(&self.bytes);
        let digest: String = digest
            .as_bytes()
            .iter()
            .map(|it| format!("{it:02x}"))
            .collect();
        let contexts = serde_json::to_string(&self.contexts).unwrap();
        let kind = if self.origin.is_some() {
            "analysis"
        } else {
            "file"
        };
        item(&self.id, &self.name)
            .replace(r#""type":"file""#, &format!(r#""type":"{kind}""#))
            .replace(
                r#""ingest":"completed""#,
                &format!(r#""ingest":"{}""#, self.ingest),
            )
            .replace("application/pdf", &self.media_type)
            .replace(DIGEST, &digest)
            .replace("745752", &self.bytes.len().to_string())
            .replace(&format!(r#"["{SHARE}"]"#), &contexts)
    }
}

#[derive(Default)]
struct Items {
    /// In the order they were made.
    held: Vec<Held>,
    /// How many were made with an id of the store's, which only goes up, so that no id comes twice.
    made: usize,
}

impl Items {
    fn make(&mut self, name: &str, media_type: &str, bytes: &[u8], contexts: &[&str]) -> Held {
        self.made += 1;
        let id = format!("01a28f0b-0000-7000-8000-{:012}", self.made);
        let held = Held::file(&id, name, media_type, bytes, contexts);
        self.held.push(held.clone());
        held
    }
}

/// What a service holds. Its clones hold the same.
#[derive(Clone)]
pub struct Store {
    /// The contexts, which a test can change as if someone else had.
    pub contexts: Contexts,
    /// The sessions, which a test can change as if someone else had.
    pub sessions: Arc<Mutex<Sessions>>,
    /// The uploads, which a test can have fail.
    pub uploads: Uploads,
    /// How many entries a page holds when a request names no size.
    pub usual: usize,
    items: Arc<Mutex<Items>>,
}

impl Store {
    /// One with [`SHARE`] in the root, [`TOUR`] in share, and no items, whose uploads take pieces of `limit` bytes and
    /// go through what `breaks` makes of them.
    pub fn new(limit: usize, breaks: impl FnOnce(Uploads) -> Uploads) -> Self {
        let items = Arc::new(Mutex::new(Items::default()));
        let made = Arc::clone(&items);
        let uploads = Uploads::new(limit, move |name, media_type, bytes| {
            let mut items = made.lock().unwrap();
            let is_it = |held: &&Held| held.name == name && held.bytes == bytes;
            if let Some(held) = items.held.iter().find(is_it) {
                return (200, held.json());
            }
            (201, items.make(name, media_type, bytes, &[]).json())
        });
        let tree = [
            Context::new(SHARE, ROOT, "share"),
            Context::new(TOUR, SHARE, "tour"),
        ];
        Self {
            contexts: Contexts::new(tree, |count| format!("01a28f0b-0000-7000-9000-{count:012}")),
            sessions: Arc::default(),
            uploads: breaks(uploads),
            usual: USUAL,
            items,
        }
    }

    /// One whose tour holds two items, each about a ghost. [`PDF`], which is `a.pdf`, has the greater id, so it is the
    /// last of them in a list.
    pub fn usual() -> Self {
        let store = Self::new(1 << 20, |it| it);
        store.put(Held::file(
            PDF,
            "a.pdf",
            "application/pdf",
            b"a ghost",
            &[TOUR],
        ));
        store.add("b.pdf", "application/pdf", b"another ghost", &[TOUR]);
        store
    }

    /// Adds an item as if someone else had made it.
    pub fn add(&self, name: &str, media_type: &str, bytes: &[u8], contexts: &[&str]) -> Held {
        let mut items = self.items.lock().unwrap();
        items.make(name, media_type, bytes, contexts)
    }

    /// Adds an item with an id of the test's own, or puts it in the place of the one with its id.
    pub fn put(&self, item: Held) {
        let mut items = self.items.lock().unwrap();
        items.held.retain(|it| it.id != item.id);
        items.held.push(item);
    }

    /// Takes away the item `id`.
    pub fn remove(&self, id: &str) {
        self.items.lock().unwrap().held.retain(|held| held.id != id);
    }

    /// The items, in the order they were made.
    pub fn items(&self) -> Vec<Held> {
        self.items.lock().unwrap().held.clone()
    }

    /// A service with this store. `special` answers first, and says whether it did.
    pub fn serve(
        &self,
        special: impl Fn(&Received, &mut TcpStream) -> bool + Send + Sync + 'static,
    ) -> Service {
        let (tears, answers) = (self.clone(), self.clone());
        Service::tearing(
            move |request| {
                let is_upload = request.line.contains("/api/uploads");
                is_upload.then(|| tears.uploads.tear(request)).flatten()
            },
            move |request, stream| {
                if special(request, stream) {
                    return Connection::Closes;
                }
                answers.answer_any(request, stream)
            },
        )
    }

    /// Answers a request, and one that it has no route for as the service does.
    pub fn answer_any(&self, request: &Received, stream: &mut TcpStream) -> Connection {
        self.answer(request, stream).unwrap_or_else(|| {
            let (status, body) = problem(404, "", "");
            respond_and_stay(stream, status, &body)
        })
    }

    /// The items that `context` covers: those placed in it or beneath it, and those a filter of a query context there
    /// selects from every item.
    fn covered(&self, context: &str) -> Result<Vec<Held>, Refusal> {
        self.contexts.check(context)?;
        let scope = self.contexts.subtree(context);
        let is_covered = |held: &Held| {
            scope.iter().any(|it| match &it.filter {
                None => held.contexts.contains(&it.id),
                Some(filter) => is_selected(held, filter),
            })
        };
        let mut items = self.items();
        items.retain(is_covered);
        Ok(items)
    }

    /// Answers a read of the items a context covers.
    fn below(&self, context: &str, query: &str) -> Result<(u16, String), Refusal> {
        let part = Part::of(query, self.usual)?;
        let covered = List {
            base: "covered",
            all: self.covered(context)?,
            key: |it: &Held| vec![it.id.clone()],
            is_descending: false,
        };
        Ok((200, part.answer(covered, Held::json)?))
    }

    /// Answers a search among the items a context covers, and that the query's conditions select.
    fn search(&self, context: &str, query: &str) -> Result<(u16, String), Refusal> {
        let part = Part::of(query, self.usual)?;
        let word = param(query, "q").ok_or_else(|| {
            let empty = r#"query q="": a search requires a non-empty query"#;
            problem(400, empty, "")
        })?;
        let conditions = params(query).filter_map(|(name, value)| {
            let (field, op) = name.strip_suffix(']')?.split_once('[')?;
            Some(json!({ "field": field, "op": op, "value": value }))
        });
        let conditions = Value::Array(conditions.collect());
        let mut items = self.covered(context)?;
        items.retain(|held| is_selected(held, &conditions));
        let texts = items
            .iter()
            .map(|held| (held, String::from_utf8_lossy(&held.bytes)));
        let found = texts.filter(|(_, text)| text.contains(&word));
        let hits: Vec<String> = found
            .take(part.size)
            .map(|(held, text)| hit(&text, &[occurrence(&held.id, "text")]))
            .collect();
        Ok((200, answers::answer(&hits, r#"{"ran":true}"#)))
    }

    /// Answers a request that is about contexts, sessions, uploads, items, or their places. It says what
    /// becomes of the connection, or nothing where the request was about something else.
    pub fn answer(&self, request: &Received, stream: &mut TcpStream) -> Option<Connection> {
        if let Some((status, body)) = self.contexts.answer(request, self.usual) {
            return Some(respond_and_stay(stream, status, &body));
        }
        let (method, target) = request.line.split_once(' ').unwrap();
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let parts: Vec<&str> = path.split('/').skip(2).collect();
        let missing = || problem(404, "", "");
        let asked = (method, &parts[..], query);
        let mut sessions = self.sessions.lock().unwrap();
        let of_sessions = sessions.answer(&self.contexts, asked, request, self.usual);
        drop(sessions);
        let of_items = match parts[..] {
            ["contexts", context, "items"] if method == "GET" => Some(self.below(context, query)),
            ["contexts", context, "search"] if method == "GET" => Some(self.search(context, query)),
            _ => None,
        };
        if let Some(answer) = of_sessions.or(of_items) {
            let (status, body) = answer.unwrap_or_else(|refusal| refusal);
            return Some(respond_and_stay(stream, status, &body));
        }
        let mut all = match parts[..] {
            ["uploads", ..] => {
                self.uploads.answer(request, stream);
                return Some(Connection::Closes);
            }
            ["items", ..] | ["contexts", _, "items", _] => self.items.lock().unwrap(),
            _ => return None,
        };
        let items = &mut all.held;
        let id = parts.last().copied().unwrap_or_default();
        if let ("PUT", ["contexts", context, "items", _]) = (method, &parts[..])
            && let Err((status, body)) = self.contexts.check_explicit(context)
        {
            return Some(respond_and_stay(stream, status, &body));
        }
        let (status, body) = match (method, &parts[..]) {
            ("GET", ["items"]) => {
                let query = query.strip_prefix("sha256=").unwrap();
                let sha256 = query.split('&').next().unwrap_or(query);
                let found = items.iter().map(Held::json);
                (
                    200,
                    page(&found.filter(|it| it.contains(sha256)).collect::<Vec<_>>()),
                )
            }
            ("GET", ["items", id, "content"]) => {
                if let Some(held) = items.iter().find(|held| held.id == *id) {
                    let headers = [("Content-Type", held.media_type.as_str())];
                    let length = held.bytes.len().to_string();
                    let headers = [headers[0], ("Content-Length", &length)];
                    reply(stream, 200, &headers, &held.bytes);
                    return Some(Connection::Closes);
                }
                missing()
            }
            ("GET", ["items", id, "ingest"]) => {
                let held = items.iter().find(|held| held.id == *id);
                held.map_or_else(
                    || problem(404, "the item does not exist", ""),
                    |held| (200, held.story()),
                )
            }
            ("GET", ["items", id]) => {
                let held = items.iter().find(|held| held.id == *id);
                held.map_or_else(missing, |held| (200, held.detail()))
            }
            ("DELETE", ["items", id]) => {
                let count = items.len();
                items.retain(|held| held.id != *id);
                if items.len() < count {
                    (204, String::new())
                } else {
                    missing()
                }
            }
            (_, ["contexts", context, "items", _]) => {
                let held = items.iter_mut().find(|held| held.id == id);
                let is_there = held
                    .as_ref()
                    .is_some_and(|it| it.contexts.iter().any(|it| it == context));
                match (method, held) {
                    ("GET", _) if is_there => (204, String::new()),
                    ("PUT", Some(held)) => {
                        if !is_there {
                            held.contexts.push((*context).to_owned());
                        }
                        (204, String::new())
                    }
                    _ => missing(),
                }
            }
            _ => return None,
        };
        Some(respond_and_stay(stream, status, &body))
    }
}

/// Whether every condition of `filter` selects an item. It knows equality, a time that is no earlier than another, and
/// that there is none, which is all the tests filter by.
fn is_selected(held: &Held, filter: &Value) -> bool {
    let item: Value = serde_json::from_str(&held.json()).unwrap();
    let mut conditions = filter.as_array().unwrap().iter();
    conditions.all(|condition| {
        let (has, asked) = (
            &item[condition["field"].as_str().unwrap()],
            &condition["value"],
        );
        match condition["op"].as_str().unwrap() {
            "eq" => has == asked,
            "null" => has.is_null(),
            "ge" => {
                // Both in UTC, so up to the second they stand in the order of their letters.
                let to_second = |it: &Value| {
                    let time = it.as_str().unwrap();
                    assert!(time.ends_with('Z'), "{condition}");
                    time[..19].to_owned()
                };
                let (has, asked) = (to_second(has), to_second(asked));
                has >= asked
            }
            _ => panic!("{condition}"),
        }
    })
}
