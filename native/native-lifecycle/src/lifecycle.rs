//! The lifecycle coordinator: it starts the root's subsystems in layers, and shuts them down in reverse.
//!
//! **Owns** the order, which it derives from what each subsystem says it needs, and the subsystems' values while
//! they run. **Keeps** nothing after [`Lifecycle::run`] returns. A value takes part only through the single-method
//! traits [`Start`] and [`Shutdown`] that it implements, so its part can't drift from it.
//!
//! # Shutting down within a time
//!
//! Each subsystem is given a moment by which it has to have stopped: [`LIMIT`] from when it is asked, or the longer
//! time that it states for itself, as one that writes a person's work does. One that says it is
//! [late](Failure::Late) is named, and the rest are shut down all the same, but for what the late one needs, and what
//! that needs in turn. Those stay as they are until the process ends, such as the threads it runs on, since they are
//! still in use. Nothing is dropped of them, nor of the late one, so whoever calls [`Lifecycle::run`] ends the process
//! soon after it returns.
//!
//! It works by each subsystem keeping to the moment it was given, as with Go's `Shutdown(ctx)`: a call can't be left from
//! outside, so **a subsystem that ignores the moment and blocks still holds up every one after it.** What may hang
//! belongs on a thread, by [`Worker`](crate::worker::Worker), whose wait has the limit.
//!
//! A wiring mistake, which no input causes and no caller can mend, panics when the run builds the layers, naming
//! the fix: a duplicate name, a need that no subsystem meets, needs that go round in a circle, or a value made or
//! read by a name that isn't declared. A reader's need of a value is declared once, by taking its [`Late`] handle
//! with [`Late::for_`], so it can't disagree with a list of names, and orders the start whatever the order of
//! declaring.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long a subsystem has to shut down that states no time of its own.
pub const LIMIT: Duration = Duration::from_secs(2);

/// Why a subsystem couldn't start or shut down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Another copy of the app runs, and was handed this launch: not a fault, and the process ends well.
    HandedOver,
    /// Another copy of the app runs, and didn't answer this launch within this time.
    Unanswered(Duration),
    /// It failed, and says why. Nothing of it runs any longer.
    Failed(String),
    /// Something of it still runs though its time to shut down is over, and it says what that is or means.
    Late(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HandedOver => f.write_str("another copy runs, and was handed this launch"),
            Self::Unanswered(within) => write!(
                f,
                "another copy runs, and didn't answer within {} s",
                within.as_secs()
            ),
            Self::Failed(why) | Self::Late(why) => f.write_str(why),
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
    /// Shuts it down, and returns at `by` at the latest, since nothing after it is shut down before. Where something of it
    /// still runs then, it says so by [`Failure::Late`], and keeps what that uses: nothing it needs is shut down.
    fn shutdown(&mut self, by: Instant) -> Result<(), Failure>;

    /// How long it has. One that writes a person's work states a longer time than the common one.
    fn limit(&self) -> Duration {
        LIMIT
    }
}

/// How a subsystem's value takes part, read from the traits it implements.
pub struct Part<'a>(Does<'a>);

