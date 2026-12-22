//! The tree of contexts, as Mikoshi's `domain/contexts` at `ce3a365` keeps and serves it: children by name, a name
//! once among siblings, nothing beneath a query context, a root that stays, and a delete that has to name how many
//! go with it. Its cursors are plain numbers, where the service's say nothing to a reader.

use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::answers::{ROOT, problem};
use crate::server::Received;

/// A context that [`Contexts`] holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    /// Its id.
    pub id: String,
    /// The context it is in, or `None` for the root.
    pub parent: Option<String>,
    /// Its name.
    pub name: String,
    /// The conditions that make it a query context, as JSON, or `None` for an explicit one.
    pub filter: Option<Value>,
}

impl Context {
    /// An explicit context in `parent`.
    pub fn new(id: &str, parent: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            parent: Some(parent.to_owned()),
            name: name.to_owned(),
            filter: None,
        }
    }

    /// The root.
    pub fn root() -> Self {
        Self {
            parent: None,
            ..Self::new(ROOT, "", "root")
        }
    }

    /// The context as the service sends it.
    pub fn json(&self) -> String {
        let text = |text: &str| serde_json::to_string(text).unwrap();
        let (id, name) = (&self.id, text(&self.name));
        let parent = self.parent.as_deref().map_or("null".to_owned(), text);
        let (kind, filter) = match &self.filter {
            Some(filter) => ("query", filter.to_string()),
            None => ("explicit", "null".to_owned()),
        };
        format!(
            r#"{{"id":"{id}","parent_id":{parent},"name":{name},"kind":"{kind}","filter":{filter},"created_at":"2026-12-19T16:03:28.196709Z"}}"#
        )
    }
}

/// Some of a context's children.
#[derive(Debug, Clone)]
pub struct Children {
    /// Those asked for, by name.
    pub here: Vec<Context>,
    /// How many there are in all.
    pub total: usize,
    /// Where the rest begins, when there is more.
    pub next: Option<usize>,
}

/// The status and the body of a refusal.
pub type Refusal = (u16, String);

/// The contexts a service holds. Its clones hold the same.
#[derive(Clone)]
pub struct Contexts {
    held: Arc<Mutex<Vec<Context>>>,
    /// The id of a context made when there are so many.
    mint: fn(usize) -> String,
}

fn missing() -> Refusal {
    problem(404, "", "")
}

fn taken() -> Refusal {
    problem(409, "a sibling context already has that name", "")
}

fn check_parent(held: &[Context], id: &str) -> Result<(), Refusal> {
    let parent = held.iter().find(|it| it.id == id);
    let parent = parent.ok_or_else(|| problem(404, "the parent context does not exist", ""))?;
    if parent.filter.is_some() {
        let leaf = "a query context is a leaf; no context is placed under one";
        return Err(problem(409, leaf, ""));
    }
    Ok(())
}

fn check_root(id: &str) -> Result<(), Refusal> {
    let fixed = "the root context is fixed; it is not renamed, moved, or deleted";
    if id == ROOT {
        return Err(problem(409, fixed, ""));
    }
    Ok(())
}

/// The context `id` and all beneath it, or nothing when it isn't there.
fn subtree(held: &[Context], id: &str) -> Vec<String> {
    let is_it = |it: &&Context| it.id == id;
    let mut found: Vec<String> = held.iter().filter(is_it).map(|it| it.id.clone()).collect();
    let mut at = 0;
    while let Some(parent) = found.get(at).cloned() {
        let below = held
            .iter()
            .filter(|it| it.parent.as_ref() == Some(&parent) && !found.contains(&it.id));
        let below: Vec<String> = below.map(|it| it.id.clone()).collect();
        found.extend(below);
        at += 1;
    }
    found
}

/// Puts `changed` in the place of the context with its id, unless a sibling has its name.
fn replace(held: &mut [Context], changed: Context) -> Result<Context, Refusal> {
    let is_taken = |it: &Context| {
        it.id != changed.id && it.parent == changed.parent && it.name == changed.name
    };
    if held.iter().any(is_taken) {
        return Err(taken());
    }
    let place = held.iter_mut().find(|it| it.id == changed.id);
    *place.ok_or_else(missing)? = changed.clone();
    Ok(changed)
}

