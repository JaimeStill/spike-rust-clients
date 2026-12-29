//! What a child that needs nothing but its input and its output has the system hold it to.

/// Holds this process to what is open to it already: from here on it opens no file, reaches no network, starts no program
/// and touches no other process. It computes, on threads of its own, reads its input and writes its output.
///
/// It holds the threads that the process has already, too. A child calls it after [`begin`](super::begin), and before it reads
/// what a stranger made. Where it is `false` the system doesn't hold it, and it reads none of that. It is so on Windows, where nothing of ours confines
/// a child yet, and on every system but Linux and macOS.
#[must_use = "where it is false, nothing holds"]
pub fn confine() -> bool {
    #[cfg(target_os = "linux")]
    return super::Calls::least().hold();
    // The system's sandbox, whose words for a profile Apple hasn't documented: `docs/decisions/0016-pdf.md`.
    #[cfg(target_os = "macos")]
    return sandboxed_by(c"sandbox_init");
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    return false;
}

/// Looked for by its name, since an app that is linked with what a later system lacks wouldn't start there at all.
#[cfg(target_os = "macos")]
fn sandboxed_by(name: &std::ffi::CStr) -> bool {
    use std::ffi::{c_char, c_int, c_void};
    /// Its named profiles end a program that is built for macOS 27, so this is a profile's own words.
    const NOTHING: &std::ffi::CStr = c"(version 1)(deny default)";
    /// That it is given words, and no name.
    const WORDS: u64 = 0;
    type Init = unsafe extern "C" fn(*const c_char, u64, *mut *mut c_char) -> c_int;
    #[expect(
        unsafe_code,
        reason = "the system's own call, which nothing safe in the tree makes"
    )]
    // SAFETY: the name ends with a zero. What is found by it is the system's `sandbox_init`, of this type by its manual, or
    // nothing. It reads the profile, and writes to `why`, where it fails, a text that is never read, nor given back, since the
    // process ends then.
    unsafe {
        let found: *mut c_void = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        if found.is_null() {
            return false;
        }
        let init = std::mem::transmute::<*mut c_void, Init>(found);
        let mut why = std::ptr::null_mut();
        init(NOTHING.as_ptr(), WORDS, &raw mut why) == 0
    }
}

/// Limits the memory that this process may ask for, to this many bytes, and leaves no copy of it on the disk if it fails. `false` where the
/// kernel doesn't.
///
/// It holds for a decoder that asks for too much, and for code that took the process over as long as that keeps what it wrote writable:
/// memory that was filled and then may only be read isn't counted.
#[cfg(target_os = "linux")]
#[must_use = "where it is false, nothing holds"]
pub fn limit(memory: u64) -> bool {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let limit = |to| Rlimit {
        current: Some(to),
        maximum: Some(to),
    };
    // Not the address space, of which each thread takes much and uses little.
    setrlimit(Resource::Data, limit(room(memory))).is_ok()
        && setrlimit(Resource::Core, limit(0)).is_ok()
}

/// How much of `memory` this process may ask for, by the limits that it was started with, and so what [`limit`] leaves a child of it:
/// a person who gave the app less gave its children no more.
#[cfg(target_os = "linux")]
pub fn room(memory: u64) -> u64 {
    use rustix::process::{Resource, getrlimit};
    let own = getrlimit(Resource::Data);
    [own.current, own.maximum]
        .into_iter()
        .flatten()
        .fold(memory, u64::min)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn a_system_without_a_sandbox_confines_nothing() {
        assert!(!super::sandboxed_by(c"sandbox_init_of_no_system"));
    }
}
