//! Opening on macOS and Windows, by `opener`: what a double click in the Finder or the Explorer does.

use super::Answer;
use opener::OpenError;
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Weak};
use std::thread;

/// Whether this system opens a file at all.
pub const IS_THERE: bool = true;

/// Held by whoever waits for the answer.
#[derive(Debug)]
pub struct Asking(#[expect(dead_code, reason = "only whether it is held counts")] Arc<()>);

/// The person's own desktop. There is no other to ask here.
#[derive(Clone, Copy, Debug, Default)]
pub struct System;

impl System {
    pub fn open(
        self,
        path: &Path,
        file: File,
        tell: impl FnOnce(Answer) + Send + 'static,
    ) -> Option<Asking> {
        // Windows lets no other program write to a file that is held open, and some ask to.
        drop(file);
        let held = Arc::new(());
        let waits: Weak<()> = Arc::downgrade(&held);
        let path = path.to_owned();
        let open = move || {
            // It was let go of while this thread began.
            if waits.strong_count() == 0 {
                return;
            }
            let answer = answered(opener::open(path));
            if waits.strong_count() > 0 {
                tell(answer);
            }
        };
        let started = thread::Builder::new().name("open".to_owned()).spawn(open);
        started
            .inspect_err(|why| eprintln!("no thread to open a file: {why}"))
            .ok()?;
        Some(Asking(held))
    }
}

fn answered(opened: Result<(), OpenError>) -> Answer {
    /// Windows' `ERROR_NO_ASSOCIATION`.
    const NO_ASSOCIATION: i32 = 1155;
    match opened {
        Ok(()) => Answer::Opened,
        Err(OpenError::Io(why)) if why.raw_os_error() == Some(NO_ASSOCIATION) => Answer::NoProgram,
        // What macOS' own `open` says of a file that no program is for.
        Err(OpenError::ExitStatus { stderr, .. }) if stderr.contains("No application knows") => {
            Answer::NoProgram
        }
        Err(why) => {
            eprintln!("the system failed to open a file: {why}");
            Answer::Failed("The system couldn't open it.".to_owned())
        }
    }
}
