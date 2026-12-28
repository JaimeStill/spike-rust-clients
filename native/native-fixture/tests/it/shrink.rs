use native_fixture::shrink::{Shrunk, shrink, walk};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Whether 3 comes, and 7 after it.
fn is_broken(steps: &[i32]) -> bool {
    let at = |step: i32| steps.iter().position(|it| *it == step);
    at(3).zip(at(7)).is_some_and(|(three, seven)| three < seven)
}

/// What going these steps panics with.
fn said(steps: &[i32], most: usize, go: impl FnMut(&[i32])) -> String {
    let gone = catch_unwind(AssertUnwindSafe(|| walk("seed 5", steps, most, go)));
    *gone.unwrap_err().downcast::<String>().unwrap()
}

#[test]
fn what_is_left_fails_and_nothing_of_it_can_go() {
    let steps: Vec<i32> = (0..60).collect();
    let left = shrink(&steps, 200, is_broken);
    assert_eq!((&*left.steps, left.is_least), (&[3, 7][..], true));
    // Each of these goes only once the one after it has, so single steps are gone through more than once.
    let is_whole =
        |it: &[i32]| it.contains(&0) && it.iter().enumerate().all(|(at, it)| at as i32 == *it);
    let left = shrink(&steps, 5000, is_whole);
    assert_eq!((&*left.steps, left.is_least), (&[0][..], true));
    // What fails without a step at all has none left.
    assert_eq!(shrink(&steps, 200, |_| true).steps, Vec::<i32>::new());
    let whole = shrink(&steps, 5000, |it| it.len() == 60);
    assert_eq!((&whole.steps, whole.is_least), (&steps, true));
}

#[test]
fn it_ends_at_its_bound_with_steps_that_fail() {
    let steps: Vec<i32> = (0..60).collect();
    let mut tried = 0;
    let left = shrink(&steps, 5, |it| {
        tried += 1;
        is_broken(it)
    });
    let Shrunk {
        steps: few,
        runs,
        is_least,
    } = left;
    assert_eq!((tried, runs, is_least), (5, 5, false));
    assert!(
        is_broken(&few) && few.len() > 2 && few.len() < 60,
        "{few:?}"
    );
    let said = said(&steps, 5, |it| assert!(!is_broken(it), "broken"));
    assert!(
        said.contains("found in 5 runs; the runs were used up"),
        "{said}"
    );
}

/// Without 3 there is another fault, which would leave a single step.
#[test]
fn a_walk_that_fails_says_the_few_steps_that_fail_as_it_did_and_no_other_fault() {
    let steps: Vec<i32> = (0..60).collect();
    let said = said(&steps, 200, |it| {
        assert!(!is_broken(it), "broken after {} steps", it.len());
        assert!(it.contains(&3), "another fault of {} steps", it.len());
    });
    let (first, few) = said.split_once('\n').unwrap();
    assert_eq!(first, "broken after 60 steps");
    assert!(
        few.starts_with("seed 5: 2 of its 60 steps fail in the same way"),
        "{few}"
    );
    assert!(
        few.ends_with("none of them can be left out:\n[3, 7]"),
        "{few}"
    );
}

#[test]
fn a_walk_that_passes_is_gone_once() {
    let mut runs = 0;
    walk("seed 5", &[1, 2], 200, |_| runs += 1);
    assert_eq!(runs, 1);
}
