//! Everything that can go wrong in an operation, and the one place that says it to a person.
//!
//! What an [`Error`] shows is one or more whole sentences, each with a capital and a stop, so whoever says more puts its own
//! sentence before or after. They say what happened. What a person can do is for the place that knows what they were at,
//! but for a certificate that the system refuses, whose remedy is the same wherever it is met:
//! beside a read that failed stands Try again, and a write that got no answer says that it may have been done. The
//! libraries' own words are in [`Error::technical`] alone, for the one place where someone looks for them.

use std::borrow::Cow;
use std::fmt;

use native_core::error::{Distrust, Error as ServiceError};
use native_core::problem::Problem;
use native_http::client::TRUST_IS_READ_ONCE;

use crate::content::pdf::PageError;
use crate::content::recording::Trouble;
use crate::items::IngestState;

/// Why an operation did nothing, or gave no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Input that can't be what it was given as, such as an empty name. Nothing was sent.
    Invalid(String),
    /// Conditions that were refused, by this crate before they were sent or by the service.
    Conditions {
        /// Which ones, by their index in the order they were given.
        refused: Vec<usize>,
        /// What is wrong with them.
        detail: String,
    },
    /// A delete that names another number of descendants than the context has. Nothing was deleted.
    Unconfirmed {
        /// How many it has now, which the delete that follows has to name.
        descendants: u64,
    },
    /// A retry of an ingest that can't be retried from its state.
    NotRetryable {
        /// The state it is in.
        state: IngestState,
    },
    /// A PDF that couldn't be opened now, and may be another time.
    Undrawn(PageError),
    /// A recording that couldn't be opened now, and may be another time.
    Unplayed(Trouble),
    /// The service hasn't got the operation, so that nothing was read or changed.
    Lacks(Lack),
    /// Anything else between the call and its answer, the service's other refusals among them.
    Service(ServiceError),
}

/// What a service that is older than this client hasn't got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lack {
    /// [`Sessions::all`](crate::chat::Sessions::all).
    Conversations,
    /// The same of some of them, by a [`Sought`](crate::chat::Sought).
    FindConversations,
    /// [`Sessions::said`](crate::chat::Sessions::said).
    FindSaid,
    /// [`Sessions::rename`](crate::chat::Sessions::rename).
    RenameSession,
    /// [`Sessions::delete`](crate::chat::Sessions::delete).
    DeleteSession,
    /// [`Items::story`](crate::items::Items::story).
    Story,
}

impl fmt::Display for Lack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self {
            Self::Conversations => "list the chats of all contexts",
            Self::FindConversations => "find a chat by its name or its context",
            Self::FindSaid => "find a chat by what was said in it",
            Self::RenameSession => "rename a chat",
            Self::DeleteSession => "delete a chat",
            Self::Story => "tell what happened to an item",
        };
        write!(f, "This server can't {what}. It is older than this client.")
    }
}

