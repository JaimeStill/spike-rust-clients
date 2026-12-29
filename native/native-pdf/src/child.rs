//! The process that is started for a PDF: it does one piece of work, says what came of it, and ends.
//!
//! It ends too once its input closes, which the process that started it holds open for as long as it lives. So none is
//! left behind by one that crashed or was killed.

#![expect(
    clippy::disallowed_methods,
    reason = "no client has run in this process, so no thread of it asks aws-lc for random numbers as it ends"
)]

use std::io::{self, Read as _, Write as _};
use std::panic::catch_unwind;
use std::process::exit;
use std::thread;

use crate::words::{self, Work};
use crate::{HEAVIEST, LONGEST, Memory, decoder};

/// The decoder panicked.
pub(crate) const PANICKED: i32 = 101;
/// Its memory has no limit, since the program allocates by another than [`Memory`].
pub(crate) const UNLIMITED: i32 = 3;
/// What it was given made no sense.
const UNASKED: i32 = 4;
/// The system doesn't confine it, so it read nothing of the file.
pub(crate) const UNCONFINED: i32 = 8;
/// Whoever started it is gone.
const ALONE: i32 = 5;
/// The file ended before the length that was said of it.
pub(crate) const CUT: i32 = 6;

/// The room for what [`Memory`] doesn't count, in bytes: the program's own data and its stacks.
#[cfg(target_os = "linux")]
const OWN: u64 = 128 << 20;
/// The stack to draw on, the same on every system. The deepest nesting that the decoder allows takes less than 2 MB.
const STACK: usize = 16 << 20;

/// Where this process was started for a PDF, does its work and ends the process. It returns where it wasn't, and the
/// process is a person's own. A program calls it before all else.
pub fn answer() {
    // An argument that is no text is none of ours.
    let arguments = std::env::args_os()
        .skip(1)
        .map_while(|it| it.into_string().ok());
    let Some(work) = Work::of(arguments) else {
        return;
    };
    native_lifecycle::child::begin();
    if !Memory::limit(HEAVIEST) {
        exit(UNLIMITED);
    }
    let Some(work) = work else { exit(UNASKED) };
    // The system would write all of its memory to the disk when it ends by its limit, and tell the person of a crash.
    #[cfg(target_os = "linux")]
    {
        use rustix::process::{DumpableBehavior, set_dumpable_behavior};
        _ = set_dumpable_behavior(DumpableBehavior::NotDumpable);
    }
    // On Windows nothing confines it yet: `docs/decisions/0016-pdf.md`.
    if cfg!(not(windows)) && !is_confined() {
        exit(UNCONFINED);
    }
    let mut input = io::stdin().lock();
    let Some(file) = file(&mut input) else {
        exit(CUT)
    };
    let draws = thread::Builder::new().stack_size(STACK).spawn(move || {
        let said = catch_unwind(|| say(work, file));
        exit(match said {
            Ok(Ok(())) => 0,
            Ok(Err(_)) => ALONE,
            Err(_) => PANICKED,
        });
    });
    if draws.is_err() {
        exit(UNASKED);
    }
    // Nothing more comes, so this waits until the input closes.
    _ = io::copy(&mut input, &mut io::sink());
    exit(ALONE)
}

/// Has the system hold this process to its work, before a byte of the file is read. Where it is `false`, it doesn't.
fn is_confined() -> bool {
    // By the kernel too, which [`Memory`] is no limit for once the file's own code runs. What the program itself holds, and
    // its stacks, isn't counted there.
    #[cfg(target_os = "linux")]
    if !native_lifecycle::child::limit(HEAVIEST as u64 + OWN) {
        return false;
    }
    native_lifecycle::child::confine()
}

/// The file, after its length.
fn file(input: &mut impl io::Read) -> Option<Vec<u8>> {
    let mut length = [0; 8];
    input.read_exact(&mut length).ok()?;
    let length = u64::from_le_bytes(length);
    let mut file = Vec::new();
    file.try_reserve_exact(usize::try_from(length.min(LONGEST)).ok()?)
        .ok()?;
    input
        .take(length.min(LONGEST))
        .read_to_end(&mut file)
        .ok()?;
    (file.len() as u64 == length).then_some(file)
}

fn say(work: Work, file: Vec<u8>) -> io::Result<()> {
    let mut out = io::stdout().lock();
    match work {
        Work::Sizes => match decoder::sizes(file) {
            Ok((sizes, is_damaged)) => out.write_all(&words::sizes(&sizes, is_damaged))?,
            Err(why) => out.write_all(&words::refused(&why))?,
        },
        Work::Draw(ask) => match decoder::draw(file, ask) {
            Ok(page) => {
                out.write_all(&words::drawn(ask.pixels, page.lacks_letters))?;
                out.write_all(&page.pixels)?;
            }
            Err(why) => out.write_all(&words::refused(&why))?,
        },
    }
    out.flush()
}
