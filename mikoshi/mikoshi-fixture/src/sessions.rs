//! The sessions of the contexts, as Mikoshi's `domain/chat` at `48492f0` lists, finds, reads, makes, names and deletes them, or as
//! an [older one](Sessions::is_older) does, and as it finds what was said in them at `d9cb1e7`. What an agent says in one is a stream, which each test scripts.

use serde_json::{Value, json};

use crate::answers::problem;
use crate::chat::{Held, TIME, conversation, numbered, session, transcript};
use crate::contexts::{Context, Contexts, Refusal};
use crate::pages::{List, Part, param, params};
use crate::server::Received;

/// A session that [`Sessions`] holds.
#[derive(Debug, Clone)]
pub struct Kept {
    /// Its id.
    pub id: String,
    /// The context it is in.
    pub context: String,
    /// What it is called, or `None` where nothing named it yet.
    pub name: Option<String>,
    /// Whether a person saved it.
    pub is_saved: bool,
    /// When something last happened in it, as the service writes it.
    pub active: String,
    /// Whether an answer holds it, so that it can't be deleted.
    pub is_answering: bool,
    /// What is in it.
    pub held: Held,
}

impl Kept {
    /// One in `context` that nobody saved.
    pub fn new(id: &str, context: &str, held: Held) -> Self {
        Self {
            id: id.to_owned(),
            context: context.to_owned(),
            name: None,
            is_saved: false,
            active: TIME.to_owned(),
            is_answering: false,
            held,
        }
    }

    /// `json`, which is of a session, with what this one is.
    fn own(&self, json: &str) -> String {
        let mut json: Value = serde_json::from_str(json).unwrap();
        json["context_id"] = json!(self.context);
        json["name"] = json!(self.name);
        json["saved"] = json!(self.is_saved);
        json["active_at"] = json!(self.active);
        json.to_string()
    }

    /// Whether a call of its own or of a sub-agent's waits for a person.
    fn needs_decision(&self) -> bool {
        let is_paused = |it: &String| {
            let child: Value = serde_json::from_str(it).unwrap();
            child["status"] == "paused"
        };
        !self.held.pending.is_empty() || self.held.children.iter().any(is_paused)
    }

    /// The session as the list of every context's has it, on this path.
    fn listed(&self, path: &[Context]) -> String {
        let path: Vec<_> = path.iter().map(|it| (&*it.id, &*it.name)).collect();
        conversation(&self.row(), &path, self.needs_decision())
    }

    /// One of its turns as the search of what was said has it, on this path.
    fn found(&self, path: &[Context], turn: &Value, (by, passage): (&str, String)) -> Value {
        let path = path
            .iter()
            .map(|it| json!({ "id": it.id, "name": it.name }));
        json!({
            "said_at": turn["created_at"],
            "session_id": self.id,
            "seq": turn["seq"],
            "context_id": self.context,
            "name": self.name,
            "path": path.collect::<Vec<_>>(),
            "role": by,
            "passage": passage,
        })
    }

    /// The session as a list has it.
    pub fn row(&self) -> String {
        self.own(&session(&self.id))
    }

    /// The session with what is in it, as a read of it gives.
    pub fn json(&self) -> String {
        self.own(&transcript(&self.id, &self.held))
    }
}

/// What the service says of a search of it that took too long.
pub const TOO_LONG: &str = "the search took too long and was ended";

/// The messages of `turn` as it has them, each with who said it. What a call or a sub-agent gave is no message.
fn messages(turn: &Value) -> Vec<(String, String)> {
    let items = turn["items"].as_array().unwrap().iter();
    let messages = items.filter(|it| it["type"] == "message");
    messages
        .map(|it| {
            let parts = it["content"].as_array().unwrap().iter();
            let text: String = parts.filter_map(|it| it["text"].as_str()).collect();
            (it["role"].as_str().unwrap().to_owned(), text)
        })
        .collect()
}

