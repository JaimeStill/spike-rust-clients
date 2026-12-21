//! The lifecycle coordinator: it starts the root's subsystems in layers, and shuts them down in reverse.
//!
//! **Owns** the order, which it derives from what each subsystem says it needs, and the subsystems' values while
//! they run. **Keeps** nothing after [`Lifecycle::run`] returns. A value takes part only through the single-method
//! traits [`Start`] and [`Shutdown`] that it implements, so its part can't drift from it.
//!
//! A wiring mistake, which no input causes and no caller can mend, panics when the run builds the layers, naming
//! the fix: a duplicate name, a need that no subsystem meets, needs that go round in a circle, or a [`Late`] value
//! read by a subsystem that doesn't declare its need.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// Why a subsystem couldn't start or shut down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Another copy of the app runs, and was handed this launch: not a fault, and the process ends well.
    HandedOver,
    /// It failed, and says why.
    Failed(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HandedOver => f.write_str("another copy runs, and was handed this launch"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

/// What a value does when the app starts.
pub trait Start {
    /// Starts it. Its layer waits for it.
    fn start(&mut self) -> Result<(), Failure>;
}

/// What a value does when the app shuts down.
pub trait Shutdown {
    /// Shuts it down: within a time limit of its own, since nothing after it would run otherwise.
    fn shutdown(&mut self) -> Result<(), Failure>;
}

/// How a subsystem's value takes part, read from the traits it implements.
pub enum Part<'a> {
    /// It only starts.
    Start(Box<dyn Start + 'a>),
    /// It only shuts down.
    Shutdown(Box<dyn Shutdown + 'a>),
    /// It starts, and shuts down.
    Both(Box<dyn Both + 'a>),
}

/// A value that starts and shuts down.
pub trait Both: Start + Shutdown {}
impl<T: Start + Shutdown> Both for T {}

impl<'a> Part<'a> {
    /// The part of a value that only starts.
    pub fn start(value: impl Start + 'a) -> Self {
        Self::Start(Box::new(value))
    }

    /// The part of a value that only shuts down.
    pub fn shutdown(value: impl Shutdown + 'a) -> Self {
        Self::Shutdown(Box::new(value))
    }

    /// The part of a value that does both.
    pub fn both(value: impl Start + Shutdown + 'a) -> Self {
        Self::Both(Box::new(value))
    }

    fn start_now(&mut self) -> Result<(), Failure> {
        match self {
            Self::Start(value) => value.start(),
            Self::Both(value) => value.start(),
            Self::Shutdown(_) => Ok(()),
        }
    }

    fn shutdown_now(&mut self) -> Result<(), Failure> {
        match self {
            Self::Shutdown(value) => value.shutdown(),
            Self::Both(value) => value.shutdown(),
            Self::Start(_) => Ok(()),
        }
    }
}

/// One subsystem: its name, the names of those it needs started first, and its value's part.
pub struct Subsystem<'a> {
    /// What it is called, which the others' needs name.
    pub name: &'static str,
    /// Those that start before it and shut down after it.
    pub needs: Vec<&'static str>,
    /// What its value does.
    pub part: Part<'a>,
}

/// How a run ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended<R> {
    /// Everything started, the edge ran and gave this, and these shut down with a failure, by name.
    Ran(R, Vec<(&'static str, Failure)>),
    /// The subsystem named couldn't start; those started before it were shut down again, and these of them
    /// failed to.
    NotStarted(&'static str, Failure, Vec<(&'static str, Failure)>),
}

/// The subsystems a composition root declares, which it runs.
#[derive(Default)]
pub struct Lifecycle<'a> {
    subsystems: Vec<Subsystem<'a>>,
}

impl<'a> Lifecycle<'a> {
    /// Declares a subsystem. Wiring is checked when the run builds the layers, so the order of declaring is free.
    pub fn add(&mut self, subsystem: Subsystem<'a>) {
        self.subsystems.push(subsystem);
    }

    /// The names of the subsystems, layer by layer: each layer needs only those before it.
    ///
    /// # Panics
    ///
    /// On a wiring mistake, with the fix named.
    pub fn layers(&self) -> Vec<Vec<&'static str>> {
        let names: Vec<&'static str> = self.subsystems.iter().map(|it| it.name).collect();
        for (index, name) in names.iter().enumerate() {
            if names[..index].contains(name) {
                panic!(
                    "two subsystems are called '{name}': give each its own name in the composition root"
                );
            }
        }
        for subsystem in &self.subsystems {
            for need in &subsystem.needs {
                if !names.contains(need) {
                    panic!(
                        "'{}' needs '{need}', which no subsystem is: declare '{need}' in the composition root, or take it from the needs of '{}'",
                        subsystem.name, subsystem.name
                    );
                }
            }
        }
        let mut placed: Vec<&'static str> = Vec::new();
        let mut layers = Vec::new();
        while placed.len() < names.len() {
            let layer: Vec<&'static str> = self
                .subsystems
                .iter()
                .filter(|it| !placed.contains(&it.name))
                .filter(|it| it.needs.iter().all(|need| placed.contains(need)))
                .map(|it| it.name)
                .collect();
            if layer.is_empty() {
                let left: Vec<&str> = names
                    .iter()
                    .copied()
                    .filter(|it| !placed.contains(it))
                    .collect();
                panic!(
                    "the needs of {left:?} go round in a circle: one of them has to start without another, so take that need away in the composition root"
                );
            }
            placed.extend(&layer);
            layers.push(layer);
        }
        layers
    }

    /// Starts every subsystem, layer by layer, runs `edge`, and shuts them down in reverse, each once and each
    /// whatever the others did. When one can't start, `edge` doesn't run, and those that started are shut down.
    ///
    /// # Panics
    ///
    /// On a wiring mistake, with the fix named, before anything starts.
    pub fn run<R>(mut self, edge: impl FnOnce() -> R) -> Ended<R> {
        let order: Vec<&'static str> = self.layers().into_iter().flatten().collect();
        let mut by_order: Vec<Subsystem<'a>> = Vec::with_capacity(order.len());
        for name in &order {
            if let Some(at) = self.subsystems.iter().position(|it| it.name == *name) {
                by_order.push(self.subsystems.swap_remove(at));
            }
        }
        let mut started = 0;
        let mut refused = None;
        for subsystem in &mut by_order {
            match subsystem.part.start_now() {
                Ok(()) => started += 1,
                Err(failure) => {
                    refused = Some((subsystem.name, failure));
                    break;
                }
            }
        }
        let outcome = match refused {
            None => Ok(edge()),
            Some(refused) => Err(refused),
        };
        let mut failures = Vec::new();
        for subsystem in by_order[..started].iter_mut().rev() {
            if let Err(failure) = subsystem.part.shutdown_now() {
                failures.push((subsystem.name, failure));
            }
        }
        match outcome {
            Ok(ran) => Ended::Ran(ran, failures),
            Err((name, failure)) => Ended::NotStarted(name, failure, failures),
        }
    }
}

/// A value that a subsystem makes when it starts, for the subsystems that need it and the edge. The root makes the
/// handle, cold; the coordinator's order makes sure the value is there before anyone that declared the need reads
/// it. Reading it before then is a wiring mistake, and panics with the fix named.
pub struct Late<T> {
    name: &'static str,
    cell: Rc<RefCell<Option<T>>>,
}

impl<T> Clone for Late<T> {
    fn clone(&self) -> Self {
        Self {
            name: self.name,
            cell: Rc::clone(&self.cell),
        }
    }
}

impl<T> Late<T> {
    /// The handle of the value the subsystem `name` makes.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            cell: Rc::new(RefCell::new(None)),
        }
    }

    /// Puts the value there, in the place of one before.
    pub fn put(&self, value: T) {
        *self.cell.borrow_mut() = Some(value);
    }

    /// Takes the value away, for `by`, which owns it from now on and may put it back.
    ///
    /// # Panics
    ///
    /// When it isn't there, because `by` doesn't declare the need.
    pub fn take(&self, by: &str) -> T {
        self.cell
            .borrow_mut()
            .take()
            .unwrap_or_else(|| self.missing(by))
    }

    /// Takes the value away if it is there: for a shutdown, after which it may be gone.
    pub fn take_if_there(&self) -> Option<T> {
        self.cell.borrow_mut().take()
    }

    /// Uses the value, for `by`.
    ///
    /// # Panics
    ///
    /// When it isn't there, because `by` doesn't declare the need.
    pub fn with<R>(&self, by: &str, use_it: impl FnOnce(&mut T) -> R) -> R {
        let mut cell = self.cell.borrow_mut();
        match cell.as_mut() {
            Some(value) => use_it(value),
            None => self.missing(by),
        }
    }

    fn missing(&self, by: &str) -> ! {
        panic!(
            "'{by}' reads '{}' before it has started: add '{}' to the needs of '{by}' in the composition root",
            self.name, self.name
        )
    }
}
