//! [`Child`]: another program, started bare and gone once it is dropped.
//!
//! What it is started for, what is said to it and how long it may take stay with who starts it.

use std::ffi::OsStr;
use std::io;
use std::process::{ChildStdin, ChildStdout, Command, ExitStatus, Stdio};

/// What starts the program at `path` with nothing of ours: no variable of the environment, where a key may be, nothing that is
/// open here but what it is given for its input and output, and no window. What it says of its errors is lost. Whoever calls this says what its input and its output are.
pub fn bare(path: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(path);
    command.env_clear().stderr(Stdio::null());
    #[cfg(unix)]
    close(&mut command);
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

/// Has all that is open above input, output and errors closed as the program begins. The standard library opens its own files
/// so already; who started us, and a library, may not have. The program isn't left to do it, since it would be one more that
/// each has to remember.
#[cfg(unix)]
#[expect(
    unsafe_code,
    reason = "the standard library can't say what a program is to be given"
)]
fn close(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    /// The most that are looked at one by one, where the system can't be told of all at once.
    const MOST: libc::c_long = 65_536;
    // SAFETY: it reads a number of the system's.
    let most = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) }.clamp(0, MOST);
    let closes = move || {
        // Marked and not closed: the standard library tells by one of these that the program couldn't be started.
        #[cfg(target_os = "linux")]
        // SAFETY: it takes numbers, and closes nothing before the program begins.
        if unsafe {
            libc::syscall(
                libc::SYS_close_range,
                3,
                u32::MAX,
                libc::CLOSE_RANGE_CLOEXEC,
            )
        } == 0
        {
            return Ok(());
        }
        for descriptor in 3..most {
            #[expect(clippy::cast_possible_truncation, reason = "at the most MOST")]
            // SAFETY: as above. One that isn't open is refused.
            unsafe {
                libc::fcntl(descriptor as libc::c_int, libc::F_SETFD, libc::FD_CLOEXEC)
            };
        }
        Ok(())
    };
    // SAFETY: between the two programs it only makes calls to the system, and takes no memory and no lock.
    unsafe { command.pre_exec(closes) };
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
