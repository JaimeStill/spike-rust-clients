//! What Reactors send reaches the program in order, and wakes it; and a Reactor learns that nobody takes orders now.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use native_lifecycle::orders::orders;

/// An order that can't be cloned, as a program's own may be.
#[derive(Debug, PartialEq, Eq)]
struct Order(u8);

#[test]
fn orders_are_taken_once_oldest_first_and_each_wakes_the_program() {
    let woken = Arc::new(AtomicUsize::new(0));
    let wakes = Arc::clone(&woken);
    let (to, inbox) = orders(Arc::new(move || {
        wakes.fetch_add(1, Ordering::AcqRel);
    }));
    assert_eq!(inbox.take(), []);
    let other = to.clone();
    // From another thread, as a Reactor's are.
    let sent =
        std::thread::spawn(move || (to.send(Order(1)), other.send(Order(2)), to.send(Order(3))));
    assert_eq!(sent.join().unwrap(), (true, true, true));
    assert_eq!(woken.load(Ordering::Acquire), 3);
    assert_eq!(inbox.take(), [Order(1), Order(2), Order(3)]);
    assert_eq!(inbox.take(), []);
}

#[test]
fn an_order_that_nobody_will_take_is_said_not_to_be_sent() {
    let (to, inbox) = orders(Arc::new(|| {}));
    drop(inbox);
    assert!(!to.send(Order(1)));
}