/// What a test does to them, as if someone else had.
impl Contexts {
    /// The root and `contexts`. One made later has the id that `mint` gives for the number there are by then.
    pub fn new(contexts: impl IntoIterator<Item = Context>, mint: fn(usize) -> String) -> Self {
        let held = std::iter::once(Context::root()).chain(contexts).collect();
        Self {
            held: Arc::new(Mutex::new(held)),
            mint,
        }
    }

    /// Adds `context`, or puts it in the place of the one with its id.
    pub fn put(&self, context: Context) {
        let mut held = self.held.lock().unwrap();
        held.retain(|it| it.id != context.id);
        held.push(context);
    }

    /// Takes away the context `id` alone.
    pub fn remove(&self, id: &str) {
        self.held.lock().unwrap().retain(|it| it.id != id);
    }
}

/// The service's operations.
impl Contexts {
    /// One context.
    pub fn find(&self, id: &str) -> Result<Context, Refusal> {
        let held = self.held.lock().unwrap();
        let found = held.iter().find(|it| it.id == id).cloned();
        found.ok_or_else(missing)
    }

    /// The way from the root down to a context.
    pub fn path(&self, id: &str) -> Result<Vec<Context>, Refusal> {
        let mut path = vec![self.find(id)?];
        while let Some(parent) = path.last().and_then(|it| it.parent.clone()) {
            path.push(self.find(&parent)?);
        }
        path.reverse();
        Ok(path)
    }

    /// `size` of a context's children at most, from the one at `from` on.
    pub fn children(&self, parent: &str, from: usize, size: usize) -> Result<Children, Refusal> {
        self.find(parent)?;
        let held = self.held.lock().unwrap();
        let below = held
            .iter()
            .filter(|it| it.parent.as_deref() == Some(parent));
        let mut below: Vec<&Context> = below.collect();
        below.sort_by(|a, b| a.name.cmp(&b.name));
        let to = from.saturating_add(size).min(below.len());
        let here = below.get(from..to).unwrap_or_default();
        Ok(Children {
            here: here.iter().map(|&it| it.clone()).collect(),
            total: below.len(),
            next: (to < below.len()).then_some(to),
        })
    }

    /// The ids of a context and of all beneath it.
    pub fn subtree(&self, id: &str) -> Vec<String> {
        subtree(&self.held.lock().unwrap(), id)
    }

    /// Makes a context.
    pub fn create(
        &self,
        parent: &str,
        name: &str,
        filter: Option<Value>,
    ) -> Result<Context, Refusal> {
        let mut held = self.held.lock().unwrap();
        check_parent(&held, parent)?;
        let is_taken = |it: &Context| it.parent.as_deref() == Some(parent) && it.name == name;
        if held.iter().any(is_taken) {
            return Err(taken());
        }
        let id = (self.mint)(held.len());
        let made = Context {
            filter,
            ..Context::new(&id, parent, name)
        };
        held.push(made.clone());
        Ok(made)
    }

    /// Renames a context.
    pub fn rename(&self, id: &str, name: &str) -> Result<Context, Refusal> {
        check_root(id)?;
        let mut held = self.held.lock().unwrap();
        let found = held.iter().find(|it| it.id == id).cloned();
        let changed = Context {
            name: name.to_owned(),
            ..found.ok_or_else(missing)?
        };
        replace(&mut held, changed)
    }

    /// Moves a context, with all beneath it, and renames it where it is given a `name`.
    pub fn relocate(&self, id: &str, to: &str, name: Option<&str>) -> Result<Context, Refusal> {
        check_root(id)?;
        let mut held = self.held.lock().unwrap();
        let found = held.iter().find(|it| it.id == id).cloned();
        let mut changed = found.ok_or_else(missing)?;
        check_parent(&held, to)?;
        if subtree(&held, id).iter().any(|it| it == to) {
            let cycle = "a context is not moved into its own subtree";
            return Err(problem(409, cycle, ""));
        }
        changed.parent = Some(to.to_owned());
        if let Some(name) = name {
            name.clone_into(&mut changed.name);
        }
        replace(&mut held, changed)
    }

