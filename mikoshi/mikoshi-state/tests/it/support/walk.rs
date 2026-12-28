//! Long walks drawn at random. One that fails is walked again with fewer steps, until none can be left out, and only that
//! one is told: its steps can be written down as a test of their own.

use std::fmt::Debug;
use std::hash::{DefaultHasher, Hash, Hasher};

use proptest::collection::vec;
use proptest::prelude::{Strategy, any};
use proptest::test_runner::{Config, RngSeed, TestError, TestRunner};

/// What decides one step of a walk.
#[derive(Clone, Copy, Debug)]
pub struct Draw(u64);

impl Draw {
    /// One of `steps`, each as likely. It is the same one whatever stands beside it, so that a walk with a step less goes on
    /// as it did, as far as it can.
    pub fn pick<S: Copy + Debug>(self, steps: &[S]) -> S {
        let first = steps.iter().min_by_key(|it| self.with(&format!("{it:?}")));
        *first.expect("a step can be taken")
    }

    /// Whether something happens that does so once in `sides` steps. What is of another `name` is drawn apart.
    pub fn is_one_in(self, sides: u64, name: &str) -> bool {
        self.with(name).is_multiple_of(sides)
    }

    fn with(self, name: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.0, name).hash(&mut hasher);
        hasher.finish()
    }
}

/// Has `walk` go `count` times from one of so many beginnings, by up to `longest` steps, and half of that on the average.
///
/// The draws are the same each time, so that a pull request meets what it broke. `PROPTEST_RNG_SEED` draws others, which CI
/// does each night by the date, and `PROPTEST_CASES` more of them. A failure names its seed, for the same walks again; its
/// steps go into a test with a name.
///
/// # Panics
///
/// Where one of them does, with what the shortest one said.
pub fn walks(count: u32, beginnings: usize, longest: usize, walk: impl Fn(usize, &[Draw])) {
    let asked = |name| std::env::var_os(name).is_some();
    let mut config = Config {
        failure_persistence: None,
        ..Config::default()
    };
    if !asked("PROPTEST_CASES") {
        config.cases = count;
    }
    if !asked("PROPTEST_RNG_SEED") {
        config.rng_seed = RngSeed::Fixed(1);
    }
    let seed = config.rng_seed;
    let draws = vec(any::<u64>().no_shrink().prop_map(Draw), 0..=longest);
    let ran = TestRunner::new(config).run(&(0..beginnings, draws), |(beginning, draws)| {
        walk(beginning, &draws);
        Ok(())
    });
    match ran {
        Ok(()) => {}
        Err(TestError::Fail(reason, (beginning, draws))) => {
            let steps = draws.len();
            println!(
                "{seed:?}: the shortest that fails takes {steps} steps after beginning {beginning}"
            );
            // Once more by itself, to be told where it fails.
            walk(beginning, &draws);
            panic!("it doesn't fail when it is walked again: {reason}");
        }
        Err(error) => panic!("{seed:?}: {error}"),
    }
}
