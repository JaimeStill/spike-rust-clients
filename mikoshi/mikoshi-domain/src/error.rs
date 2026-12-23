//! Everything that can go wrong in an operation.

use std::fmt;

use native_core::error::Error as ServiceError;
use native_core::problem::Problem;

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
    /// Anything else between the call and its answer, the service's other refusals among them.
    Service(ServiceError),
}

impl Error {
    /// Whether the same operation may succeed later as it is. It doesn't say that this one did nothing: a
    /// command whose answer never came may have happened, and whether to send it again is a person's to
    /// decide.
    pub fn is_transient(&self) -> bool {
        matches!(self, Self::Service(error) if error.is_transient())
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

    /// Whether the service refused it for how things are there now, such as a name that another context has.
    pub fn is_conflict(&self) -> bool {
        matches!(self, Self::Service(ServiceError::Refused(problem)) if problem.status == 409)
    }

    /// This, or that conditions were refused, where the detail of a refusal has any `named_in` it.
    pub(crate) fn or_conditions(self, named_in: impl Fn(&str) -> Vec<usize>) -> Self {
        let Self::Service(ServiceError::Refused(Problem {
            status: 400,
            detail: Some(detail),
            ..
        })) = &self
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
            detail: detail.clone(),
        }
    }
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
            Self::Invalid(detail) | Self::Conditions { detail, .. } => f.write_str(detail),
            Self::Unconfirmed { descendants: 1 } => f.write_str("the context has 1 descendant"),
            Self::Unconfirmed { descendants } => {
                write!(f, "the context has {descendants} descendants")
            }
            Self::NotRetryable { state } => {
                write!(f, "an ingest that is {} can't be retried", state.as_str())
            }
            Self::Service(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Service(error) => Some(error),
            _ => None,
        }
    }
}
