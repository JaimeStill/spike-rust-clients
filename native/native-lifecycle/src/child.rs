//! [`Child`]: another program, started bare and gone once it is dropped.
//!
//! What it is started for, what is said to it and how long it may take stay with who starts it.

use std::ffi::OsStr;
use std::io;
use std::process::{ChildStdin, ChildStdout, Command, ExitStatus, Stdio};

/// What starts the program at `path` with nothing of ours: no variable of the environment, where a key may be, and no
/// window. What it says of its errors is lost. Whoever calls this says what its input and its output are.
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
