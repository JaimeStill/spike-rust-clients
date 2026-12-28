//! Long walks of steps drawn at random. One that fails is shrunk to the few steps that it takes, which can be walked again.

use std::fmt::Debug;

use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::{Config, RngSeed, TestError, TestRunner};

/// Has `walk` go `walks` times from one of the `beginnings` by up to `length` steps, each one of `all` and all as likely. The
/// walk leaves out a step that can't be taken where it is, so that without one before it the rest mean what they did.
///
/// The walks are the same ones each time, and `PROPTEST_CASES` has more of them: what a pull request meets is what it broke.
///
/// # Panics
///
/// Where one of them does, with the least that it takes.
pub fn walks<S: Clone + Debug + 'static>(
    walks: u32,
    beginnings: &[Vec<S>],
    all: Vec<S>,
    length: usize,
    walk: impl Fn(&[S], &[S]),
) {
    let is_asked = std::env::var_os("PROPTEST_CASES").is_some();
    let usual = Config::default();
    let config = Config {
        cases: if is_asked { usual.cases } else { walks },
        rng_seed: RngSeed::Fixed(1),
        failure_persistence: None,
        ..usual
    };
    let drawn = (
        select(beginnings.to_vec()),
        prop::collection::vec(select(all), 0..=length),
    );
    let ran = TestRunner::new(config).run(&drawn, |(beginning, steps)| {
        walk(&beginning, &steps);
        Ok(())
    });
    if let Err(TestError::Fail(reason, (beginning, steps))) = &ran {
        panic!("from {beginning:?} by {steps:?}: {reason}");
    }
    assert!(ran.is_ok(), "{ran:?}");
}
