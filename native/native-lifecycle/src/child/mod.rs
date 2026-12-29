//! [`Child`]: another program, started bare and gone once it is dropped.
//!
//! What it is started for, what is said to it and how long it may take stay with who starts it. What it may do beside its work is
//! for the child itself to give up, by [`confine`], or by a longer list of `Calls`, on Linux, where it takes more.

#[cfg(target_os = "linux")]
mod calls;
mod confine;

use std::ffi::OsStr;
use std::io;
use std::process::{ChildStdin, ChildStdout, Command, ExitStatus, Stdio};

#[cfg(target_os = "linux")]
pub use calls::{Calls, Where};
pub use confine::confine;
#[cfg(target_os = "linux")]
pub use confine::{limit, room};

/// What starts the program at `path` with nothing of ours: no variable of the environment, where a key may be, and no
/// window. What it says of its errors is lost. What is left open to it, a program of ours closes by [`begin`]. Whoever calls this says what its input and its output are.
pub fn bare(path: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(path);
    command.env_clear().stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// `CREATE_NO_WINDOW`: a program for the console would open one.
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
        // Windows' own libraries look for their files by it.
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
    }
    command
}

/// What a child of ours calls before all else: it closes what was left open to it, but for its input, its output and its errors,
/// and has the system end it first where memory runs short, before a program that a person works in.
///
/// Whoever started the app may have left it something open, and so may a library. The child closes it, since what starts one
/// would have to mark what is others', and a library on another thread could open one more meanwhile.
pub fn begin() {
    #[cfg(unix)]
    close();
    // The most there is. Any process may raise its own. Where it can't be, the child is as any other program.
    #[cfg(target_os = "linux")]
    let _ = std::fs::write("/proc/self/oom_score_adj", "1000");
}

#[cfg(unix)]
#[expect(
    unsafe_code,
    reason = "the standard library closes what it opened alone"
)]
fn close() {
    /// The most that are closed one by one, where the system can't be told of all at once.
    const MOST: libc::c_long = 65_536;
    // SAFETY: this program has opened nothing yet, so nothing in it owns one of these.
    #[cfg(target_os = "linux")]
    if unsafe { libc::syscall(libc::SYS_close_range, 3, u32::MAX, 0) } == 0 {
        return;
    }
    // SAFETY: it reads a number of the system's.
    let most = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) }.clamp(0, MOST);
    for descriptor in 3..most {
        #[expect(clippy::cast_possible_truncation, reason = "at the most MOST")]
        // SAFETY: as above. One that isn't open is refused.
        unsafe {
            libc::close(descriptor as libc::c_int)
        };
    }
}

/// A program that was started. It is gone once this is dropped, which waits until it is.
#[derive(Debug)]
pub struct Child(std::process::Child);

impl Child {
    /// Starts it.
    pub fn start(mut command: Command) -> io::Result<Self> {
        command.spawn().map(Self)
    }

    /// Its input and its output, once, where both are pipes.
    pub fn pipes(&mut self) -> Option<(ChildStdin, ChildStdout)> {
        self.0.stdin.take().zip(self.0.stdout.take())
    }

    /// Ends it, unless it has ended, and gives how it did.
    pub fn end(&mut self) -> Option<ExitStatus> {
        // One that has ended by itself can't be killed, and keeps what it ended with.
        _ = self.0.kill();
        self.0.wait().ok()
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        self.end();
    }
}
