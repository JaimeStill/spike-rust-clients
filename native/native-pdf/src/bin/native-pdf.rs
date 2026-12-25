//! The crate's own program: what an app's is for a PDF, and nothing beside. The tests start it, and by hand
//! `native-pdf FILE [WIDTH]` says of each page how large it is and how long it takes to draw.

use std::fs::File;
use std::io::Write as _;
use std::process::ExitCode;
use std::time::Instant;

use native_pdf::{Error, Memory, Program, answer};

#[global_allocator]
static MEMORY: Memory = Memory;

fn main() -> ExitCode {
    if let Some(ended) = answer() {
        return ended;
    }
    let mut words = std::env::args_os().skip(1);
    let Some(path) = words.next() else {
        eprintln!("usage: native-pdf FILE [WIDTH]");
        return ExitCode::from(2);
    };
    let wide = words
        .next()
        .and_then(|it| it.to_str()?.parse().ok())
        .unwrap_or(1600);
    let open = || File::open(&path).map_err(|error| Error::Failed(error.to_string()));
    let mut out = std::io::stdout();
    let program = Program::own();
    let began = Instant::now();
    let sizes = match open().and_then(|file| program.sizes(file, || true)) {
        Ok(sizes) => sizes,
        Err(why) => {
            eprintln!("native-pdf: {why}");
            return ExitCode::FAILURE;
        }
    };
    _ = writeln!(out, "{} pages in {:?}", sizes.len(), began.elapsed());
    for (index, size) in sizes.iter().enumerate() {
        let began = Instant::now();
        let drawn = open().and_then(|file| program.draw(file, index, wide, || true));
        let took = began.elapsed().as_millis();
        let (across, down) = (size.wide(), size.high());
        _ = match drawn {
            Ok(it) => writeln!(out, "{index} {across}x{down} {took} ms {it:?}"),
            Err(why) => writeln!(out, "{index} {across}x{down} {took} ms {why}"),
        };
    }
    ExitCode::SUCCESS
}
