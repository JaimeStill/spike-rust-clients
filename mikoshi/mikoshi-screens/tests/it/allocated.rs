//! Counts what a test allocates, by which a copy of something large is seen.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// The system's own, which every test of this binary allocates by.
struct Counting;

#[global_allocator]
static ALL: Counting = Counting;

thread_local! {
    /// From what size one counts, and how many came. Each test has a thread of its own.
    static LARGE: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

fn note(size: usize) {
    // None counts while a thread ends.
    let _ = LARGE.try_with(|large| {
        if let Some((least, count)) = large.get()
            && size >= least
        {
            large.set(Some((least, count + 1)));
        }
    });
}

#[expect(
    unsafe_code,
    reason = "only the global allocator sees every allocation"
)]
// SAFETY: each call goes on to the system's allocator as it came, and a note of its size allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY: the caller's word on `layout` holds for the system's too.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        note(size);
        // SAFETY: as above, and `at` came from the system's.
        unsafe { System.realloc(at, layout, size) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: as above, and `at` came from the system's.
        unsafe { System.dealloc(at, layout) }
    }
}

/// What this does, and how many allocations of `least` bytes and more it takes on this thread.
pub fn large_ones<T>(least: usize, run: impl FnOnce() -> T) -> (T, usize) {
    LARGE.set(Some((least, 0)));
    let done = run();
    let large = LARGE.take();
    (done, large.map_or(0, |(_, count)| count))
}
