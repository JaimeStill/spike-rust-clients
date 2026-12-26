//! Fallible heap allocation primitives shared by the codec and C ABI.
//!
//! Constructors in the C ABI must report allocator exhaustion instead of
//! reaching Rust's aborting allocation paths.  This module keeps the actual
//! allocation step explicit so nested codec construction can propagate the
//! same error as the outer handle allocation.

use std::cell::Cell;

const FAILPOINT_DISABLED: usize = usize::MAX;

thread_local! {
    static FAIL_AFTER: Cell<usize> = const { Cell::new(FAILPOINT_DISABLED) };
}

#[inline]
fn failpoint_trips() -> bool {
    FAIL_AFTER.with(|remaining| {
        let current = remaining.get();
        if current == FAILPOINT_DISABLED {
            return false;
        }
        if current == 0 {
            remaining.set(FAILPOINT_DISABLED);
            return true;
        }
        remaining.set(current - 1);
        false
    })
}

/// Test-only controls exposed through a hidden module so the C API's unit
/// tests can inject failures into the `ropus` dependency as well as its own
/// wrapper allocations.  The failpoint is disabled by default and has no
/// observable effect on normal callers.
#[cfg(any(test, feature = "unstable-internals"))]
#[doc(hidden)]
pub mod test_support {
    use super::{FAIL_AFTER, FAILPOINT_DISABLED};

    /// Allow `allowed_allocations` fallible allocation attempts, then fail the
    /// next attempt on this thread.
    pub fn fail_after(allowed_allocations: usize) {
        FAIL_AFTER.with(|remaining| remaining.set(allowed_allocations));
    }

    /// Disable allocation-failure injection on this thread.
    pub fn clear_failpoint() {
        FAIL_AFTER.with(|remaining| remaining.set(FAILPOINT_DISABLED));
    }
}

/// Move a staged value into heap storage.
pub fn try_box<T>(value: T) -> Result<Box<T>, ()> {
    if failpoint_trips() {
        return Err(());
    }
    Ok(Box::new(value))
}

/// Allocate a zero-filled `Vec` with an exact capacity.
pub fn try_vec_with_capacity<T>(capacity: usize) -> Result<Vec<T>, ()> {
    if failpoint_trips() {
        return Err(());
    }
    let mut values = Vec::new();
    values.try_reserve_exact(capacity).map_err(|_| ())?;
    Ok(values)
}

/// Allocate and fill a vector without a second infallible allocation.
pub fn try_vec_with_len<T: Clone>(len: usize, value: T) -> Result<Vec<T>, ()> {
    let mut values = try_vec_with_capacity(len)?;
    values.resize(len, value);
    Ok(values)
}

/// Allocate and copy a slice without a second infallible allocation.
pub fn try_vec_from_slice<T: Clone>(source: &[T]) -> Result<Vec<T>, ()> {
    let mut values = try_vec_with_capacity(source.len())?;
    values.extend_from_slice(source);
    Ok(values)
}

/// Convert UTF-8 bytes with replacement semantics using fallible storage.
pub fn try_string_from_utf8_lossy(source: &[u8]) -> Result<String, ()> {
    // A replacement character takes at most three UTF-8 bytes. Reserving this
    // upper bound lets the subsequent pushes run without another allocation.
    let capacity = source.len().checked_mul(3).ok_or(())?;
    let mut bytes = try_vec_with_capacity(capacity)?;
    for character in String::from_utf8_lossy(source).chars() {
        let mut encoded = [0u8; 4];
        bytes.extend_from_slice(character.encode_utf8(&mut encoded).as_bytes());
    }
    String::from_utf8(bytes).map_err(|_| ())
}