fn missing() -> Refusal {
    problem(404, "the session does not exist", "")
}

/// The sessions a service holds.
#[derive(Debug, Clone, Default)]
pub struct Sessions {
    /// All of them, in any order.
    pub all: Vec<Kept>,
    /// The number of the last one made, whose id is [`numbered`] by it.
    pub made: u32,
    /// Whether the service is older than `0f778cb`: it names no session, says nothing of how long it keeps one, and can't list
    /// those of every context, rename one or delete one.
    pub is_older: bool,
    /// Whether the service is one that lists the sessions of every context and finds none among them, as at `0f778cb`.
    pub finds_none: bool,
    /// Whether the service can't find what was said, as at `48492f0`.
    pub finds_no_words: bool,
    /// Whether each search of what was said takes too long.
    pub is_slow: bool,
}

/// The context that `query` looks in, where it names one, and its words in small letters.
fn sought(contexts: &Contexts, query: &str) -> Result<(Option<String>, String), Refusal> {
    let within = param(query, "context");
    if let Some(within) = &within {
        contexts.check(within)?;
    }
    let words = param(query, "q").unwrap_or_default().to_lowercase();
    if words.chars().count() > 200 {
        return Err(problem(400, "q is longer than 200 characters", ""));
    }
    Ok((within, words))
}

/// The passage of what was `said` that has the most of the words, on one line, and who said it. As the service does, it takes
/// 200 letters, of which 60 are before the first of those words, and cuts between words where one ends within 20 letters.
fn passage<'a>(said: &'a [(String, String)], words: &str) -> (&'a str, String) {
    const LONG: usize = 200;
    const LEAD: usize = 60;
    const SLACK: usize = 20;
    let words: Vec<_> = words.split_whitespace().collect();
    let mut best = (0, "", Vec::new(), 0);
    for (by, text) in said {
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let small = line.to_lowercase();
        for from in words.iter().filter_map(|it| small.find(it)) {
            let window: String = small[from..].chars().take(LONG - LEAD).collect();
            let held = words.iter().filter(|it| window.contains(**it)).count();
            if held > best.0 {
                let at = small[..from].chars().count();
                best = (held, by, line.chars().collect(), at);
            }
        }
    }
    let (_, by, line, at) = best;
    let mut from = at.saturating_sub(LEAD).min(line.len().saturating_sub(LONG));
    let mut to = line.len().min(from + LONG);
    let (is_cut, goes_on) = (from > 0, to < line.len());
    if is_cut {
        let mut near = line[from..at.min(from + SLACK)].iter();
        from += near.position(|it| *it == ' ').map_or(0, |it| it + 1);
    }
    if goes_on {
        let near = line[to - SLACK..=to].iter();
        to -= near.rev().position(|it| *it == ' ').unwrap_or_default();
    }
    let cut = |it: bool| if it { "\u{2026}" } else { "" };
    let text: String = line[from..to].iter().collect();
    (by, format!("{}{text}{}", cut(is_cut), cut(goes_on)))
}

/// As a service answers that has no such route, or none by this method.
fn no_route(status: u16) -> Refusal {
    problem(status, "", "")
}

impl Sessions {
    /// Those of a service that is [older](Self::is_older), and holds none yet.
    pub fn old() -> Self {
        Self {
            is_older: true,
            ..Self::default()
        }
    }

    /// Those in `context`, in any order.
    fn of(&self, context: &str) -> Vec<&Kept> {
        self.all.iter().filter(|it| it.context == context).collect()
    }

    /// One session, which has to be in `context`.
    pub fn find(&self, context: &str, id: &str) -> Result<&Kept, Refusal> {
        let mut all = self.all.iter();
        let found = all.find(|it| it.context == context && it.id == id);
        found.ok_or_else(missing)
    }

    /// What is in the session `id`, for a test to change as if it had happened there.
    pub fn held(&mut self, id: &str) -> &mut Held {
        let found = self.all.iter_mut().find(|it| it.id == id);
        &mut found.unwrap().held
    }

