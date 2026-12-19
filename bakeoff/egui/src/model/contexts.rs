//! The context tree's fixture, and which of its children have loaded.

use std::collections::{HashMap, HashSet};

/// Seconds a context's children take to load.
const LOAD_SECONDS: f64 = 0.3;

/// Where a context sits: the numbers in its name. The root's is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Path(Vec<u8>);

impl Path {
    /// The context's name.
    pub fn name(&self) -> String {
        match self.0.as_slice() {
            [] => "All contexts".to_owned(),
            [7] => "Context 7 "
                .chars()
                .chain("with a long name ".chars().cycle())
                .take(120)
                .collect(),
            numbers => {
                let numbers: Vec<_> = numbers.iter().map(u8::to_string).collect();
                format!("Context {}", numbers.join("."))
            }
        }
    }

    /// How many contexts it lies under.
    pub fn depth(&self) -> usize {
        self.0.len()
    }

    /// Whether it can hold others.
    pub fn is_parent(&self) -> bool {
        self.0.len() < 3
    }

    /// The context that holds it.
    pub fn parent(&self) -> Option<Self> {
        let (_, parent) = self.0.split_last()?;
        Some(Self(parent.to_vec()))
    }

    /// The contexts it holds.
    pub fn children(&self) -> impl Iterator<Item = Self> + use<> {
        let count = match self.0.len() {
            0 => 12,
            1 => 8,
            2 => 5,
            _ => 0,
        };
        let path = self.0.clone();
        (1..=count).map(move |number| Self([path.as_slice(), &[number]].concat()))
    }

    /// The first context under the root, whose loading row a screen can hold.
    pub fn first() -> Self {
        Self(vec![1])
    }
}

/// Which contexts have their children, and which are waiting for them.
#[derive(Debug, Default)]
pub struct Loader {
    loaded: HashSet<Path>,
    waiting: HashMap<Path, f64>,
    /// Keeps every load from finishing.
    pub held: bool,
}

impl Loader {
    /// A loader whose root already has its children.
    pub fn new(held: bool) -> Self {
        Self {
            loaded: HashSet::from([Path::default()]),
            waiting: HashMap::new(),
            held,
        }
    }

    /// Whether the context's children are here.
    pub fn has(&self, path: &Path) -> bool {
        self.loaded.contains(path)
    }

    /// Asks for the context's children, unless they're here or on their way.
    pub fn request(&mut self, path: &Path, now: f64) {
        if !self.has(path) {
            self.waiting
                .entry(path.clone())
                .or_insert(now + LOAD_SECONDS);
        }
    }

    /// Takes in what has arrived, and returns the seconds until the next arrival.
    pub fn poll(&mut self, now: f64) -> Option<f64> {
        if self.held {
            return None;
        }
        let loaded = &mut self.loaded;
        self.waiting.retain(|path, due| {
            let arrived = *due <= now;
            if arrived {
                loaded.insert(path.clone());
            }
            !arrived
        });
        self.waiting
            .values()
            .map(|due| due - now)
            .min_by(f64::total_cmp)
    }
}
