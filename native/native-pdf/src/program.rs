//! The program that is started for each piece of work on a PDF, and the process it becomes, from its start until it is
//! gone.

use std::fs::File;
use std::io::{self, Read, Write as _};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use crate::child::{CUT, PANICKED, UNLIMITED};
use crate::words::{Work, read_drawn, read_sizes};
use crate::{Ask, Drawn, Error, LONGEST, Outline, SLOWEST};

/// How often it is asked whether the work is still wanted.
const TICK: Duration = Duration::from_millis(10);

/// A program whose `main` calls [`answer`](crate::answer) before all else.
#[derive(Debug, Clone)]
pub struct Program {
    path: PathBuf,
    slowest: Duration,
}

impl Program {
    /// The one that runs now.
    pub fn own() -> Self {
        // On Linux this is the very program that runs, though another was installed in its place meanwhile.
        let path = if cfg!(target_os = "linux") {
            PathBuf::from("/proc/self/exe")
        } else {
            // A program that isn't found is said to be so when it is started.
            std::env::current_exe().unwrap_or_default()
        };
        Self::at(path)
    }

    /// The one in the file at `path`.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            slowest: SLOWEST,
        }
    }

    /// It, with less time for each piece of work than [`SLOWEST`].
    pub fn within(self, slowest: Duration) -> Self {
        Self {
            slowest: slowest.min(SLOWEST),
            ..self
        }
    }

    /// How large each page of `file` is, for as long as `is_wanted` says that it is. This blocks its thread for
    /// [`SLOWEST`] at the most. The file is read by position, from its start: where it stands is nobody's, so any number may
    /// read it at once.
    pub fn sizes(
        &self,
        file: impl Into<Arc<File>>,
        is_wanted: impl Fn() -> bool,
    ) -> Result<Outline, Error> {
        self.run(Work::Sizes, file.into(), is_wanted, read_sizes)
    }

    /// The page of `file` that is asked for, with exactly [`Ask::pixels`]. The rest is as for [`sizes`](Self::sizes).
    pub fn draw(
        &self,
        file: impl Into<Arc<File>>,
        ask: Ask,
        is_wanted: impl Fn() -> bool,
    ) -> Result<Drawn, Error> {
        self.run(Work::Draw(ask), file.into(), is_wanted, |it| {
            read_drawn(ask, it)
        })
    }

    fn run<T>(
        &self,
        work: Work,
        file: Arc<File>,
        is_wanted: impl Fn() -> bool,
        read: impl Fn(&[u8]) -> Option<Result<T, Error>>,
    ) -> Result<T, Error> {
        if !is_wanted() {
            return Err(Error::Unwanted);
        }
        let by = Instant::now() + self.slowest;
        let length = file.metadata().map_err(|error| failed(&error))?.len();
        if length > LONGEST {
            return Err(Error::TooLong(length));
        }
        let mut process = Process::start(self, work)?;
        let answer = process.converse(work, file, length)?;
        let answer = loop {
            match answer.recv_timeout(TICK) {
                Ok(answer) => break answer,
                Err(RecvTimeoutError::Timeout) if !is_wanted() => return Err(Error::Unwanted),
                Err(RecvTimeoutError::Timeout) if Instant::now() >= by => {
                    return Err(Error::TooSlow);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(Error::Failed("its answer was lost".to_owned()));
                }
            }
        };
        let ended = process.end();
        if let Some(read) = read(&answer) {
            return read;
        }
        Err(match ended.map(|it| (it.code(), was_aborted(it))) {
            Some((Some(PANICKED), _)) => Error::Damaged,
            Some((Some(UNLIMITED), _)) => {
                Error::Failed("the program sets no limit on its memory".to_owned())
            }
            Some((Some(CUT), _)) => Error::Failed("the file couldn't be read whole".to_owned()),
            // Rust ends a process that has no memory by a signal, and on Windows by a code of the system's.
            Some((None, true)) => Error::TooHeavy,
            Some((Some(code), _)) if !(0..256).contains(&code) => Error::TooHeavy,
            _ => Error::Failed("what draws it gave no answer that makes sense".to_owned()),
        })
    }
}

/// Whether it ended itself by a signal, as Rust does without memory and at the end of a stack.
#[cfg(unix)]
fn was_aborted(ended: ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt as _;
    /// `SIGABRT`.
    const ABORT: i32 = 6;
    ended.signal() == Some(ABORT)
}

/// Elsewhere it ends with a code then.
#[cfg(not(unix))]
fn was_aborted(_ended: ExitStatus) -> bool {
    false
}

fn failed(error: &io::Error) -> Error {
    Error::Failed(error.to_string())
}

/// A file as it is read from its start by its positions alone, whoever else reads it.
struct FromStart {
    file: Arc<File>,
    at: u64,
}

impl Read for FromStart {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        #[cfg(unix)]
        let count = std::os::unix::fs::FileExt::read_at(&*self.file, bytes, self.at)?;
        #[cfg(windows)]
        let count = std::os::windows::fs::FileExt::seek_read(&*self.file, bytes, self.at)?;
        self.at += count as u64;
        Ok(count)
    }
}

/// A process that was started for a PDF. It is gone once this is dropped.
struct Process {
    child: Child,
    /// Held open until then: the process ends when it closes, however this one ended.
    input: Option<Receiver<ChildStdin>>,
}

impl Process {
    fn start(program: &Program, work: Work) -> Result<Self, Error> {
        let mut command = Command::new(&program.path);
        command
            .args(work.arguments())
            // It needs nothing of ours, and a key may be there.
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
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
        let child = command.spawn().map_err(|error| failed(&error))?;
        Ok(Self { child, input: None })
    }

    /// Sends the file, and gives where the whole answer will come. Each is done on a thread of its own, since either can
    /// block for as long as the process lives. Both end with it, and nothing waits for them.
    fn converse(
        &mut self,
        work: Work,
        file: Arc<File>,
        length: u64,
    ) -> Result<Receiver<Vec<u8>>, Error> {
        let pipes = self.child.stdin.take().zip(self.child.stdout.take());
        let (mut input, output) =
            pipes.ok_or_else(|| Error::Failed("it can't be talked to".to_owned()))?;
        let (sent, holds) = channel();
        self.input = Some(holds);
        let sends = move || {
            // A process that ended reads no more, and why it did is known by its end.
            _ = input.write_all(&length.to_le_bytes());
            // One that came up short would be waited for. It isn't, once the input closes.
            if io::copy(&mut FromStart { file, at: 0 }.take(length), &mut input)
                .is_ok_and(|it| it == length)
            {
                _ = sent.send(input);
            }
        };
        let (heard, answer) = channel();
        let hears = move || {
            let mut bytes = Vec::new();
            // What is longer than any answer is cut there, and so makes no sense.
            _ = output.take(work.longest_answer()).read_to_end(&mut bytes);
            _ = heard.send(bytes);
        };
        let thread = || thread::Builder::new().name("native-pdf".to_owned());
        thread().spawn(sends).map_err(|error| failed(&error))?;
        thread().spawn(hears).map_err(|error| failed(&error))?;
        Ok(answer)
    }

    /// Ends the process, unless it has ended, and gives how it did.
    fn end(&mut self) -> Option<ExitStatus> {
        // One that has ended by itself can't be killed, and keeps what it ended with.
        _ = self.child.kill();
        self.child.wait().ok()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.end();
    }
}
