//! Everything that can go wrong between a call and its answer.
//!
//! [`Error`] has no `Display` and is no `std::error::Error`, by design: what the libraries say of a failure isn't for a
//! person, and without it no message can take it in by habit. Whoever writes a log asks for it, by
//! [`Error::in_log`]; an app says it to a person in its own words, in one place.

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
    /// The connection could not be made, or broke: which, in words for a person, and why.
    Network(String),
    /// The system refused the certificate that the service showed, so no connection was made and nothing was asked.
    Untrusted {
        /// What is wrong with the certificate, as far as the system says.
        why: Distrust,
        /// What the library says of it, for a person.
        detail: Unlogged,
    },
    /// The service took too long to answer, or a stream went silent.
    Timeout,
    /// The work for the call ended before there was an answer, as where it broke down. It may have been sent by then.
    Ended,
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

/// Words that may name the service's address: for a person, and never for a log, so `Debug` leaves them out.
#[derive(Clone, PartialEq, Eq)]
pub struct Unlogged(pub String);

impl fmt::Debug for Unlogged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(left out)")
    }
}

/// Why a system refused a certificate. The systems don't all tell the same reasons apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distrust {
    /// The system trusts nobody who vouches for it.
    UnknownAuthority,
    /// It is for another name than the one that was asked for.
    WrongName,
    /// Its time is over.
    Expired,
    /// Its time hasn't begun.
    NotYetValid,
    /// Now is outside its time, and the system doesn't say on which side.
    OutOfDate,
    /// Any other reason.
    Other,
}

impl Error {
    /// Whether the service refused a write because the resource no longer has the version the write expected
    /// (412): someone changed it meanwhile, and nothing was written over their change.
    pub fn is_stale(&self) -> bool {
        matches!(self, Self::Refused(problem) if problem.status == 412)
    }

    /// Whether the same request may succeed later as it is: the network, a timeout, a certificate that may be renewed
    /// or come to be trusted, and a service that is busy or failing. It doesn't say that this one did nothing. A write whose answer never came
    /// may have happened.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Network(_) | Self::Untrusted { .. } | Self::Timeout | Self::Ended => true,
            Self::Refused(problem) => problem.status == 429 || problem.status >= 500,
            Self::Setup(_)
            | Self::Request(_)
            | Self::ReadOnly
            | Self::UnknownCursor(_)
            | Self::UnknownUpload
            | Self::File(_)
            | Self::FileChanged
            | Self::Corrupt(_)
            | Self::TooLarge { .. }
            | Self::Decode { .. } => false,
        }
    }
}

impl Error {
    /// It as a log has it, with the library's own words, but for those that may name the service's address.
    pub fn in_log(&self) -> InLog<'_> {
        InLog(self)
    }
}

impl Distrust {
    fn in_log(self) -> &'static str {
        match self {
            Self::UnknownAuthority => "its authority isn't trusted",
            Self::WrongName => "it is for another name",
            Self::Expired => "it has expired",
            Self::NotYetValid => "it isn't valid yet",
            Self::OutOfDate => "it has expired or isn't valid yet",
            Self::Other => "for another reason",
        }
    }
}

/// An [`Error`] as a log has it.
#[derive(Debug, Clone, Copy)]
pub struct InLog<'a>(&'a Error);

impl fmt::Display for InLog<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Error::Setup(detail) => write!(f, "can't set up the client: {detail}"),
            Error::Request(detail) => write!(f, "can't send the request: {detail}"),
            Error::ReadOnly => f.write_str("the client is read-only"),
            Error::Refused(problem) => write!(f, "{} {problem}", problem.status),
            Error::UnknownCursor(_) => f.write_str("the service no longer knows where to resume"),
            Error::UnknownUpload => f.write_str("the service no longer holds the upload"),
            Error::File(detail) | Error::Network(detail) => f.write_str(detail),
            Error::Untrusted { why, .. } => {
                write!(f, "the service's certificate was refused: {}", why.in_log())
            }
            Error::FileChanged => f.write_str("the file changed while it was being sent"),
            Error::Corrupt(detail) => write!(f, "what arrived isn't what was sent: {detail}"),
            Error::Timeout => f.write_str("the service took too long"),
            Error::Ended => f.write_str("the work for it ended before its answer"),
            Error::TooLarge { limit } => {
                write!(f, "the service sent more than {limit} bytes at once")
            }
            Error::Decode { status, detail } => {
                write!(f, "can't read the service's answer ({status}): {detail}")
            }
        }
    }
}
