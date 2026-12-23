//! Several pieces of work at once: how many, in what order, and what dropping them does.

use std::num::NonZeroUsize;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use native_http::gather::{gather, gather_within};
use native_http::runtime::Runtime;

/// Work that a test starts by polling and ends by hand.
#[derive(Default)]
struct Piece {
    waker: Option<Waker>,
    done: bool,
    dropped: bool,
}

#[derive(Clone)]
struct Pieces(Arc<Mutex<Vec<Piece>>>);

struct Held(Pieces, usize);

impl Pieces {
    fn new(count: usize) -> Self {
        Self(Arc::new(Mutex::new(
            (0..count).map(|_| Piece::default()).collect(),
        )))
    }

    fn work(&self) -> Vec<Held> {
        let count = self.0.lock().map_or(0, |pieces| pieces.len());
        (0..count).map(|index| Held(self.clone(), index)).collect()
    }

    fn count(&self, of: impl Fn(&Piece) -> bool) -> usize {
        self.0
            .lock()
            .map_or(0, |pieces| pieces.iter().filter(|piece| of(piece)).count())
    }

    fn started(&self) -> usize {
        self.count(|piece| piece.waker.is_some())
    }

    fn end(&self, index: usize) {
        if let Ok(mut pieces) = self.0.lock() {
            pieces[index].done = true;
            if let Some(waker) = &pieces[index].waker {
                waker.wake_by_ref();
            }
        }
    }
}

impl Future for Held {
    type Output = usize;

    fn poll(self: std::pin::Pin<&mut Self>, context: &mut Context<'_>) -> Poll<usize> {
        match self.0.0.lock() {
            Ok(mut pieces) if !pieces[self.1].done => {
                pieces[self.1].waker = Some(context.waker().clone());
                Poll::Pending
            }
            _ => Poll::Ready(self.1),
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Ok(mut pieces) = self.0.0.lock() {
            pieces[self.1].dropped = true;
        }
    }
}

#[test]
fn no_more_than_the_limit_run_and_results_keep_the_order_of_the_work() {
    let pieces = Pieces::new(6);
    let mut all = pin!(gather(NonZeroUsize::new(3).unwrap(), pieces.work()));
    let mut context = Context::from_waker(Waker::noop());
    let mut poll = || all.as_mut().poll(&mut context);
    assert!(poll().is_pending());
    assert_eq!(pieces.started(), 3);
    pieces.end(2);
    pieces.end(1);
    assert!(poll().is_pending());
    pieces.end(0);
    assert!(poll().is_pending());
    assert_eq!(pieces.started(), 6);
    for last in [5, 4] {
        pieces.end(last);
        assert!(poll().is_pending());
    }
    pieces.end(3);
    assert_eq!(poll(), Poll::Ready(vec![0, 1, 2, 3, 4, 5]));
}

#[test]
fn dropping_it_drops_the_work_and_starts_no_more() {
    let pieces = Pieces::new(4);
    {
        let mut all = pin!(gather(NonZeroUsize::new(2).unwrap(), pieces.work()));
        let mut context = Context::from_waker(Waker::noop());
        assert!(all.as_mut().poll(&mut context).is_pending());
    }
    assert_eq!(pieces.count(|piece| piece.dropped), 4);
    assert_eq!(pieces.started(), 2);
}

#[test]
fn no_work_is_done_at_once() {
    let mut none = pin!(gather(NonZeroUsize::MIN, Pieces::new(0).work()));
    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(none.as_mut().poll(&mut context), Poll::Ready(vec![]));
}

/// The first has ended, the second never does, and the third would start after it.
#[test]
fn what_has_not_ended_within_the_limit_is_cancelled_or_never_starts() {
    let pieces = Pieces::new(3);
    pieces.end(0);
    let limit = Duration::from_millis(50);
    let all = gather_within(NonZeroUsize::MIN, limit, pieces.work());
    let all = Runtime::new().unwrap().block_on(all);
    assert_eq!(all, [Some(0), None, None]);
    // The one that has ended is never asked to wait.
    assert_eq!(pieces.started(), 1);
    assert_eq!(pieces.count(|piece| piece.dropped), 3);
}