    /// `json`, a session's, as this service writes it.
    fn written(&self, json: String) -> String {
        if !self.is_older {
            return json;
        }
        let mut json: Value = serde_json::from_str(&json).unwrap();
        let members = json.as_object_mut().unwrap();
        members.remove("name");
        members.remove("expires_at");
        json.to_string()
    }

    /// Gives a session another name, as the service keeps one.
    fn rename(&mut self, context: &str, id: &str, name: &str) -> Result<&Kept, Refusal> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            return Err(problem(400, "name must not be blank", ""));
        }
        if name.chars().count() > 200 {
            return Err(problem(400, "name must be at most 200 characters", ""));
        }
        let mut all = self.all.iter_mut();
        let found = all.find(|it| it.context == context && it.id == id);
        let found = found.ok_or_else(missing)?;
        found.name = Some(name);
        Ok(found)
    }

    /// Deletes a session that no answer holds.
    fn delete(&mut self, context: &str, id: &str) -> Result<(), Refusal> {
        if self.find(context, id)?.is_answering {
            return Err(problem(409, "another answer holds the session", ""));
        }
        self.all.retain(|it| it.id != id);
        Ok(())
    }

    /// One page of those of every context that is there, the latest active first, or of those that `query` finds: in a context
    /// and beneath it, by words of their names and of their contexts'.
    fn every(&self, contexts: &Contexts, query: &str, usual: usize) -> Result<String, Refusal> {
        let part = Part::of(query, usual)?;
        let known = |name: &str| match name {
            "page" | "size" | "cursor" => true,
            "q" | "context" => !self.finds_none,
            _ => false,
        };
        if let Some((name, _)) = params(query).find(|it| !known(&it.0)) {
            return Err(problem(400, &format!("sessions take no {name}"), ""));
        }
        let (within, words) = sought(contexts, query)?;
        let is_sought = |kept: &Kept, path: &[Context]| {
            // Every path begins with the root, so its name isn't among them.
            let names = path.iter().skip(1).map(|it| it.name.as_str());
            let names: Vec<_> = kept.name.as_deref().into_iter().chain(names).collect();
            let names = names.join(" ").to_lowercase();
            let is_within = within
                .as_ref()
                .is_none_or(|within| path.iter().any(|it| it.id == *within));
            is_within && words.split_whitespace().all(|it| names.contains(it))
        };
        let there = self.all.iter();
        let there = there.filter_map(|it| Some((it, contexts.path(&it.context).ok()?)));
        let there = there.filter(|(kept, path)| is_sought(kept, path));
        let sessions = List {
            base: "every-session",
            all: there.collect(),
            key: |it: &(&Kept, Vec<Context>)| vec![it.0.active.clone(), it.0.id.clone()],
            is_descending: true,
        };
        part.answer(sessions, |(kept, path)| kept.listed(path))
    }

    /// One page of the turns in which each of the words of `query` was said, the latest first, in every context that is there or
    /// in one and beneath it.
    fn said(&self, contexts: &Contexts, query: &str, usual: usize) -> Result<String, Refusal> {
        let part = Part::of(query, usual)?;
        let is_known = |name: &str| matches!(name, "page" | "size" | "cursor" | "q" | "context");
        if let Some((name, _)) = params(query).find(|it| !is_known(&it.0)) {
            return Err(problem(400, &format!("sessions take no {name}"), ""));
        }
        let (within, words) = sought(contexts, query)?;
        if words.split_whitespace().all(|it| it.chars().count() < 2) {
            let why = "q must hold a word of at least 2 characters";
            return Err(problem(400, why, ""));
        }
        if self.is_slow {
            return Err(problem(504, TOO_LONG, ""));
        }
        let mut found = Vec::new();
        for kept in &self.all {
            let Ok(path) = contexts.path(&kept.context) else {
                continue;
            };
            if within
                .as_ref()
                .is_some_and(|it| path.iter().all(|step| step.id != *it))
            {
                continue;
            }
            for turn in &kept.held.turns {
                let turn: Value = serde_json::from_str(turn).unwrap();
                let said = messages(&turn);
                let whole: Vec<_> = said.iter().map(|it| it.1.to_lowercase()).collect();
                let whole = whole.join("\n");
                if words.split_whitespace().all(|it| whole.contains(it)) {
                    found.push(kept.found(&path, &turn, passage(&said, &words)));
                }
            }
        }
        let turns = List {
            base: "said",
            all: found,
            key: |it| {
                let seq = format!("{:09}", it["seq"].as_u64().unwrap());
                let of = |name: &str| it[name].as_str().unwrap().to_owned();
                vec![of("said_at"), of("session_id"), seq]
            },
            is_descending: true,
        };
        let page = part.answer(turns, Value::to_string)?;
        let mut page: Value = serde_json::from_str(&page).unwrap();
        // It counts none.
        page.as_object_mut().unwrap().remove("total");
        Ok(page.to_string())
    }

    /// Makes a session in `context`.
    pub fn create(&mut self, context: &str) -> &Kept {
        self.made += 1;
        let made = Kept::new(&numbered(self.made), context, Held::default());
        self.all.push(made);
        &self.all[self.all.len() - 1]
    }

    /// The status and the body that answer `method` on `parts` of a path beneath `/api`, or `None` when they aren't
    /// about sessions alone. A page holds `usual` sessions when `query` names no size.
    pub(crate) fn answer(
        &mut self,
        contexts: &Contexts,
        (method, parts, query): (&str, &[&str], &str),
        sent: &Received,
        usual: usize,
    ) -> Option<Result<(u16, String), Refusal>> {
        Some(match (method, parts) {
            ("GET", ["sessions"]) if self.is_older => Err(no_route(404)),
            ("PUT" | "DELETE", ["contexts", _, "sessions", _]) if self.is_older => {
                Err(no_route(405))
            }
            ("GET", ["sessions", "said"]) => {
                if self.is_older || self.finds_none || self.finds_no_words {
                    Err(no_route(404))
                } else {
                    self.said(contexts, query, usual).map(|it| (200, it))
                }
            }
            ("GET", ["sessions"]) => self.every(contexts, query, usual).map(|it| (200, it)),
            ("PUT", ["contexts", context, "sessions", id]) => {
                let sent: Value = serde_json::from_str(&sent.body).unwrap();
                let there = contexts.find(context).map_err(|_| missing());
                let renamed = there.and_then(|_| {
                    self.rename(context, id, sent["name"].as_str().unwrap_or_default())
                });
                renamed.map(|kept| (200, kept.row()))
            }
            ("DELETE", ["contexts", context, "sessions", id]) => {
                let there = contexts.find(context).map_err(|_| missing());
                let deleted = there.and_then(|_| self.delete(context, id));
                deleted.map(|()| (204, String::new()))
            }
            ("POST", ["contexts", context, "sessions"]) => contexts.check(context).map(|()| {
                let made = self.create(context).row();
                (201, self.written(made))
            }),
            ("GET", ["contexts", context, "sessions"]) => Part::of(query, usual).and_then(|part| {
                contexts.check(context)?;
                let sessions = List {
                    base: "sessions",
                    all: self.of(context),
                    key: |it| vec![it.id.clone()],
                    is_descending: true,
                };
                let json = if self.is_older {
                    |it: &&Kept| Sessions::old().written(it.row())
                } else {
                    |it: &&Kept| it.row()
                };
                Ok((200, part.answer(sessions, json)?))
            }),
            ("GET", ["contexts", context, "sessions", id]) => {
                // A session goes with its context.
                let there = contexts.find(context).map_err(|_| missing());
                let found = there.and_then(|_| self.find(context, id));
                found.map(|kept| (200, self.written(kept.json())))
            }
            _ => return None,
        })
    }
}
