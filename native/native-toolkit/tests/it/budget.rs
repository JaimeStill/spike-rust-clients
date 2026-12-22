//! What a frame has for work that can wait, counted in steps, as a test's window counts it.

use native_toolkit::Budget;

#[test]
fn a_budget_in_steps_does_that_many_steps_and_then_says_more_is_left() {
    let mut budget = Budget::steps(3);
    let mut done = 0;
    // A budget that never ran out would stop here, at 100, rather than run on.
    assert!(budget.work(|| {
        done += 1;
        done < 100
    }));
    assert_eq!(done, 3);
    assert!(!budget.is_left());
    // What can't wait is done, and counts nothing; what can wait waits for the next frame.
    assert_eq!(budget.spend(|| 7), 7);
    assert!(budget.work(|| {
        done += 1;
        done < 100
    }));
    assert_eq!(done, 3);
}

#[test]
fn work_that_ends_within_a_budget_in_steps_says_none_is_left_and_leaves_the_rest() {
    let mut budget = Budget::steps(3);
    let mut left = 2;
    let is_more = budget.work(|| {
        left -= 1;
        left > 0
    });
    assert!(!is_more);
    assert!(budget.is_left());
}

#[test]
fn a_budget_in_time_works_until_its_time_is_spent() {
    let mut budget = Budget::default();
    let mut done = 0_u64;
    // Time passes with each step, so it ends; a budget that never ran out would stop here instead.
    assert!(budget.work(|| {
        done += 1;
        done < 1_000_000_000
    }));
    assert!(done > 0);
    assert!(!budget.is_left());
}
