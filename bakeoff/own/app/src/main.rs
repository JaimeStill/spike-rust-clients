//! The sample of a client SDK of our own: an answer, a message field, and a dialog.

use bakeoff_own::{Options, run};
use std::error::Error;
use std::process::ExitCode;

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("bakeoff-own: {fault}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<(), Box<dyn Error>> {
    run(Options::from_environment()?)?;
    Ok(())
}
