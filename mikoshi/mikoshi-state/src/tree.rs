//! A tree of contexts, read a page at a time as its branches are opened.
//!
//! The side pane shows one, and a dialog that asks for a context has one of its own.

use std::collections::{HashMap, HashSet};

use mikoshi_domain::contexts::{Contents, Context, Path};
use mikoshi_domain::entry::{Entry, Unreadable};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use native_core::page::{Page, PageRequest};

use crate::kit::list::{self, again, gather};
use crate::view::PAGE_SIZES;

/// How many further pages are read at most on the way down to a context. What is further along stays where reading on
/// brings it, so that a context among thousands of siblings costs no thousands of reads that nobody asked for.
pub const REVEALED: usize = 100;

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
    /// The end of what was read of a context's children, while there is more, by how many were read before it. Each
    /// page read makes another, where the web keeps one key and moves the focus to the first row read, so that the
    /// focus on it goes to the row that is current then.
    More(ContextId, usize),
    /// A child that can't be read, by its place among the context's children.
    Unreadable(ContextId, usize),
}

/// A tree's contexts and which of them are open.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    branches: HashMap<ContextId, Branch>,
    current: RowKey,
    /// The context that the tree keeps, once it has it: what is above it is read again also where that is closed.
    kept: Option<ContextId>,
    goal: Vec<ContextId>,
    /// How many further pages may still be read for the goal.
    reads: usize,
    layout: Vec<Place>,
    places: HashMap<RowKey, usize>,
    version: u64,
}

/// Where a row is. The tree lays its rows out once for each change, so that a frame asks for the ones in
/// sight and pays for no others.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    key: RowKey,
    level: usize,
    position: usize,
    siblings: usize,
    above: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct Branch {
    parent: Option<ContextId>,
    name: String,
    contents: Contents,
    is_open: bool,
    children: Vec<Child>,
    rest: Rest,
    /// What was read of the children since they are read again, until that takes their place.
    anew: Option<Vec<Entry<Context, ContextId>>>,
}

#[derive(Debug, Clone, PartialEq)]
enum Child {
    Context(ContextId),
    Unreadable(Unreadable<ContextId>),
}

