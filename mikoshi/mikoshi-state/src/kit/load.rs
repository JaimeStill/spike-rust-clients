//! Something read from a service, as a view shows it.

/// What became of a read.
#[derive(Debug, Clone, PartialEq)]
pub enum Load<T, E> {
    /// It is under way. What was shown before stays, so that nothing jumps.
    Reading(Option<T>),
    /// It is here.
    Ready(T),
    /// It failed. What was read before stays only where whoever took the answer [keeps](Load::settle_or_keep) it, and is old.
    Failed(E, Option<T>),
}

impl<T, E> Load<T, E> {
    /// What there is to show: what was read last, also while it is read again, or where that failed and it was kept.
    pub fn shown(&self) -> Option<&T> {
        match self {
            Self::Reading(shown) => shown.as_ref(),
            Self::Ready(shown) => Some(shown),
            Self::Failed(_, shown) => shown.as_ref(),
        }
    }

    /// What there is to show, to change it in place.
    pub fn shown_mut(&mut self) -> Option<&mut T> {
        match self {
            Self::Reading(shown) => shown.as_mut(),
            Self::Ready(shown) => Some(shown),
            Self::Failed(_, shown) => shown.as_mut(),
        }
    }

    /// Why it failed, if it did.
    pub fn error(&self) -> Option<&E> {
        match self {
            Self::Failed(error, _) => Some(error),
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
            Self::Failed(_, shown) => Self::Reading(shown),
        };
    }

    /// Takes the answer, if one is awaited. Where that failed nothing is left to show.
    pub fn settle(&mut self, answer: Result<T, E>) {
        self.settle_or_keep(answer, |_| false);
    }

    /// Takes the answer, if one is awaited. Where that failed, what was read before goes on showing if `keeps` says so of
    /// why: not where the thing is gone, or isn't this person's to read. Whoever shows it says beside it that it is old.
    pub fn settle_or_keep(&mut self, answer: Result<T, E>, keeps: impl FnOnce(&E) -> bool) {
        if let Self::Reading(shown) = self {
            *self = match answer {
                Ok(read) => Self::Ready(read),
                Err(error) => {
                    let shown = shown.take().filter(|_| keeps(&error));
                    Self::Failed(error, shown)
                }
            };
        }
    }
}
