//! A walk that fails, cut down to the few steps that make it fail.
//!
//! A test that throws dice for what happens next finds what nobody thought of, and says it in sixty steps of which most have
//! nothing to do with it. [`walk`] goes such steps, and where that panics it leaves out as many as it can, going the rest again
//! each time. It knows steps and whether they fail, and nothing of what they mean.
//!
//! # What it asks of a walk
//!
//! - **The steps are drawn before any is gone,** so that they can be gone again. A walk that throws its dice as it goes is cut in
//!   two first: one function draws the steps, another goes them.
//! - **Each step can be gone wherever it comes,** also where one before it was left out. One that names the third of what isn't there
//!   takes another or does nothing. It must not panic by itself, or the cut ends at that.
//! - **The same steps come to the same,** so the walk begins anew each time, and asks no clock.
//!
//! # How it cuts
//!
//! This is delta debugging, the `ddmin` of Zeller and Hildebrandt ("Simplifying and Isolating Failure-Inducing Input", 2002):
//! leave out halves, then smaller parts, down to single steps, and keep what still fails. What is left is least in their sense: no
//! single step of it can be left out. Fewer might do in another order or with other values, which it doesn't look for. It differs from
//! theirs in two ways:
//!
//! - It never tries a part alone, as they do before they leave it out. With halves the two are one, and a small part of a walk seldom
//!   fails without the rest.
//! - After a part that could go it tries the next, and doesn't begin again at the first. Single steps are gone through until none can
//!   go, so what is left is least all the same.

use std::any::Any;
use std::fmt::{Debug, Display};
use std::panic::{self, AssertUnwindSafe};

/// What is left of steps that fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shrunk<S> {
    /// The steps that still fail, in their order.
    pub steps: Vec<S>,
    /// How often steps were tried.
    pub runs: usize,
    /// Whether none of them can be left out alone. If not, the runs were used up before that was known.
    pub is_least: bool,
}

/// Leaves out of `steps`, which fail, as many as it can so that the rest `fails` still, with at the most `most` tries.
pub fn shrink<S: Clone>(
    steps: &[S],
    most: usize,
    mut fails: impl FnMut(&[S]) -> bool,
) -> Shrunk<S> {
    let mut steps = steps.to_vec();
    let mut runs = 0;
    let mut size = steps.len().div_ceil(2);
    while !steps.is_empty() {
        let (mut at, before) = (0, steps.len());
        while at < steps.len() {
            if runs == most {
                return Shrunk {
                    steps,
                    runs,
                    is_least: false,
                };
            }
            let mut fewer = steps.clone();
            fewer.drain(at..(at + size).min(steps.len()));
            runs += 1;
            if fails(&fewer) {
                steps = fewer;
            } else {
                at += size;
            }
        }
        if size == 1 && steps.len() == before {
            break;
        }
        size = size.div_ceil(2);
    }
    Shrunk {
        steps,
        runs,
        is_least: true,
    }
}

/// Goes these steps, and where that panics, panics with the few that fail in the same way, found in at the most `most` runs.
///
/// `name` says which walk it is, with what else is needed to go it again, such as its seed. The steps are written by their `Debug`:
/// where that is how they are written in code, what it says can be put into a test as it is.
///
/// **The same failure** is a panic of the same words, whatever numbers are among them. So a rule that says what broke it is told from
/// the others, and the cut doesn't end at another fault. Two rules of the same words would be taken for one, and one that writes a
/// `None` where it wrote a `Some` for two.
///
/// The first panic is said as every panic is, with its place in the code. Those of the cut are not, so while it lasts the panic of
/// another thread of the same process isn't either, which matters where one process runs several tests.
///
/// # Panics
///
/// If the steps do.
pub fn walk<S: Clone + Debug>(
    name: impl Display,
    steps: &[S],
    most: usize,
    mut go: impl FnMut(&[S]),
) {
    let mut fault = |steps: &[S]| -> Option<String> {
        let gone = panic::catch_unwind(AssertUnwindSafe(|| go(steps)));
        gone.err().map(|why| words(&*why).to_owned())
    };
    let Some(first) = fault(steps) else {
        return;
    };
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let left = shrink(steps, most, |fewer| {
        fault(fewer).is_some_and(|it| is_same(&it, &first))
    });
    panic::set_hook(hook);
    let Shrunk {
        steps: few,
        runs,
        is_least,
    } = left;
    let end = if is_least {
        "none of them can be left out"
    } else {
        "the runs were used up, so it may take fewer"
    };
    let (count, all) = (few.len(), steps.len());
    panic!(
        "{first}\n{name}: {count} of its {all} steps fail in the same way, found in {runs} runs; {end}:\n{few:?}"
    );
}

/// What a panic says, or nothing where it isn't words.
fn words(why: &(dyn Any + Send)) -> &str {
    let owned = why.downcast_ref::<String>().map(String::as_str);
    owned
        .or_else(|| why.downcast_ref::<&str>().copied())
        .unwrap_or_default()
}

/// Whether two panics are of the same words, but for the numbers among them.
fn is_same(one: &str, other: &str) -> bool {
    let letters = |it: &str| -> String { it.chars().filter(|it| it.is_alphabetic()).collect() };
    letters(one) == letters(other)
}
