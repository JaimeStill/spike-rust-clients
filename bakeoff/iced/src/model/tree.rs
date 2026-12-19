//! The context tree: what is open, loading, and selected.
use super::fixture::{child_count, context_name};
use super::list::{Move, moved};
use std::collections::BTreeSet;

/// Where a context is: the number of each ancestor, and its own.
pub type Path = Vec<u8>;

/// What a row stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A context.
    Context(Path),
    /// The children of this context, on their way.
    Loading(Path),
}

/// A visible row.
#[derive(Debug, Clone)]
pub struct Row {
    /// What it stands for.
    pub item: Item,
    /// How deep it is.
    pub depth: usize,
    /// Whether it is open, if it can be.
    pub open: Option<bool>,
    /// Its text.
    pub name: String,
}

/// A key the tree answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Moves the selection.
    Move(Move),
    /// Closes the row, or goes to its parent.
    Left,
    /// Opens the row, or goes to its first child.
    Right,
    /// Opens or closes the row.
    Enter,
}

/// The tree's state.
#[derive(Debug, Clone)]
pub struct Tree {
    open: BTreeSet<Path>,
    loaded: BTreeSet<Path>,
    selected: Item,
}

impl Default for Tree {
    /// The root, open, with its children loaded.
    fn default() -> Self {
        Self {
            open: BTreeSet::from([Path::new()]),
            loaded: BTreeSet::from([Path::new()]),
            selected: Item::Context(Path::new()),
        }
    }
}

impl Tree {
    /// The visible rows, from the top.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.push_rows(&Path::new(), &mut rows);
        rows
    }

    fn push_rows(&self, path: &Path, rows: &mut Vec<Row>) {
        let open = self.open.contains(path);
        rows.push(Row {
            item: Item::Context(path.clone()),
            depth: path.len(),
            open: (child_count(path) > 0).then_some(open),
            name: context_name(path),
        });
        if !open {
            return;
        }
        if !self.loaded.contains(path) {
            rows.push(Row {
                item: Item::Loading(path.clone()),
                depth: path.len() + 1,
                open: None,
                name: "Loading\u{2026}".into(),
            });
            return;
        }
        for child in children(path) {
            self.push_rows(&child, rows);
        }
    }

    /// The selected row's place.
    pub fn selected(&self) -> Option<usize> {
        self.rows().iter().position(|row| row.item == self.selected)
    }

    /// Selects a row.
    pub fn select(&mut self, row: usize) {
        if let Some(row) = self.rows().into_iter().nth(row) {
            self.selected = row.item;
        }
    }

    /// Opens or closes a context. Returns it if its children must now load.
    pub fn toggle(&mut self, path: &Path) -> Option<Path> {
        if child_count(path) == 0 {
            return None;
        }
        if self.open.remove(path) {
            let (Item::Context(selected) | Item::Loading(selected)) = &self.selected;
            let inside = matches!(&self.selected, Item::Loading(_)) || selected != path;
            if inside && selected.starts_with(path) {
                self.selected = Item::Context(path.clone());
            }
            return None;
        }
        self.open.insert(path.clone());
        (!self.loaded.contains(path)).then(|| path.clone())
    }

    /// Takes in a context's children. A selected loading row passes the selection to the first.
    pub fn loaded(&mut self, path: Path) {
        if self.selected == Item::Loading(path.clone()) {
            self.selected = match children(&path).next() {
                Some(child) => Item::Context(child),
                None => Item::Context(path.clone()),
            };
        }
        self.loaded.insert(path);
    }

    /// Answers a key. Returns a context whose children must now load.
    pub fn press(&mut self, key: Key, page: usize) -> Option<Path> {
        match (key, self.selected.clone()) {
            (Key::Move(to), _) => {
                let rows = self.rows();
                let at = rows.iter().position(|row| row.item == self.selected);
                if let Some(next) = moved(at, to, rows.len(), page) {
                    self.selected = rows[next].item.clone();
                }
                None
            }
            (Key::Enter, Item::Context(path)) => self.toggle(&path),
            (Key::Right, Item::Context(path)) if child_count(&path) > 0 => {
                if !self.open.contains(&path) {
                    return self.toggle(&path);
                }
                self.selected = if self.loaded.contains(&path) {
                    children(&path)
                        .next()
                        .map_or(self.selected.clone(), Item::Context)
                } else {
                    Item::Loading(path)
                };
                None
            }
            (Key::Left, Item::Context(path)) if self.open.contains(&path) => self.toggle(&path),
            (Key::Left, Item::Context(mut path)) => {
                if path.pop().is_some() {
                    self.selected = Item::Context(path);
                }
                None
            }
            (Key::Left, Item::Loading(path)) => {
                self.selected = Item::Context(path);
                None
            }
            (Key::Enter | Key::Right, _) => None,
        }
    }
}

fn children(path: &Path) -> impl Iterator<Item = Path> {
    let parent = path.clone();
    (1..=child_count(path)).map(move |n| {
        let mut child = parent.clone();
        child.push(n);
        child
    })
}
