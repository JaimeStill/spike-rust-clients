//! Everything that can go wrong between a call and its answer.

use std::fmt;

use crate::problem::Problem;

/// Why a call gave no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// The client or its runtime could not be made: a base URL that isn't one, or a trust store that
    /// can't be read.
    Setup(String),
    /// A request that can't be written as asked. Nothing was sent.
    Request(String),
    /// A request that could write, refused because the client is read-only. Nothing was sent.
    ReadOnly,
    /// The service answered, and refused.
    Refused(Problem),
    /// The service doesn't know the cursor a read asked to resume after, which is carried here. What
    /// was read before it may no longer match, so the reader starts over with a new read.
    UnknownCursor(String),
    /// The service doesn't hold the upload. It was never there, it expired, it was cancelled, or it finished
    /// and the answer that said so was lost, which only the service's own records can tell apart.
    UnknownUpload,
    /// A file can't be opened, read, or written, a full disk among the reasons.
    File(String),
    /// A file isn't what it was when its upload began, so what the service holds of it is of no use.
    FileChanged,
    /// What was read isn't what its digest or its length promised. None of it is kept.
    Corrupt(String),
    /// The connection could not be made, or broke.
    Network(String),
    /// The service took too long to answer, or a stream went silent.
    Timeout,
    /// The service sent more than the client reads at once, so the rest was not read.
    TooLarge {
        /// The most bytes it reads.
        limit: usize,
    },
    /// The service's answer isn't what was asked for.
    Decode {
        /// The HTTP status it came with.
        status: u16,
        /// What is wrong with it.
        detail: String,
    },
}

impl Error {
    /// Whether the service refused a write because the resource no longer has the version the write expected
    /// (412): someone changed it meanwhile, and nothing was written over their change.
    pub fn is_stale(&self) -> bool {
        matches!(self, Self::Refused(problem) if problem.status == 412)
    }

    /// Whether the same request may succeed later as it is: the network, a timeout, and a service that
    /// is busy or failing. It doesn't say that this one did nothing. A write whose answer never came
    /// may have happened.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Network(_) | Self::Timeout => true,
            Self::Refused(problem) => problem.status == 429 || problem.status >= 500,
            _ => false,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup(detail) => write!(f, "can't set up the client: {detail}"),
            Self::Request(detail) => write!(f, "can't send the request: {detail}"),
            Self::ReadOnly => f.write_str("the client is read-only"),
            Self::Refused(problem) => problem.fmt(f),
            Self::UnknownCursor(_) => f.write_str("the service no longer knows where to resume"),
            Self::UnknownUpload => f.write_str("the service no longer holds the upload"),
            Self::File(detail) => f.write_str(detail),
            Self::FileChanged => f.write_str("the file changed while it was being sent"),
            Self::Corrupt(detail) => write!(f, "what arrived isn't what was sent: {detail}"),
            Self::Network(detail) => write!(f, "network error: {detail}"),
            Self::Timeout => f.write_str("the service took too long"),
            Self::TooLarge { limit } => {
                write!(f, "the service sent more than {limit} bytes at once")
            }
            Self::Decode { status, detail } => {
                write!(f, "can't read the service's answer ({status}): {detail}")
            }
        }
    }
}

impl std::error::Error for Error {}
