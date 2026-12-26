//! A phone opens a file by its own share sheet, which nothing here asks for yet.

use super::Answer;
use std::fs::File;
use std::path::Path;

/// Whether this system opens a file at all.
pub const IS_THERE: bool = false;

/// Nothing waits.
#[derive(Debug)]
pub enum Asking {}

/// The phone.
#[derive(Clone, Copy, Debug, Default)]
pub struct System;

impl System {
    #[expect(
        clippy::unused_self,
        reason = "each system's has one, and the others' use it"
    )]
    pub fn open(
        self,
        _path: &Path,
        _file: File,
        tell: impl FnOnce(Answer) + Send + 'static,
    ) -> Option<Asking> {
        let why = "This app can't open a file in another one on a phone yet.";
        tell(Answer::Unable(why.to_owned()));
        None
    }
}