enum Does<'a> {
    Start(Box<dyn Start + 'a>),
    Shutdown(Box<dyn Shutdown + 'a>),
    Both(Box<dyn Both + 'a>),
}

/// A value that starts and shuts down.
trait Both: Start + Shutdown {}
impl<T: Start + Shutdown> Both for T {}

impl<'a> Part<'a> {
    /// The part of a value that only starts.
    pub fn start(value: impl Start + 'a) -> Self {
        Self(Does::Start(Box::new(value)))
    }

    /// The part of a value that only shuts down.
    pub fn shutdown(value: impl Shutdown + 'a) -> Self {
        Self(Does::Shutdown(Box::new(value)))
    }

    /// The part of a value that does both.
    pub fn both(value: impl Start + Shutdown + 'a) -> Self {
        Self(Does::Both(Box::new(value)))
    }

    fn start_now(&mut self) -> Result<(), Failure> {
        match &mut self.0 {
            Does::Start(value) => value.start(),
            Does::Both(value) => value.start(),
            Does::Shutdown(_) => Ok(()),
        }
    }

    fn shutdown_now(&mut self) -> Result<(), Failure> {
        match &mut self.0 {
            Does::Shutdown(value) => value.shutdown(Instant::now() + value.limit()),
            Does::Both(value) => value.shutdown(Instant::now() + value.limit()),
            Does::Start(_) => Ok(()),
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

/// Who reads which value: each `(reader, maker)` that a [`Late::for_`] recorded.
type Reads = Rc<RefCell<Vec<(&'static str, &'static str)>>>;

/// The subsystems a composition root declares, which it runs.
#[derive(Default)]
pub struct Lifecycle<'a> {
    subsystems: Vec<Subsystem<'a>>,
    /// The names of the values made, by the subsystem that makes each.
    made: Vec<&'static str>,
    reads: Reads,
}

impl<'a> Lifecycle<'a> {
    /// Declares a subsystem. Wiring is checked when the run builds the layers, so the order of declaring is free.
    pub fn add(&mut self, subsystem: Subsystem<'a>) {
        self.subsystems.push(subsystem);
    }

    /// The handle of the value that the subsystem called `maker` puts there when it starts. Each reader takes it
    /// with [`Late::for_`], which is how the reader's need is declared: once, by the handle, whatever the order
    /// of declaring.
    pub fn late<T>(&mut self, maker: &'static str) -> Late<T> {
        self.made.push(maker);
        Late {
            name: maker,
            cell: Rc::new(RefCell::new(None)),
            reads: Rc::clone(&self.reads),
        }
    }

    /// What `subsystem` needs: what it declares, and each value it reads.
    fn needs_of(&self, subsystem: &Subsystem<'a>) -> Vec<&'static str> {
        let reads = self.reads.borrow();
        let read = reads.iter().filter(|(by, _)| *by == subsystem.name);
        let mut needs = subsystem.needs.clone();
        needs.extend(read.map(|(_, of)| *of));
        needs
    }

    /// The names of the subsystems, layer by layer: each layer needs only those before it. `edge` names what runs
    /// once all have started, which may read their values too.
    ///
    /// # Panics
    ///
    /// On a wiring mistake, with the fix named.
    pub fn layers(&self, edge: &str) -> Vec<Vec<&'static str>> {
        let names: Vec<&'static str> = self.subsystems.iter().map(|it| it.name).collect();
        for (index, name) in names.iter().enumerate() {
            if names[..index].contains(name) || *name == edge {
                panic!(
                    "two subsystems, or one and the edge, are called '{name}': give each its own name in the composition root"
                );
            }
        }
        for maker in &self.made {
            if !names.contains(maker) {
                panic!(
                    "a value is made by '{maker}', which no subsystem is: declare a subsystem '{maker}' that puts it when it starts"
                );
            }
        }
        for (by, of) in self.reads.borrow().iter() {
            if !names.contains(by) && *by != edge {
                panic!(
                    "'{by}' reads '{of}', and is neither a subsystem nor the edge: name the reader as the composition root declares it"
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
        let needs: Vec<(&'static str, Vec<&'static str>)> = self
            .subsystems
            .iter()
            .map(|it| (it.name, self.needs_of(it)))
            .collect();
        let mut placed: Vec<&'static str> = Vec::new();
        let mut layers = Vec::new();
        while placed.len() < names.len() {
            let layer: Vec<&'static str> = needs
                .iter()
                .filter(|(name, _)| !placed.contains(name))
                .filter(|(_, needs)| needs.iter().all(|need| placed.contains(need)))
                .map(|(name, _)| *name)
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

    /// Starts every subsystem, layer by layer, runs the edge called `name`, and shuts them down in reverse, each once
    /// and each whatever the others did, but for what a late one needs, which stays until the process ends. When one
    /// can't start, the edge doesn't run, and those that started are shut down. When the edge panics, they are shut
    /// down too, and the panic goes on after.
    ///
    /// # Panics
    ///
    /// On a wiring mistake, with the fix named, before anything starts; and with the edge's own panic.
    pub fn run<R>(mut self, name: &'static str, edge: impl FnOnce() -> R) -> Ended<R> {
        let order: Vec<&'static str> = self.layers(name).into_iter().flatten().collect();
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
        // The values that must be shut down are the subsystems', not the edge's, so a panic leaves them whole.
        let outcome = match refused {
            None => Ok(std::panic::catch_unwind(std::panic::AssertUnwindSafe(edge))),
            Some(refused) => Err(refused),
        };
        let mut failures = Vec::new();
        // The late ones and what they need, whose needs in turn come later in this order.
        let mut in_use: Vec<&'static str> = Vec::new();
        for subsystem in by_order[..started].iter_mut().rev() {
            let mut stays = in_use.contains(&subsystem.name);
            if !stays && let Err(failure) = subsystem.part.shutdown_now() {
                stays = matches!(failure, Failure::Late(_));
                failures.push((subsystem.name, failure));
            }
            if stays {
                in_use.push(subsystem.name);
                in_use.extend(self.needs_of(subsystem));
            }
        }
        for subsystem in by_order {
            if in_use.contains(&subsystem.name) {
                // Dropping it would take away what is still in use, such as the threads a write runs on.
                std::mem::forget(subsystem);
            }
        }
        match outcome {
            Ok(Ok(ran)) => Ended::Ran(ran, failures),
            Ok(Err(panic)) => std::panic::resume_unwind(panic),
            Err((name, failure)) => Ended::NotStarted(name, failure, failures),
        }
    }
}

/// A value that a subsystem makes when it starts, for the subsystems that read it and the edge. The root makes the
/// handle with [`Lifecycle::late`], cold, and hands it to the maker; each reader gets a [`Need`] of it.
pub struct Late<T> {
    name: &'static str,
    cell: Rc<RefCell<Option<T>>>,
    reads: Reads,
}

impl<T> Clone for Late<T> {
    /// Another handle of the same value, such as the maker's, beside the root's.
    fn clone(&self) -> Self {
        Self {
            name: self.name,
            cell: Rc::clone(&self.cell),
            reads: Rc::clone(&self.reads),
        }
    }
}

impl<T> Late<T> {
    /// Puts the value there, in the place of one before: for the maker's start, and to give a value back.
    pub fn put(&self, value: T) {
        *self.cell.borrow_mut() = Some(value);
    }

    /// Takes the value away, if it is there: for the maker's shutdown.
    pub fn take_if_there(&self) -> Option<T> {
        self.cell.borrow_mut().take()
    }

    /// The value as `by` reads it, which declares that `by` needs its maker.
    pub fn for_(&self, by: &'static str) -> Need<T> {
        self.reads.borrow_mut().push((by, self.name));
        Need {
            by,
            of: self.name,
            cell: Rc::clone(&self.cell),
        }
    }
}

/// A value one reader needs, which its maker has put there by the time the reader starts.
pub struct Need<T> {
    by: &'static str,
    of: &'static str,
    cell: Rc<RefCell<Option<T>>>,
}

impl<T> Need<T> {
    /// Takes the value away, for the reader to own from now on.
    ///
    /// # Panics
    ///
    /// When the maker started without putting it, or another reader took it: a wiring mistake.
    pub fn take(&self) -> T {
        let taken = self.cell.borrow_mut().take();
        taken.unwrap_or_else(|| self.missing())
    }

    /// A copy of the value, such as a shared pointer to it. No borrow outlives the call.
    ///
    /// # Panics
    ///
    /// As [`take`](Self::take).
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        let copy = self.cell.borrow().clone();
        copy.unwrap_or_else(|| self.missing())
    }

    fn missing(&self) -> ! {
        panic!(
            "'{}' reads '{}', which isn't there: '{}' has to put it when it starts, and only one reader may take it",
            self.by, self.of, self.of
        )
    }
}