impl Error {
    /// Whether the same operation may succeed later as it is. It doesn't say that this one did nothing: a
    /// command whose answer never came may have happened, and whether to send it again is a person's to
    /// decide.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Service(error) => error.is_transient(),
            Self::Undrawn(why) => why.may_pass(),
            Self::Unplayed(why) => why.may_pass(),
            Self::Invalid(_)
            | Self::Conditions { .. }
            | Self::Unconfirmed { .. }
            | Self::Lacks(_)
            | Self::NotRetryable { .. } => false,
        }
    }

    /// Whether the service refused because it doesn't have what the operation names: the context or the
    /// item itself, or the one it was to go in. A [retry](crate::items::Items::retry) is refused the
    /// same way when the item has no ingest to retry. So it doesn't say that a command was done:
    /// [`Operation::was_done`] answers that.
    ///
    /// Only the service's own problem counts, which names its `instance`. A bare 404 from something in
    /// front of the service doesn't. A base URL that names a path the service doesn't have still looks
    /// the same.
    ///
    /// [`Operation::was_done`]: crate::operation::Operation::was_done
    pub fn is_gone(&self) -> bool {
        matches!(self, Self::Service(ServiceError::Refused(problem))
            if problem.status == 404 && problem.member::<String>("instance").is_some())
    }

    /// Whether the service itself ended a search that took it too long. The same one takes as long again, as a rule, and another
    /// may not.
    pub fn took_too_long(&self) -> bool {
        matches!(self, Self::Service(ServiceError::Refused(problem))
            if problem.status == 504 && problem.member::<String>("instance").is_some())
    }

    /// Whether the system refused the service's certificate, so that nothing was asked.
    pub fn is_untrusted(&self) -> bool {
        matches!(self, Self::Service(ServiceError::Untrusted { .. }))
    }

    /// Whether the service refused it for how things are there now, such as a name that another context has.
    pub fn is_conflict(&self) -> bool {
        matches!(self, Self::Service(ServiceError::Refused(problem)) if problem.status == 409)
    }

    /// This, or that the service lacks `what`, where it says that it has no such route: by a 405, or by a 404 of its own that
    /// names nothing which isn't there, as it does of every thing that is gone.
    pub(crate) fn or_lacks(self, what: Lack) -> Self {
        let has_none = matches!(&self, Self::Service(ServiceError::Refused(problem))
            if problem.member::<String>("instance").is_some()
                && (problem.status == 405 || problem.status == 404 && problem.detail.is_none()));
        if has_none { Self::Lacks(what) } else { self }
    }

    /// This, or that the service lacks `what`, where it refuses a request that is as it should be: one that doesn't know a part
    /// of it.
    pub(crate) fn or_unknown(self, what: Lack) -> Self {
        let is_refused = matches!(&self, Self::Service(ServiceError::Refused(problem))
            if problem.member::<String>("instance").is_some() && problem.status == 400);
        if is_refused { Self::Lacks(what) } else { self }
    }

    /// This, or that conditions were refused, where the detail of a refusal has any `named_in` it.
    pub(crate) fn or_conditions(self, named_in: impl Fn(&str) -> Vec<usize>) -> Self {
        let Self::Service(ServiceError::Refused(
            problem @ Problem {
                status: 400,
                detail: Some(detail),
                ..
            },
        )) = &self
        else {
            return self;
        };
        let mut refused = named_in(detail);
        refused.sort_unstable();
        refused.dedup();
        if refused.is_empty() {
            return self;
        }
        Self::Conditions {
            refused,
            detail: problem.to_string(),
        }
    }

    /// What the library says of it, or the numbers, where the sentence leaves that out.
    pub fn technical(&self) -> Option<String> {
        let error = match self {
            Self::Undrawn(why) => return why.technical().map(str::to_owned),
            Self::Service(error) => error,
            _ => return None,
        };
        match error {
            ServiceError::Untrusted { detail, .. } => Some(detail.0.clone()),
            ServiceError::Network(_)
            | ServiceError::Setup(_)
            | ServiceError::Request(_)
            | ServiceError::Corrupt(_)
            | ServiceError::TooLarge { .. }
            | ServiceError::Decode { .. } => Some(error.in_log().to_string()),
            ServiceError::ReadOnly
            | ServiceError::Refused(_)
            | ServiceError::UnknownCursor(_)
            | ServiceError::UnknownUpload
            | ServiceError::File(_)
            | ServiceError::FileChanged
            | ServiceError::Timeout
            | ServiceError::Ended => None,
        }
    }
}

/// `text` as a sentence that stands by itself: with a capital, but for a word that is a name with a `_` in it, and with a
/// stop where it ends in none. One that is a sentence already stays as it is.
pub fn sentence(text: &str) -> String {
    let text = text.trim();
    let first = text.split_whitespace().next().unwrap_or_default();
    let mut said = String::with_capacity(text.len() + 1);
    let mut letters = text.chars();
    if !first.contains('_') {
        said.extend(letters.next().into_iter().flat_map(char::to_uppercase));
    }
    said.push_str(letters.as_str());
    let ends = said.trim_end_matches(['"', '\u{201d}', ')']);
    if !said.is_empty() && !ends.ends_with(['.', '!', '?', '\u{2026}']) {
        said.push('.');
    }
    said
}

