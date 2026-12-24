//! Decisions of which nobody knows whether the service took them: those that got no answer, and those whose answer was cut
//! off before it said so.
//!
//! They are no change that a later try repeats: the session is read, and says by the calls that wait still.

use mikoshi_domain::id::SessionId;

use super::Doubts;
use crate::command::NoticeKey;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::request::Trouble;

/// Those of one session.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Undecided {
    session: SessionId,
    key: NoticeKey,
    trouble: Trouble,
    notice: Notice<Location>,
}

impl Undecided {
    pub(super) fn key(&self) -> &NoticeKey {
        &self.key
    }

    pub(super) fn notice(&self) -> (&NoticeKey, &Notice<Location>) {
        (&self.key, &self.notice)
    }
}

impl Doubts {
    /// Takes the decisions of a session, of which `notice` tells.
    pub(crate) fn put_decisions(
        &mut self,
        session: SessionId,
        trouble: Trouble,
        notice: Notice<Location>,
    ) {
        _ = self.end_decisions(session);
        self.version += 1;
        self.undecided.push(Undecided {
            session,
            key: NoticeKey::Decided(session),
            trouble,
            notice,
        });
    }

    /// Why it isn't known what became of a session's decisions, where that is so.
    pub(crate) fn of_decisions(&self, session: SessionId) -> Option<&Trouble> {
        let own = self.undecided.iter().find(|it| it.session == session);
        own.map(|it| &it.trouble)
    }

    /// Ends the doubt about a session's decisions, and says whether there was one.
    pub(crate) fn end_decisions(&mut self, session: SessionId) -> bool {
        let count = self.undecided.len();
        self.undecided.retain(|it| it.session != session);
        let had = self.undecided.len() != count;
        self.version += u64::from(had);
        had
    }
}
