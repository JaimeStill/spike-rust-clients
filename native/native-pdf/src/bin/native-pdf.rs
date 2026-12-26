//! The crate's own program: what an app's is for a PDF, and nothing beside. The tests start it. By hand,
//! `native-pdf FILE` says how many pages it has, and `native-pdf FILE INDEX WIDTH` draws that one, counted from 0.

use std::fs::File;
use std::process::ExitCode;

use native_pdf::{Ask, Error, Memory, Outline, Program, answer};

#[global_allocator]
static MEMORY: Memory = Memory;

fn main() -> ExitCode {
    answer();
    let words: Vec<String> = std::env::args().skip(1).collect();
    let came = match &words[..] {
        [path] => said(path, None),
        [path, index, wide] => match (index.parse(), wide.parse()) {
            (Ok(index), Ok(wide)) => said(path, Some((index, wide))),
            _ => return usage(),
        },
        _ => return usage(),
    };
    match came {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("native-pdf: {why}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: native-pdf FILE [INDEX WIDTH]");
    ExitCode::from(2)
}

fn said(path: &str, page: Option<(usize, u32)>) -> Result<String, Error> {
    let open = || File::open(path).map_err(|error| Error::Failed(error.to_string()));
    let program = Program::own();
    let Outline { sizes, is_damaged } = program.sizes(open()?, || true)?;
    let Some((index, wide)) = page else {
        let damaged = if is_damaged { ", damaged" } else { "" };
        return Ok(format!("{} pages{damaged}", sizes.len()));
    };
    let size = sizes.get(index).ok_or(Error::NoPage(index))?;
    let drawn = program.draw(open()?, Ask::new(index, size, wide), || true)?;
    Ok(format!("{drawn:?}"))
}