/// What follows the children read so far. With [`Rest::More`] and no children yet, nothing was read.
pub type Rest = list::Rest<Error>;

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
            anew: None,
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

    /// Reads its children again, if it `is_needed`. What it holds shows until it is read as far as before.
    fn read_again(&mut self, is_needed: bool) {
        let held = self.children.len();
        let (usual, most) = PAGE_SIZES;
        if is_needed {
            self.anew = (held > 0).then(Vec::new);
            self.rest = Rest::Reading(again(held, usual, most));
        } else {
            self.children.clear();
            self.anew = None;
            self.rest = Rest::More(PageRequest::default());
        }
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
            kept: None,
            goal: Vec::new(),
            reads: 0,
            layout: Vec::new(),
            places: HashMap::new(),
            version: 0,
        };
        tree.open(ContextId::ROOT);
        tree
    }

    /// The rows that show, in order.
    pub fn rows(&self) -> impl DoubleEndedIterator<Item = Row<'_>> {
        self.layout.iter().filter_map(|place| self.at(place))
    }

    /// Changes whenever a row may have, so that a UI that keeps something of each row asks for them only then.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// How many rows show.
    pub fn count(&self) -> usize {
        self.layout.len()
    }

    /// The row at `index`, if there are that many.
    pub fn row(&self, index: usize) -> Option<Row<'_>> {
        self.layout.get(index).and_then(|place| self.at(place))
    }

    /// Which row `key` is, if it shows.
    pub fn index(&self, key: RowKey) -> Option<usize> {
        self.places.get(&key).copied()
    }

    /// The row a row is in: its parent.
    pub(crate) fn above_row(&self, index: usize) -> Option<RowKey> {
        let above = self.layout.get(index)?.above?;
        self.layout.get(above).map(|place| place.key)
    }

    fn at(&self, place: &Place) -> Option<Row<'_>> {
        let shows = match place.key {
            RowKey::Context(id) => {
                let branch = self.branches.get(&id)?;
                Shows::Context {
                    name: &branch.name,
                    contents: &branch.contents,
                    is_open: branch.can_open().then_some(branch.is_open),
                }
            }
            RowKey::More(id, _) => Shows::More(&self.branches.get(&id)?.rest),
            RowKey::Unreadable(id, index) => match self.branches.get(&id)?.children.get(index)? {
                Child::Unreadable(unreadable) => Shows::Unreadable(unreadable),
                Child::Context(_) => return None,
            },
        };
        Some(Row {
            key: place.key,
            shows,
            level: place.level,
            position: place.position,
            siblings: place.siblings,
        })
    }

    fn lay_out(&mut self) {
        self.version += 1;
        let mut layout: Vec<Place> = Vec::with_capacity(self.layout.len());
        let mut waiting = vec![Place {
            key: RowKey::Context(ContextId::ROOT),
            level: 1,
            position: 1,
            siblings: 1,
            above: None,
        }];
        while let Some(place) = waiting.pop() {
            if let RowKey::Context(id) = place.key
                && let Some(branch) = self.branches.get(&id)
                && branch.is_open
                && branch.can_open()
            {
                let has_more = branch.rest != Rest::End;
                let siblings = branch.children.len() + usize::from(has_more);
                let children = branch.children.iter().enumerate();
                let keys = children.map(|(index, child)| match child {
                    Child::Context(child) => RowKey::Context(*child),
                    Child::Unreadable(_) => RowKey::Unreadable(id, index),
                });
                let keys = keys.chain(has_more.then_some(RowKey::More(id, branch.children.len())));
                let from = waiting.len();
                waiting.extend(keys.enumerate().map(|(index, key)| Place {
                    key,
                    level: place.level + 1,
                    position: index + 1,
                    siblings,
                    above: Some(layout.len()),
                }));
                waiting[from..].reverse();
            }
            layout.push(place);
        }
        let places = layout.iter().enumerate();
        self.places = places.map(|(index, place)| (place.key, index)).collect();
        self.layout = layout;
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
                RowKey::More(id, _) | RowKey::Unreadable(id, _) => Some(id),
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
        self.places.contains_key(&key)
    }

    fn above(&self, id: ContextId) -> impl Iterator<Item = ContextId> {
        std::iter::successors(self.parent(id), |id| self.parent(*id))
    }

    /// What is in the tree of a context's kind, if the context is in it.
    pub fn contents(&self, id: ContextId) -> Option<&Contents> {
        self.branches.get(&id).map(|branch| &branch.contents)
    }

    /// Whether a context by this name is in the tree, right below `parent`.
    pub(crate) fn has_named(&self, parent: ContextId, name: &str) -> bool {
        let mut branches = self.branches.values();
        branches.any(|it| it.parent == Some(parent) && it.name == name)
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

    /// Whether a context is another, or somewhere below it.
    pub(crate) fn is_in(&self, id: ContextId, whole: ContextId) -> bool {
        id == whole || self.is_below(id, whole)
    }

    pub(crate) fn go_to(&mut self, key: RowKey) {
        self.current = key;
    }

    pub(crate) fn open(&mut self, id: ContextId) {
        self.open_branch(id);
        self.lay_out();
    }

    fn open_branch(&mut self, id: ContextId) {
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
        self.lay_out();
    }

    pub(crate) fn read_more(&mut self, id: ContextId) {
        if let Some(branch) = self.branches.get_mut(&id) {
            branch.read_on();
            self.version += 1;
        }
    }

    /// Keeps a context in the tree for as long as it is where the tree has read, whichever branches a person closes.
    pub(crate) fn keep(&mut self, id: Option<ContextId>) {
        self.kept = id;
    }

    /// The branches that what is kept is in.
    fn needed(&self) -> HashSet<ContextId> {
        self.kept
            .into_iter()
            .flat_map(|id| self.above(id))
            .collect()
    }

    /// Reads every open branch again, as far as each was read.
    pub(crate) fn read_again(&mut self) {
        let needed = self.needed();
        for (id, branch) in &mut self.branches {
            branch.read_again(branch.is_open || needed.contains(id));
        }
        self.drop_unheld();
        self.lay_out();
    }

    /// Reads one branch again, as far as it was read, and no other.
    pub(crate) fn read_branch_again(&mut self, id: ContextId) {
        let is_needed = self.needed().contains(&id);
        let Some(branch) = self.branches.get_mut(&id) else {
            return;
        };
        branch.read_again(branch.is_open || is_needed);
        self.drop_unheld();
        self.lay_out();
    }

    /// The branches that are open or needed for what is kept, in an order that is always the same.
    pub(crate) fn read_branches(&self) -> Vec<ContextId> {
        let needed = self.needed();
        let branches = self.branches.iter();
        let mut open: Vec<ContextId> = branches
            .filter(|(id, branch)| branch.is_open || needed.contains(id))
            .map(|(id, _)| *id)
            .collect();
        open.sort_unstable();
        open
    }

    /// The page of a context's children that is being read.
    pub(crate) fn awaited(&self, id: ContextId) -> Option<&PageRequest> {
        match &self.branches.get(&id)?.rest {
            Rest::Reading(page) => Some(page),
            _ => None,
        }
    }

    /// Opens the tree down to where `path` ends, reading further pages until each context on the way shows, or
    /// [`REVEALED`] of them were read.
    pub(crate) fn reveal(&mut self, path: &Path) {
        self.goal = path.contexts().iter().map(Context::id).collect();
        self.reads = REVEALED;
        self.advance();
        self.lay_out();
    }

    fn advance(&mut self) {
        for pair in self.goal.clone().windows(2) {
            let [above, below] = pair else { return };
            self.open_branch(*above);
            let Some(branch) = self.branches.get_mut(above) else {
                break;
            };
            if branch.anew.is_some() && matches!(branch.rest, Rest::Reading(_)) {
                return;
            }
            if branch.holds(*below) {
                continue;
            }
            match branch.rest {
                Rest::Reading(_) => return,
                Rest::More(_) if self.reads > 0 => {
                    self.reads -= 1;
                    branch.read_on();
                    return;
                }
                Rest::More(_) | Rest::Failed(..) | Rest::End => break,
            }
        }
        self.goal.clear();
    }

    /// Takes a page of `parent`'s children, when that page is the one being read. Where the "more" row was the
    /// current one, the first of them is now.
    pub(crate) fn answer(
        &mut self,
        parent: ContextId,
        page: &PageRequest,
        answer: Result<Page<Entry<Context, ContextId>>, Error>,
    ) {
        self.take(parent, page, answer);
        self.lay_out();
    }

    fn take(
        &mut self,
        parent: ContextId,
        page: &PageRequest,
        answer: Result<Page<Entry<Context, ContextId>>, Error>,
    ) -> Option<()> {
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
        let mut rest = match page.following(&read) {
            Ok(Some(next)) => Rest::More(next),
            Ok(None) => Rest::End,
            Err(error) => Rest::Failed(page.clone(), error.into()),
        };
        let mut entries = read.items;
        if branch.anew.is_some() {
            let held = branch.children.len();
            let Some(whole) = gather(&mut branch.anew, entries, held, &mut rest) else {
                branch.rest = rest;
                return None;
            };
            branch.children.clear();
            entries = whole;
        }
        let from = branch.children.len();
        for entry in entries {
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
        let was_on_more = matches!(self.current, RowKey::More(id, _) if id == parent);
        let first = first.filter(|_| was_on_more)?;
        self.current = first;
        Some(())
    }

    fn add(&mut self, parent: ContextId, entry: Entry<Context, ContextId>) {
        let child = match entry {
            Ok(context) if self.fits(&context, parent) => {
                let id = context.id();
                let name = context.name().to_string();
                self.detach(id);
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

    /// Takes a context out of the one that holds it, which is the parent it has here.
    fn detach(&mut self, id: ContextId) {
        if let Some(parent) = self.parent(id)
            && let Some(parent) = self.branches.get_mut(&parent)
        {
            parent.children.retain(|child| *child != Child::Context(id));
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
        self.lay_out();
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
        self.lay_out();
    }
}
