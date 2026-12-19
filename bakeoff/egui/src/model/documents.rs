//! The document list's fixture.

/// How many rows the list holds.
pub const COUNT: usize = 10_000;

/// Where a document's ingest stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Finished.
    Ready,
    /// Still going.
    Running,
    /// Stopped by a fault.
    Failed,
}

impl Status {
    /// The word a person sees.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Running => "running",
            Self::Failed => "failed",
        }
    }
}

/// One row.
#[derive(Clone, Debug)]
pub struct Document {
    /// The file's name.
    pub name: String,
    /// Its size in KB.
    pub size: usize,
    /// Its ingest's state.
    pub status: Status,
}

/// The document at an index counted from zero.
pub fn document(index: usize) -> Document {
    let number = index + 1;
    Document {
        name: format!("document-{number:05}.pdf"),
        size: (number * 7919) % 5000,
        status: match number % 3 {
            1 => Status::Ready,
            2 => Status::Running,
            _ => Status::Failed,
        },
    }
}
