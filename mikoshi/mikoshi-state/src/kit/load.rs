//! Something read from a service, as a view shows it.

/// What became of a read.
#[derive(Debug, Clone, PartialEq)]
pub enum Load<T, E> {
    /// It is under way. What was shown before stays, so that nothing jumps.
    Reading(Option<T>),
    /// It is under way after the last try failed, and what was read before that shows on. That is as old as it was: only a read
    /// that comes through makes it new.
    Retrying(E, T),
    /// It is here.
    Ready(T),
    /// It failed. What was read before stays only where whoever took the answer [keeps](Load::settle_or_keep) it, and is old.
    Failed(E, Option<T>),
}

impl<T, E> Load<T, E> {
    /// What there is to show: what was read last, also while it is read again, or where that failed and it was kept.
    pub fn shown(&self) -> Option<&T> {
        match self {
            Self::Reading(shown) | Self::Failed(_, shown) => shown.as_ref(),
            Self::Retrying(_, shown) | Self::Ready(shown) => Some(shown),
        }
    }

    /// What there is to show, where the last read of it came through. What only [shows on](Self::shown) after one that failed
    /// says nothing of how it is now.
    pub fn current(&self) -> Option<&T> {
        self.shown().filter(|_| self.error().is_none())
    }

    /// What there is to show, to change it in place.
    pub fn shown_mut(&mut self) -> Option<&mut T> {
        match self {
            Self::Reading(shown) | Self::Failed(_, shown) => shown.as_mut(),
            Self::Retrying(_, shown) | Self::Ready(shown) => Some(shown),
        }
    }

    /// Why it failed, if it did. Where what was read before shows on, this holds until a read comes through: it is still old
    /// while it is tried again, and what says so neither goes nor comes back with each try.
    pub fn error(&self) -> Option<&E> {
        match self {
            Self::Failed(error, _) | Self::Retrying(error, _) => Some(error),
            Self::Reading(_) | Self::Ready(_) => None,
        }
    }

    /// Whether another try is under way, or `None` where there is [nothing to try again](Self::error).
    pub fn tries_again(&self) -> Option<bool> {
        self.error().map(|_| self.is_reading())
    }

    /// Whether it is under way.
    pub fn is_reading(&self) -> bool {
        matches!(self, Self::Reading(_) | Self::Retrying(..))
    }

    /// Reads it again, and goes on showing what there is.
    pub fn again(&mut self) {
        *self = match std::mem::replace(self, Self::Reading(None)) {
            Self::Ready(shown) => Self::Reading(Some(shown)),
            Self::Failed(error, Some(shown)) => Self::Retrying(error, shown),
            Self::Failed(_, None) => Self::Reading(None),
            under_way => under_way,
        };
    }

    /// Reads another in its place, such as the next page. What there is shows on until that comes, and why it couldn't be read
    /// again is no matter any more.
    pub fn another(&mut self) {
        *self = match std::mem::replace(self, Self::Reading(None)) {
            Self::Reading(shown) | Self::Failed(_, shown) => Self::Reading(shown),
            Self::Retrying(_, shown) | Self::Ready(shown) => Self::Reading(Some(shown)),
        };
    }

    /// Awaits no answer any more, where something shows: it stands as it did before it was read again.
    pub fn stop(&mut self) {
        *self = match std::mem::replace(self, Self::Reading(None)) {
            Self::Reading(Some(shown)) => Self::Ready(shown),
            Self::Retrying(error, shown) => Self::Failed(error, Some(shown)),
            other => other,
        };
    }

    /// Takes the answer, if one is awaited. Where that failed nothing is left to show.
    pub fn settle(&mut self, answer: Result<T, E>) {
        self.settle_or_keep(answer, |_| false);
    }

    /// Takes the answer, if one is awaited. Where that failed, what was read before goes on showing if `keeps` says so of
    /// why: what may pass, so not where the thing is gone or is refused. Whoever shows it says beside it that it is old.
    pub fn settle_or_keep(&mut self, answer: Result<T, E>, keeps: impl FnOnce(&E) -> bool) {
        if !self.is_reading() {
            return;
        }
        *self = match answer {
            Ok(read) => Self::Ready(read),
            Err(error) => {
                let shown = match std::mem::replace(self, Self::Reading(None)) {
                    Self::Reading(shown) => shown,
                    Self::Retrying(_, shown) => Some(shown),
                    Self::Ready(_) | Self::Failed(..) => None,
                };
                let shown = shown.filter(|_| keeps(&error));
                Self::Failed(error, shown)
            }
        };
    }
}
