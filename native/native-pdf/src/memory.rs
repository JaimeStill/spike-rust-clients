//! A limit on what a process allocates, which holds on every system, and what a process gives back of it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

/// The system's allocator, with a limit that is off until [`answer`](crate::answer) sets one in a process that was started
/// for a PDF. Until then each allocation costs one more read of a number that never changes. Past the limit there is no
/// memory, by which Rust ends the process.
///
/// A program makes it its own by `#[global_allocator] static MEMORY: Memory = Memory;`, and says in its main that what is large
/// is [given back](Self::give_back).
#[derive(Debug, Clone, Copy, Default)]
pub struct Memory;

/// [`usize::MAX`] while there is none.
static LIMIT: AtomicUsize = AtomicUsize::new(usize::MAX);
/// What was taken since the limit was set, less what was let go. What was taken earlier, by a process that has only just
/// begun, isn't counted, and makes room as it goes.
static TAKEN: AtomicIsize = AtomicIsize::new(0);

/// From this size on, what a program lets go of goes back to the system at once: a page's picture, and a file.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const LARGE: i32 = 1 << 20;

impl Memory {
    /// Has the system get back each large piece of memory as the program lets go of it. A program's own main calls it once, at
    /// any time: it is a policy for all that the program allocates, whatever of it is a PDF's.
    ///
    /// It is for glibc, which by itself raises the size at which it does so, up to 32 MB, to that of whatever was let go last,
    /// and takes what is smaller from a store for each thread, of which it gives back little: a PDF opened, enlarged and left
    /// 24 times kept 577 MB so, and 74 by this (2026-12-26). What it costs is that each such piece is mapped anew. Elsewhere it
    /// does nothing.
    pub fn give_back() {
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        {
            #[expect(
                unsafe_code,
                reason = "glibc's setting, which nothing safe in the tree sets"
            )]
            // SAFETY: it takes two numbers, may be called at any time, and changes only where later allocations come from.
            // Where it fails, all is as it was.
            unsafe {
                libc::mallopt(libc::M_MMAP_THRESHOLD, LARGE);
            }
        }
    }

    /// Sets the limit, once and for as long as the process lives. Says whether it holds: it doesn't where the program
    /// allocates by another.
    pub(crate) fn limit(most: usize) -> bool {
        LIMIT.store(most, Ordering::Relaxed);
        // An allocation that nothing uses may be left out by the compiler, and would then seem to succeed.
        let mut trial = Vec::<u8>::new();
        let came = trial.try_reserve_exact(most.saturating_add(1));
        std::hint::black_box(&trial);
        came.is_err()
    }

    /// Notes that this much more is asked for, and says whether there is room.
    fn take(size: usize) -> bool {
        let most = LIMIT.load(Ordering::Relaxed);
        if most == usize::MAX {
            return true;
        }
        // An allocation is never larger than an `isize`.
        let size = size as isize;
        let before = TAKEN.fetch_add(size, Ordering::Relaxed);
        let has_room = before.saturating_add(size) <= most as isize;
        if !has_room {
            TAKEN.fetch_sub(size, Ordering::Relaxed);
        }
        has_room
    }

    fn give(size: usize) {
        if LIMIT.load(Ordering::Relaxed) != usize::MAX {
            TAKEN.fetch_sub(size as isize, Ordering::Relaxed);
        }
    }

    /// `take`, and what `allocate` gives then, or nothing.
    fn within(size: usize, allocate: impl FnOnce() -> *mut u8) -> *mut u8 {
        if !Self::take(size) {
            return std::ptr::null_mut();
        }
        let at = allocate();
        if at.is_null() {
            Self::give(size);
        }
        at
    }
}

#[expect(
    unsafe_code,
    reason = "only the global allocator sees every allocation, and a limit in the kernel holds on Linux alone"
)]
// SAFETY: each call goes on to the system's allocator as it came, or gives null, which says that there is no memory.
// Counting allocates nothing and can't panic.
unsafe impl GlobalAlloc for Memory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's word on `layout` holds for the system's too.
        Self::within(layout.size(), || unsafe { System.alloc(layout) })
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as above.
        Self::within(layout.size(), || unsafe { System.alloc_zeroed(layout) })
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // Both may be there while it moves, so there has to be room for all of the new one.
        // SAFETY: as above, and `at` came from the system's.
        let moved = Self::within(size, || unsafe { System.realloc(at, layout, size) });
        if !moved.is_null() {
            Self::give(layout.size());
        }
        moved
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: as above, and `at` came from the system's.
        unsafe { System.dealloc(at, layout) };
        Self::give(layout.size());
    }
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    #[test]
    fn a_page_goes_back_to_the_system_after_a_larger_one_went() {
        super::Memory::give_back();
        // What stands by itself, by which the system has it back as it goes.
        #[expect(unsafe_code, reason = "only glibc says where its memory comes from")]
        // SAFETY: it only reads.
        let apart = || unsafe { libc::mallinfo2() }.hblkhd;
        let hold = |size: usize| std::hint::black_box(vec![1_u8; size]);
        // By itself glibc takes from here on all that is smaller than this from its store.
        drop(hold(30 << 20));
        let before = apart();
        let page = hold(20 << 20);
        assert!(apart() >= before + (20 << 20));
        drop(page);
        assert_eq!(apart(), before);
    }
}
