//! The process that is started for a PDF: it does one piece of work, says what came of it, and ends.
//!
//! It ends too once its input closes, which the process that started it holds open for as long as it lives. So none is
//! left behind by one that crashed or was killed.

use std::io::{self, Read as _, Write as _};
use std::panic::catch_unwind;
use std::process::{ExitCode, exit};
use std::thread;

use crate::words::{self, Work};
use crate::{HEAVIEST, LONGEST, Memory, decoder};

/// The decoder panicked.
pub(crate) const PANICKED: i32 = 101;
/// Its memory has no limit, since the program allocates by another than [`Memory`].
pub(crate) const UNLIMITED: i32 = 3;
/// What it was given made no sense.
const UNASKED: i32 = 4;
/// Whoever started it is gone.
const ALONE: i32 = 5;

/// The stack to draw on, the same on every system. The deepest nesting that the decoder allows takes less than 2 MB.
const STACK: usize = 16 << 20;

/// Does the work that this process was started for, if it was started for a PDF, and gives what it is to end with. A
/// program calls it before all else. Where it gives `None`, the process is a person's own.
pub fn answer() -> Option<ExitCode> {
    // An argument that is no text is none of ours.
    let arguments = std::env::args_os()
        .skip(1)
        .map_while(|it| it.into_string().ok());
    let work = Work::of(arguments)?;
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
    let mut input = io::stdin().lock();
    let Some(file) = file(&mut input) else {
        exit(UNASKED)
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
            Ok(sizes) => out.write_all(&words::sizes(&sizes))?,
            Err(why) => out.write_all(&words::refused(&why))?,
        },
        Work::Draw(index, wide) => match decoder::draw(file, index, wide) {
            Ok(page) => {
                out.write_all(&words::drawn(page.size, page.lacks_letters))?;
                out.write_all(&page.pixels)?;
            }
            Err(why) => out.write_all(&words::refused(&why))?,
        },
    }
    out.flush()
}
