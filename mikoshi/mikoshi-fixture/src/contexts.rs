//! The tree of contexts, as Mikoshi's `domain/contexts` at `ce3a365` keeps and serves it: children by name, a name
//! once among siblings, nothing beneath a query context, a root that stays, and a delete that has to name how many
//! go with it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::answers::{ROOT, problem};
use crate::pages::{List, Part, param};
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

/// The status and the body of a refusal.
pub type Refusal = (u16, String);

/// The contexts a service holds. Its clones hold the same.
#[derive(Clone)]
pub struct Contexts {
    held: Arc<Mutex<Vec<Context>>>,
    /// The number of the next one made. It only goes up, so that no id comes twice.
    next: Arc<AtomicUsize>,
    /// The id of a context by its number.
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
    /// The root and `contexts`. One made later has the id that `mint` gives for its number, which goes up from how many
    /// these are.
    pub fn new(contexts: impl IntoIterator<Item = Context>, mint: fn(usize) -> String) -> Self {
        let new = Self {
            held: Arc::default(),
            next: Arc::default(),
            mint,
        };
        new.fill(contexts);
        new
    }

    /// Puts the root and `contexts` in the place of all there are, and counts from them again.
    pub fn fill(&self, contexts: impl IntoIterator<Item = Context>) {
        let mut held = self.held.lock().unwrap();
        *held = std::iter::once(Context::root()).chain(contexts).collect();
        self.next.store(held.len(), Ordering::Relaxed);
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

    /// Refuses a context that isn't there as the reads of what is in one do, which say more than a read of the
    /// context itself.
    pub(crate) fn check(&self, id: &str) -> Result<(), Refusal> {
        let found = self.find(id);
        found.map_err(|_| problem(404, "the context does not exist", ""))?;
        Ok(())
    }

    /// Refuses a context that no item can be placed in.
    pub(crate) fn check_explicit(&self, id: &str) -> Result<(), Refusal> {
        self.check(id)?;
        if self.find(id)?.filter.is_some() {
            let chosen =
                "a query context's contents are what its filter selects; no item is placed in one";
            return Err(problem(409, chosen, ""));
        }
        Ok(())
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

    /// A context's children, in the order they were made.
    pub fn children(&self, parent: &str) -> Result<Vec<Context>, Refusal> {
        self.find(parent)?;
        let held = self.held.lock().unwrap();
        let below = held
            .iter()
            .filter(|it| it.parent.as_deref() == Some(parent));
        Ok(below.cloned().collect())
    }

    /// A context and all beneath it.
    pub fn subtree(&self, id: &str) -> Vec<Context> {
        let held = self.held.lock().unwrap();
        let ids = subtree(&held, id);
        held.iter()
            .filter(|it| ids.contains(&it.id))
            .cloned()
            .collect()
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
        let id = (self.mint)(self.next.fetch_add(1, Ordering::Relaxed));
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

    /// The status and the body that answer `request`, or `None` when it isn't about contexts alone. A page holds
    /// `usual` children when the request names no size.
    pub fn answer(&self, request: &Received, usual: usize) -> Option<(u16, String)> {
        let (method, target) = request.line.split_once(' ')?;
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let parts: Vec<&str> = path.split('/').skip(2).collect();
        let sent = || serde_json::from_str::<Value>(&request.body).unwrap();
        // The client always sends these, so a body without one is a fault of the test or of the client.
        let text = |sent: &Value, name: &str| match sent[name].as_str() {
            Some(text) => text.to_owned(),
            None => panic!("{} names no {name}: {sent}", request.line),
        };
        let answer = match (method, &parts[..]) {
            ("POST", ["contexts"]) => {
                let sent = sent();
                let (parent, name) = (text(&sent, "parent_id"), text(&sent, "name"));
                let filter = Some(sent["filter"].clone()).filter(|it| !it.is_null());
                self.create(&parent, &name, filter)
                    .map(|it| (201, it.json()))
            }
            ("GET", ["contexts", id]) => self.find(id).map(|it| (200, it.json())),
            ("PUT", ["contexts", id]) => {
                let name = text(&sent(), "name");
                self.rename(id, &name).map(|it| (200, it.json()))
            }
            ("DELETE", ["contexts", id]) => {
                let confirm = param(query, "confirm").map_or(0, |it| it.parse().unwrap());
                self.delete(id, confirm).map(|()| (204, String::new()))
            }
            ("POST", ["contexts", id, "move"]) => {
                let sent = sent();
                let parent = text(&sent, "parent_id");
                self.relocate(id, &parent, sent["name"].as_str())
                    .map(|it| (200, it.json()))
            }
            ("GET", ["contexts", id, "path"]) => self.path(id).map(|path| {
                let path: Vec<String> = path.iter().map(Context::json).collect();
                (200, format!("[{}]", path.join(",")))
            }),
            ("GET", ["contexts", id, "children"]) => Part::of(query, usual).and_then(|part| {
                let children = List {
                    base: "children",
                    all: self.children(id)?,
                    key: |it| vec![it.name.clone(), it.id.clone()],
                    is_descending: false,
                };
                Ok((200, part.answer(children, Context::json)?))
            }),
            _ => return None,
        };
        Some(answer.unwrap_or_else(|refusal| refusal))
    }
}
