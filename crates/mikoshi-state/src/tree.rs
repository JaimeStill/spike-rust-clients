//! A tree of contexts, read a page at a time as its branches are opened.
//!
//! The side pane shows one, and a dialog that asks for a context has one of its own.

use std::collections::{HashMap, HashSet};

use mikoshi_domain::contexts::{Contents, Context, Path};
use mikoshi_domain::entry::{Entry, Unreadable};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use native_sdk::page::{At, Page, PageRequest};

/// Which of the client's trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeId {
    /// The side pane's, where choosing a context opens it.
    Side,
    /// The open dialog's, where choosing a context picks it as the target.
    Target,
}

/// What names a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowKey {
    /// A context.
    Context(ContextId),
    /// The end of what was read of a context's children, while there is more.
    More(ContextId),
    /// A child that can't be read, by its place among the context's children.
    Unreadable(ContextId, usize),
}

/// A tree's contexts and which of them are open.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    branches: HashMap<ContextId, Branch>,
    current: RowKey,
    goal: Vec<ContextId>,
}

#[derive(Debug, Clone, PartialEq)]
struct Branch {
    parent: Option<ContextId>,
    name: String,
    contents: Contents,
    is_open: bool,
    children: Vec<Child>,
    rest: Rest,
}

#[derive(Debug, Clone, PartialEq)]
enum Child {
    Context(ContextId),
    Unreadable(Unreadable<ContextId>),
}

/// What follows the children read so far.
#[derive(Debug, Clone, PartialEq)]
pub enum Rest {
    /// More, from this page on. With no children yet, nothing was read.
    More(PageRequest),
    /// This page is being read.
    Reading(PageRequest),
    /// This page couldn't be read.
    Failed(PageRequest, Error),
    /// Nothing.
    End,
}

/// One row of the tree as it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Row<'a> {
    /// What names it.
    pub key: RowKey,
    /// What it is.
    pub shows: Shows<'a>,
    /// How deep it is, counted from 1.
    pub level: usize,
    /// Its place among its siblings, counted from 1.
    pub position: usize,
    /// How many siblings there are, itself included.
    pub siblings: usize,
}