    /// Deletes a context and all beneath it, when `confirm` is how many those are.
    pub fn delete(&self, id: &str, confirm: u64) -> Result<(), Refusal> {
        check_root(id)?;
        let mut held = self.held.lock().unwrap();
        let gone = subtree(&held, id);
        let below = gone.len().checked_sub(1).ok_or_else(missing)?;
        if confirm != below as u64 {
            let unconfirmed = "the delete's confirmation does not match the context's descendants; repeat it with confirm set to their count";
            let count = format!(r#","descendants":{below}"#);
            return Err(problem(409, unconfirmed, &count));
        }
        held.retain(|it| !gone.contains(&it.id));
        Ok(())
    }

    /// The status and the body that answer `request`, or `None` when it isn't about contexts alone.
    pub fn answer(&self, request: &Received) -> Option<(u16, String)> {
        let (method, target) = request.line.split_once(' ')?;
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let parts: Vec<&str> = path.split('/').skip(2).collect();
        let sent = || serde_json::from_str::<Value>(&request.body).unwrap();
        let text = |sent: &Value, name: &str| sent[name].as_str().map(str::to_owned);
        let answer = match (method, &parts[..]) {
            ("POST", ["contexts"]) => {
                let sent = sent();
                let (parent, name) = (text(&sent, "parent_id")?, text(&sent, "name")?);
                let filter = Some(sent["filter"].clone()).filter(|it| !it.is_null());
                self.create(&parent, &name, filter)
                    .map(|it| (201, it.json()))
            }
            ("GET", ["contexts", id]) => self.find(id).map(|it| (200, it.json())),
            ("PUT", ["contexts", id]) => {
                let name = text(&sent(), "name")?;
                self.rename(id, &name).map(|it| (200, it.json()))
            }
            ("DELETE", ["contexts", id]) => {
                let confirm = param(query, "confirm").map_or(0, |it| it.parse().unwrap());
                self.delete(id, confirm).map(|()| (204, String::new()))
            }
            ("POST", ["contexts", id, "move"]) => {
                let sent = sent();
                let (parent, name) = (text(&sent, "parent_id")?, text(&sent, "name"));
                self.relocate(id, &parent, name.as_deref())
                    .map(|it| (200, it.json()))
            }
            ("GET", ["contexts", id, "path"]) => self.path(id).map(|path| {
                let path: Vec<String> = path.iter().map(Context::json).collect();
                (200, format!("[{}]", path.join(",")))
            }),
            ("GET", ["contexts", id, "children"]) => {
                let part = Part::of(query);
                self.children(id, part.from, part.size).map(|children| {
                    let here: Vec<String> = children.here.iter().map(Context::json).collect();
                    (200, part.page(&here, children.total))
                })
            }
            _ => return None,
        };
        Some(answer.unwrap_or_else(|refusal| refusal))
    }
}

/// The parameter `name` of `query`, which holds nothing encoded.
pub(crate) fn param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    let pairs = query.split('&').filter_map(|it| it.split_once('='));
    pairs.into_iter().find(|it| it.0 == name).map(|it| it.1)
}

/// The part of a list that a query asks for, by the number of a page or by a cursor, as `web.ParseQuery` reads it
/// with the limits of `config.json`.
pub(crate) struct Part {
    pub from: usize,
    pub size: usize,
    page: Option<usize>,
}

impl Part {
    pub fn of(query: &str) -> Self {
        let number = |name| param(query, name).map(|it| it.parse::<usize>().unwrap());
        let size = number("size").unwrap_or(20);
        match number("cursor") {
            Some(from) => Self {
                from,
                size,
                page: None,
            },
            None => {
                let page = number("page").unwrap_or(1);
                Self {
                    from: (page - 1) * size,
                    size,
                    page: Some(page),
                }
            }
        }
    }

    /// The answer that holds `here`, the part of a list of `total`. A read by cursor is counted too, and has no number.
    pub fn page(&self, here: &[String], total: usize) -> String {
        let (size, next) = (self.size, self.from + here.len());
        let number = self
            .page
            .map_or(String::new(), |page| format!(r#","page":{page}"#));
        let more = next < total;
        let next = if more {
            format!(r#","next":"{next}""#)
        } else {
            String::new()
        };
        let here = here.join(",");
        format!(r#"{{"items":[{here}],"size":{size},"total":{total},"more":{more}{number}{next}}}"#)
    }
}
