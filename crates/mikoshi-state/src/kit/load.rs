//! Something read from a service, as a view shows it.

/// What became of a read.
#[derive(Debug, Clone, PartialEq)]
pub enum Load<T, E> {
    /// It is under way. What was shown before stays, so that nothing jumps.
    Reading(Option<T>),
    /// It is here.
    Ready(T),
    /// It failed.
    Failed(E),
}

impl<T, E> Load<T, E> {
    /// What there is to show: what was read last, also while it is read again.
    pub fn shown(&self) -> Option<&T> {
        match self {
            Self::Reading(shown) => shown.as_ref(),
            Self::Ready(shown) => Some(shown),
            Self::Failed(_) => None,
        }
    }

    /// What there is to show, to change it in place.
    pub fn shown_mut(&mut self) -> Option<&mut T> {
        match self {
            Self::Reading(shown) => shown.as_mut(),
            Self::Ready(shown) => Some(shown),
            Self::Failed(_) => None,
        }
    }

    /// Why it failed, if it did.
    pub fn error(&self) -> Option<&E> {
        match self {
            Self::Failed(error) => Some(error),
            _ => None,
        }
    }

    /// Whether it is under way.
    pub fn is_reading(&self) -> bool {
        matches!(self, Self::Reading(_))
    }

    /// Reads it again, and goes on showing what there is.
    pub fn again(&mut self) {
        *self = match std::mem::replace(self, Self::Reading(None)) {
            Self::Reading(shown) => Self::Reading(shown),
            Self::Ready(shown) => Self::Reading(Some(shown)),
            Self::Failed(_) => Self::Reading(None),
        };
    }

    /// Takes the answer, if one is awaited.
    pub fn settle(&mut self, answer: Result<T, E>) {
        if self.is_reading() {
            *self = match answer {
                Ok(read) => Self::Ready(read),
                Err(error) => Self::Failed(error),
            };
        }
    }
}