/// What a row shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Shows<'a> {
    /// A context.
    Context {
        /// Its name.
        name: &'a str,
        /// Its kind.
        contents: &'a Contents,
        /// Whether it is open, or `None` when it has nothing to open.
        is_open: Option<bool>,
    },
    /// What follows the children read so far, never [`Rest::End`].
    More(&'a Rest),
    /// A child that can't be read.
    Unreadable(&'a Unreadable<ContextId>),
}

impl Branch {
    fn new(parent: Option<ContextId>, name: String, contents: Contents) -> Self {
        Self {
            parent,
            name,
            contents,
            is_open: false,
            children: Vec::new(),
            rest: Rest::More(PageRequest::default()),
        }
    }

    /// A query context holds none, and one whose children were read and are none has none. A kind this client
    /// doesn't know isn't known to hold none, so it may be opened.
    fn can_open(&self) -> bool {
        let is_empty = self.children.is_empty() && self.rest == Rest::End;
        !matches!(self.contents, Contents::Query(_)) && !is_empty
    }

    fn holds(&self, id: ContextId) -> bool {
        self.children.contains(&Child::Context(id))
    }

    fn read_on(&mut self) {
        if let Rest::More(page) | Rest::Failed(page, _) = &self.rest {
            self.rest = Rest::Reading(page.clone());
        }
    }
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

impl Tree {
    /// A tree of the root alone, open, with its children being read.
    pub fn new() -> Self {
        let root = Branch::new(None, "root".to_owned(), Contents::Explicit);
        let mut tree = Self {
            branches: HashMap::from([(ContextId::ROOT, root)]),
            current: RowKey::Context(ContextId::ROOT),
            goal: Vec::new(),
        };
        tree.open(ContextId::ROOT);
        tree
    }

    /// The rows that show, in order.
    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut rows = Vec::new();
        let mut waiting: Vec<Row<'_>> = self
            .context_row(ContextId::ROOT, 1, 1, 1)
            .into_iter()
            .collect();
        while let Some(row) = waiting.pop() {
            if let RowKey::Context(id) = row.key
                && let Some(branch) = self.branches.get(&id)
                && branch.is_open
                && branch.can_open()
            {
                let mut below = self.below(id, branch, row.level + 1);
                below.reverse();
                waiting.extend(below);
            }
            rows.push(row);
        }
        rows
    }

    fn below<'a>(&'a self, id: ContextId, branch: &'a Branch, level: usize) -> Vec<Row<'a>> {
        let siblings = branch.children.len() + usize::from(branch.rest != Rest::End);
        let children = branch.children.iter().enumerate();
        let children = children.filter_map(|(index, child)| match child {
            Child::Context(child) => self.context_row(*child, level, index + 1, siblings),
            Child::Unreadable(unreadable) => Some(Row {
                key: RowKey::Unreadable(id, index),
                shows: Shows::Unreadable(unreadable),
                level,
                position: index + 1,
                siblings,
            }),
        });
        let more = (branch.rest != Rest::End).then_some(Row {
            key: RowKey::More(id),
            shows: Shows::More(&branch.rest),
            level,
            position: siblings,
            siblings,
        });
        children.chain(more).collect()
    }

    fn context_row(
        &self,
        id: ContextId,
        level: usize,
        position: usize,
        siblings: usize,
    ) -> Option<Row<'_>> {
        let branch = self.branches.get(&id)?;
        Some(Row {
            key: RowKey::Context(id),
            shows: Shows::Context {
                name: &branch.name,
                contents: &branch.contents,
                is_open: branch.can_open().then_some(branch.is_open),
            },
            level,
            position,
            siblings,
        })
    }

    /// The one row in the Tab order: the last a person went to, or the nearest open one above it once it no
    /// longer shows.
    pub fn current(&self) -> RowKey {
        let mut key = self.current;
        loop {
            let above = match key {
                RowKey::Context(id) => match self.branches.get(&id) {
                    Some(branch) => branch.parent,
                    None => return RowKey::Context(ContextId::ROOT),
                },
                RowKey::More(id) | RowKey::Unreadable(id, _) => Some(id),
            };
            if self.shows(key) {
                return key;
            }
            let Some(above) = above else {
                return RowKey::Context(ContextId::ROOT);
            };
            key = RowKey::Context(above);
        }
    }

    /// Whether a row shows: it is there, and everything above it is open.
    pub fn shows(&self, key: RowKey) -> bool {
        let above = match key {
            RowKey::Context(ContextId::ROOT) => return true,
            RowKey::Context(id) => self.parent(id).filter(|parent| {
                let parent = self.branches.get(parent);
                parent.is_some_and(|parent| parent.holds(id))
            }),
            RowKey::More(id) => self
                .branches
                .get(&id)
                .filter(|branch| branch.rest != Rest::End)
                .map(|_| id),
            RowKey::Unreadable(id, index) => self
                .branches
                .get(&id)
                .filter(|branch| matches!(branch.children.get(index), Some(Child::Unreadable(_))))
                .map(|_| id),
        };
        above.is_some_and(|above| {
            let is_open = |id: &ContextId| self.branches.get(id).is_some_and(|it| it.is_open);
            is_open(&above) && self.above(above).all(|id| is_open(&id))
        })
    }

    fn above(&self, id: ContextId) -> impl Iterator<Item = ContextId> {
        std::iter::successors(self.parent(id), |id| self.parent(*id))
    }

    /// What is in the tree of a context's kind, if the context is in it.
    pub fn contents(&self, id: ContextId) -> Option<&Contents> {
        self.branches.get(&id).map(|branch| &branch.contents)
    }

    /// The context a context is in, if both are in the tree.
    pub fn parent(&self, id: ContextId) -> Option<ContextId> {
        self.branches.get(&id)?.parent
    }

    /// The names from below the root down to a context, if it is in the tree.
    pub fn names(&self, id: ContextId) -> Option<Vec<String>> {
        let mut names = Vec::new();
        for id in std::iter::once(id).chain(self.above(id)) {
            let branch = self.branches.get(&id)?;
            if branch.parent.is_some() {
                names.push(branch.name.clone());
            }
        }
        names.reverse();
        Some(names)
    }

    /// The pages the tree waits for, and whose children each has.
    pub fn waits_for(&self) -> impl Iterator<Item = (ContextId, &PageRequest)> {
        self.branches
            .iter()
            .filter_map(|(id, branch)| match &branch.rest {
                Rest::Reading(page) => Some((*id, page)),
                _ => None,
            })
    }

    /// Whether a context is open, or `None` when it isn't there or has nothing to open.
    pub fn is_open(&self, id: ContextId) -> Option<bool> {
        let branch = self.branches.get(&id).filter(|branch| branch.can_open())?;
        Some(branch.is_open)
    }

    /// What follows the children read so far of a context.
    pub fn rest(&self, id: ContextId) -> Option<&Rest> {
        self.branches.get(&id).map(|branch| &branch.rest)
    }

    /// Whether a context is somewhere below another.
    pub(crate) fn is_below(&self, id: ContextId, above: ContextId) -> bool {
        self.above(id).any(|it| it == above)
    }

    pub(crate) fn go_to(&mut self, key: RowKey) {
        self.current = key;
    }

    pub(crate) fn open(&mut self, id: ContextId) {
        if let Some(branch) = self.branches.get_mut(&id)
            && branch.can_open()
        {
            branch.is_open = true;
            if branch.children.is_empty() {
                branch.read_on();
            }
        }
    }

    pub(crate) fn close(&mut self, id: ContextId) {
        self.goal.clear();
        if let Some(branch) = self.branches.get_mut(&id) {
            branch.is_open = false;
        }
    }

    pub(crate) fn read_more(&mut self, id: ContextId) {
        if let Some(branch) = self.branches.get_mut(&id) {
            branch.read_on();
        }
    }

    /// Reads every open branch again from its start. What it holds stays until the answer replaces it.
    pub(crate) fn read_again(&mut self) {
        for branch in self.branches.values_mut() {
            if branch.is_open {
                branch.rest = Rest::Reading(PageRequest::default());
            } else {
                branch.children.clear();
                branch.rest = Rest::More(PageRequest::default());
            }
        }
        self.drop_unheld();
    }

    /// Opens the tree down to where `path` ends, reading further pages until each context on the way shows.
    pub(crate) fn reveal(&mut self, path: &Path) {
        self.goal = path.contexts().iter().map(Context::id).collect();
        self.advance();
    }

    fn advance(&mut self) {
        for pair in self.goal.clone().windows(2) {
            let [above, below] = pair else { return };
            self.open(*above);
            let Some(branch) = self.branches.get_mut(above) else {
                break;
            };
            let is_replaced = |page: &PageRequest| page.at == At::First;
            if matches!(&branch.rest, Rest::Reading(page) if is_replaced(page)) {
                return;
            }
            if branch.holds(*below) {
                continue;
            }
            match branch.rest {
                Rest::Reading(_) => return,
                Rest::More(_) => {
                    branch.read_on();
                    return;
                }
                Rest::Failed(..) | Rest::End => break,
            }
        }
        self.goal.clear();
    }

    /// Takes a page of `parent`'s children, when that page is the one being read. Returns the row that took
    /// the place of a "more" row the person was on.
    pub(crate) fn answer(
        &mut self,
        parent: ContextId,
        page: &PageRequest,
        answer: Result<Page<Entry<Context, ContextId>>, Error>,
    ) -> Option<RowKey> {
        let branch = self.branches.get_mut(&parent)?;
        if branch.rest != Rest::Reading(page.clone()) {
            return None;
        }
        let read = match answer {
            Ok(read) => read,
            Err(error) => {
                branch.rest = Rest::Failed(page.clone(), error);
                self.advance();
                return None;
            }
        };
        let rest = match page.following(&read) {
            Ok(Some(next)) => Rest::More(next),
            Ok(None) => Rest::End,
            Err(error) => Rest::Failed(page.clone(), error.into()),
        };
        if page.at == At::First {
            branch.children.clear();
        }
        let from = branch.children.len();
        for entry in read.items {
            self.add(parent, entry);
        }
        self.drop_unheld();
        let branch = self.branches.get_mut(&parent)?;
        branch.rest = rest;
        let first = branch.children.get(from).map(|child| match child {
            Child::Context(id) => RowKey::Context(*id),
            Child::Unreadable(_) => RowKey::Unreadable(parent, from),
        });
        if first.is_none() {
            self.goal.clear();
        }
        self.advance();
        let first = first.filter(|_| self.current == RowKey::More(parent))?;
        self.current = first;
        Some(first)
    }

    fn add(&mut self, parent: ContextId, entry: Entry<Context, ContextId>) {
        let child = match entry {
            Ok(context) if self.fits(&context, parent) => {
                let id = context.id();
                let name = context.name().to_string();
                match self.branches.get_mut(&id) {
                    Some(known) => {
                        known.parent = Some(parent);
                        known.name = name;
                        known.contents = context.contents().clone();
                    }
                    None => {
                        let branch = Branch::new(Some(parent), name, context.contents().clone());
                        self.branches.insert(id, branch);
                    }
                }
                self.detach(id);
                Child::Context(id)
            }
            Ok(context) => Child::Unreadable(Unreadable {
                id: Some(context.id()),
                reason: "it isn't in the context it was read from".to_owned(),
            }),
            Err(unreadable) => Child::Unreadable(unreadable),
        };
        if let Some(branch) = self.branches.get_mut(&parent) {
            branch.children.push(child);
        }
    }

    fn fits(&self, context: &Context, parent: ContextId) -> bool {
        let id = context.id();
        context.parent() == Some(parent)
            && id != parent
            && self.above(parent).all(|above| above != id)
    }

    fn detach(&mut self, id: ContextId) {
        for branch in self.branches.values_mut() {
            branch.children.retain(|child| *child != Child::Context(id));
        }
    }

    /// Forgets every context no other holds any more.
    fn drop_unheld(&mut self) {
        let mut held = HashSet::new();
        let mut waiting = vec![ContextId::ROOT];
        while let Some(id) = waiting.pop() {
            if let Some(branch) = self.branches.get(&id)
                && held.insert(id)
            {
                waiting.extend(branch.children.iter().filter_map(|child| match child {
                    Child::Context(id) => Some(*id),
                    Child::Unreadable(_) => None,
                }));
            }
        }
        self.branches.retain(|id, _| held.contains(id));
    }

    /// Puts a context that was made, renamed, or moved in its place by name, with what is below it. When its
    /// parent wasn't read that far, it leaves the tree, and reading on brings it.
    pub(crate) fn put(&mut self, context: &Context) {
        let Some(parent) = context.parent() else {
            return;
        };
        let (id, name) = (context.id(), context.name().to_string());
        if !self.fits(context, parent) {
            return;
        }
        self.detach(id);
        let place = self.branches.get(&parent).and_then(|branch| {
            if branch.children.is_empty() && branch.rest != Rest::End {
                return None;
            }
            let after = |child: &Child| match child {
                Child::Context(id) => self.branches.get(id).is_some_and(|it| it.name > name),
                Child::Unreadable(_) => false,
            };
            let place = branch.children.iter().position(after);
            place.or((branch.rest == Rest::End).then_some(branch.children.len()))
        });
        if let Some(place) = place {
            let new = Branch::new(Some(parent), String::new(), Contents::Explicit);
            let branch = self.branches.entry(id).or_insert(new);
            branch.parent = Some(parent);
            branch.name = name;
            branch.contents = context.contents().clone();
            if let Some(parent) = self.branches.get_mut(&parent) {
                parent.children.insert(place, Child::Context(id));
            }
        }
        self.drop_unheld();
    }

    /// Takes a context out, with everything below it.
    pub(crate) fn remove(&mut self, id: ContextId) {
        if self.current == RowKey::Context(id)
            && let Some(parent) = self.parent(id)
        {
            self.current = RowKey::Context(parent);
        }
        self.detach(id);
        self.drop_unheld();
    }
}
