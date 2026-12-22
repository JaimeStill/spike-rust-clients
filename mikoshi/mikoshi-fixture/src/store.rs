//! A stand-in Mikoshi: the tree of contexts, their sessions, items with their content and their places, and the
//! uploads that make them, as `domain/contexts`, `domain/chat`, `domain/items`, and `domain/uploads` at `ce3a365`
//! serve them. Its search is plainer than the service's: an item is found by a word that is in its content.

use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use native_http::digest::Digest;

use crate::answers::{self, DIGEST, PDF, ROOT, SHARE, TOUR, hit, item, occurrence, page, problem};
use crate::contexts::{Context, Contexts, Part, param};
use crate::server::{Received, Service, reply, respond};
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
}

impl Held {
    /// The item as the service sends it.
    pub fn json(&self) -> String {
        let digest = Digest::of(&self.bytes);
        let digest: String = digest
            .as_bytes()
            .iter()
            .map(|it| format!("{it:02x}"))
            .collect();
        let contexts = serde_json::to_string(&self.contexts).unwrap();
        item(&self.id, &self.name)
            .replace("application/pdf", &self.media_type)
            .replace(DIGEST, &digest)
            .replace("745752", &self.bytes.len().to_string())
            .replace(&format!(r#"["{SHARE}"]"#), &contexts)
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
    items: Arc<Mutex<Vec<Held>>>,
}

impl Store {
    /// One with [`SHARE`] in the root, [`TOUR`] in share, and no items, whose uploads take pieces of `limit` bytes and go through what `breaks` makes
    /// of them.
    pub fn new(limit: usize, breaks: impl FnOnce(Uploads) -> Uploads) -> Self {
        let items = Arc::new(Mutex::new(Vec::new()));
        let made = Arc::clone(&items);
        let uploads = Uploads::new(limit, move |name, media_type, bytes| {
            let mut items = made.lock().unwrap();
            let is_it = |held: &&Held| held.name == name && held.bytes == bytes;
            if let Some(held) = items.iter().find(is_it) {
                return (200, held.json());
            }
            let held = Held {
                id: format!("01a28f0b-0000-7000-8000-{:012}", items.len() + 1),
                name: name.to_owned(),
                media_type: media_type.to_owned(),
                bytes: bytes.to_vec(),
                contexts: Vec::new(),
            };
            let json = held.json();
            items.push(held);
            (201, json)
        });
        let tree = [
            Context::new(SHARE, ROOT, "share"),
            Context::new(TOUR, SHARE, "tour"),
        ];
        Self {
            contexts: Contexts::new(tree, |count| format!("01a28f0b-0000-7000-9000-{count:012}")),
            sessions: Arc::default(),
            uploads: breaks(uploads),
            items,
        }
    }

    /// One whose tour holds two items, [`PDF`] the first of them, each about a ghost.
    pub fn usual() -> Self {
        let store = Self::new(1 << 20, |it| it);
        store.items.lock().unwrap().push(Held {
            id: PDF.to_owned(),
            name: "a.pdf".to_owned(),
            media_type: "application/pdf".to_owned(),
            bytes: b"a ghost".to_vec(),
            contexts: vec![TOUR.to_owned()],
        });
        store.add("b.pdf", "application/pdf", b"another ghost", &[TOUR]);
        store
    }

    /// Adds an item as if someone else had made it.
    pub fn add(&self, name: &str, media_type: &str, bytes: &[u8], contexts: &[&str]) -> Held {
        let mut items = self.items.lock().unwrap();
        let held = Held {
            id: format!("01a28f0b-0000-7000-8000-{:012}", items.len() + 1),
            name: name.to_owned(),
            media_type: media_type.to_owned(),
            bytes: bytes.to_vec(),
            contexts: contexts.iter().map(|&it| it.to_owned()).collect(),
        };
        items.push(held.clone());
        held
    }

    /// The items, in the order they were made.
    pub fn items(&self) -> Vec<Held> {
        self.items.lock().unwrap().clone()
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
                if !special(request, stream) && !answers.answer(request, stream) {
                    let (status, body) = problem(404, "no such thing", "");
                    respond(stream, status, &body);
                }
            },
        )
    }

    /// The items placed in `context` or beneath it, in the order they were made.
    fn covered(&self, context: &str) -> Result<Vec<Held>, (u16, String)> {
        let explicit = self.contexts.find(context);
        let explicit = explicit.map_err(|_| problem(404, "the context does not exist", ""))?;
        assert!(
            explicit.filter.is_none(),
            "what a filter selects isn't here"
        );
        let scope = self.contexts.subtree(context);
        let mut items = self.items();
        items.retain(|held| held.contexts.iter().any(|it| scope.contains(it)));
        Ok(items)
    }

    /// Answers a read of the items a context covers, or a search among them.
    fn below(&self, context: &str, view: &str, query: &str) -> (u16, String) {
        let items = match self.covered(context) {
            Ok(items) => items,
            Err(refusal) => return refusal,
        };
        if view == "search" {
            let word = param(query, "q").unwrap();
            let texts = items
                .iter()
                .map(|held| (held, String::from_utf8_lossy(&held.bytes)));
            let found = texts.filter(|(_, text)| text.contains(word));
            let hits: Vec<String> = found
                .map(|(held, text)| hit(&text, &[occurrence(&held.id, "text")]))
                .collect();
            return (200, answers::answer(&hits, r#"{"ran":true}"#));
        }
        let part = Part::of(query);
        let here = items.iter().skip(part.from).take(part.size);
        let here: Vec<String> = here.map(Held::json).collect();
        (200, part.page(&here, items.len()))
    }

    /// Answers a request that is about contexts, sessions, uploads, items, or their places, and says whether it was.
    pub fn answer(&self, request: &Received, stream: &mut TcpStream) -> bool {
        if let Some((status, body)) = self.contexts.answer(request) {
            respond(stream, status, &body);
            return true;
        }
        let (method, target) = request.line.split_once(' ').unwrap();
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let parts: Vec<&str> = path.split('/').skip(2).collect();
        let missing = || problem(404, "not found", "");
        if let ["contexts", context, "sessions"] = parts[..]
            && self.contexts.find(context).is_err()
        {
            let (status, body) = problem(404, "the context does not exist", "");
            respond(stream, status, &body);
            return true;
        }
        let of_sessions = self.sessions.lock().unwrap().answer(method, &parts, query);
        if let Some((status, body)) = of_sessions {
            respond(stream, status, &body);
            return true;
        }
        let mut items = match parts[..] {
            ["contexts", context, view @ ("items" | "search")] if method == "GET" => {
                let (status, body) = self.below(context, view, query);
                respond(stream, status, &body);
                return true;
            }
            ["uploads", ..] => {
                self.uploads.answer(request, stream);
                return true;
            }
            ["items", ..] | ["contexts", _, "items", _] => self.items.lock().unwrap(),
            _ => return false,
        };
        let id = parts.last().copied().unwrap_or_default();
        let (status, body) = match (method, &parts[..]) {
            ("GET", ["items"]) => {
                let sha256 = query.strip_prefix("sha256=").unwrap();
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
                    return true;
                }
                missing()
            }
            ("GET", ["items", id]) => {
                let held = items.iter().find(|held| held.id == *id);
                held.map_or_else(missing, |held| (200, held.json()))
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
            _ => return false,
        };
        respond(stream, status, &body);
        true
    }
}
