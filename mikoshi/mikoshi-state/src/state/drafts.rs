//! What a person writes to an agent: one text for each place they write in.
//!
//! A draft goes with its message when that is sent, and comes back when the message doesn't arrive.

use mikoshi_domain::id::SubagentId;

use super::State;
use crate::command::{Address, Refusal};
use crate::view::{SessionView, View};

/// Where a text that a person writes goes.
pub(super) type Draft = (Address, Option<SubagentId>);

impl State {
    /// The message being written where the client is.
    pub fn draft(&self) -> &str {
        let draft = self.here().and_then(|here| self.draft_for(here));
        draft.unwrap_or_default()
    }

    pub(super) fn here(&self) -> Option<Draft> {
        match &self.view {
            View::Sessions(_) => Some((Address::New(self.selected), None)),
            View::Session(SessionView { session, agent }) => {
                Some((Address::Session(self.selected, *session), *agent))
            }
            _ => None,
        }
    }

    pub(super) fn draft_for(&self, to: Draft) -> Option<&str> {
        let found = self.drafts.iter().find(|(known, _)| *known == to);
        found.map(|(_, text)| text.as_str())
    }

    pub(super) fn set_draft(&mut self, to: Draft, text: String) {
        self.drafts.retain(|(known, _)| *known != to);
        if !text.is_empty() {
            self.drafts.push((to, text));
        }
    }

    /// Puts a text back where it was written, before whatever was written there since.
    pub(super) fn give_back(&mut self, to: Draft, text: &str) {
        let text = match self.draft_for(to) {
            None => text.to_owned(),
            Some(since) if since == text || since.starts_with(&joined(text, "")) => return,
            Some(since) => joined(text, since),
        };
        self.set_draft(to, text);
    }

    /// Takes a text that was put back away again, since it did arrive.
    pub(super) fn take_away(&mut self, to: Draft, text: &str) {
        let rest = match self.draft_for(to) {
            Some(draft) if draft == text => String::new(),
            Some(draft) => match draft.strip_prefix(&joined(text, "")) {
                Some(rest) => rest.to_owned(),
                None => return,
            },
            None => return,
        };
        self.set_draft(to, rest);
    }

    pub(super) fn check_message(&self) -> Result<(), Refusal> {
        self.here().map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn write_message(&mut self, text: String) {
        if let Some(here) = self.here() {
            self.set_draft(here, text);
        }
    }
}

fn joined(first: &str, then: &str) -> String {
    format!("{first}\n\n{then}")
}