/// What a person is told of what went wrong between a call and its answer.
fn told(error: &ServiceError) -> Cow<'static, str> {
    match error {
        ServiceError::Network(_) => "The connection to the service failed.",
        ServiceError::Untrusted { why, .. } => return refused(*why).into(),
        ServiceError::Timeout => "The service took too long to answer.",
        ServiceError::Ended => "The work for it ended early.",
        ServiceError::Refused(problem) if problem.is_bare() => {
            let status = format!("HTTP {}", problem.status);
            let named = Some(&problem.title).filter(|title| **title != status);
            let named = named.map(|title| format!(", {title}")).unwrap_or_default();
            return format!("The service answered with an error: {status}{named}.").into();
        }
        ServiceError::Refused(problem) => return sentence(&problem.to_string()).into(),
        // In our own words, but for the system's reason.
        ServiceError::File(detail) => return sentence(detail).into(),
        ServiceError::FileChanged => "The file changed while it was being sent.",
        ServiceError::Corrupt(_) => "What arrived isn't what was sent, so it wasn't kept.",
        ServiceError::TooLarge { .. } => "The service sent more than this client reads at once.",
        ServiceError::Decode { .. } => "This client can't read what the service answered.",
        ServiceError::UnknownUpload => "The service no longer holds the upload.",
        ServiceError::UnknownCursor(_) => "The service no longer knows how far this was read.",
        ServiceError::ReadOnly => {
            "This client only reads at this service, and changes nothing there."
        }
        ServiceError::Setup(_) => "The client couldn't be set up.",
        ServiceError::Request(_) => "The request couldn't be made.",
    }
    .into()
}

/// What a person is told of a certificate that the system refused, and what they can do, as far as the system says why.
fn refused(why: Distrust) -> String {
    let again = if TRUST_IS_READ_ONCE {
        ", and then start this client again"
    } else {
        ""
    };
    match why {
        Distrust::UnknownAuthority => {
            return format!(
                "This system doesn't trust the authority that signed the service's certificate, so this client didn't connect. Ask whoever runs the service, or your own IT, to have that authority added to this system{again}."
            );
        }
        Distrust::WrongName => {
            "The certificate that was shown is for another address than the one this client was given, so it didn't connect. The address may be mistyped, or somebody else may be answering."
        }
        Distrust::Expired => {
            "The service's certificate has expired, so this client didn't connect. Ask whoever runs the service to renew it, or see whether this system's clock is right."
        }
        Distrust::NotYetValid => {
            "The service's certificate isn't valid yet, so this client didn't connect. See whether this system's clock is right, or ask whoever runs the service."
        }
        Distrust::OutOfDate => {
            "The service's certificate has expired or isn't valid yet, so this client didn't connect. Ask whoever runs the service to renew it, or see whether this system's clock is right."
        }
        Distrust::Other => {
            "This system doesn't accept the service's certificate, so this client didn't connect. Ask whoever runs the service, or your own IT."
        }
    }
    .to_owned()
}

/// The conditions a refusal names by their numbers.
pub(crate) fn numbered_in(detail: &str) -> impl Iterator<Item = usize> {
    detail
        .split("filter[")
        .skip(1)
        .filter_map(|rest| rest.split_once(']')?.0.parse().ok())
}

impl From<ServiceError> for Error {
    fn from(error: ServiceError) -> Self {
        Self::Service(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(detail) | Self::Conditions { detail, .. } => {
                f.write_str(&sentence(detail))
            }
            Self::Unconfirmed { descendants: 1 } => f.write_str("The context has 1 descendant."),
            Self::Unconfirmed { descendants } => {
                write!(f, "The context has {descendants} descendants.")
            }
            Self::NotRetryable { state } => {
                write!(f, "An ingest that is {} can't be retried.", state.as_str())
            }
            Self::Lacks(what) => what.fmt(f),
            Self::Undrawn(why) => why.fmt(f),
            Self::Unplayed(why) => f.write_str(&sentence(&why.to_string())),
            Self::Service(error) => f.write_str(&told(error)),
        }
    }
}

impl std::error::Error for Error {}
