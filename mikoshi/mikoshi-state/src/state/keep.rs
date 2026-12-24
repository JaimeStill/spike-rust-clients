//! What is kept of a chat: a session that is saved, and an answer saved as an analysis.
//!
//! The service saves the same answer as often as it is asked to, an analysis each time. So one is saved from here once: not
//! while another change is on its way, not after it was saved here, and not while an earlier try is in doubt.

use mikoshi_domain::chat::Session;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId, SessionId};

use super::State;
use super::overlay::Overlay;
use crate::chat::SavedAnswer;
use crate::command::{Change, Command, Refusal};
use crate::dialog::Dialog;
use crate::doubt::{Doubt, Look, Seen, noticed};
use crate::focus::{Focus, InDialog};
use crate::request::Trouble;

/// Why an answer isn't saved while it may have been.
const IN_DOUBT: &str =
    "Nobody knows yet whether this answer was saved. The items have to be looked through first.";

impl State {
    /// What saves the answer of a turn of the session that shows, under the name that is written for it.
    pub(crate) fn save_answer(&self, seq: u32) -> Option<Command> {
        let chat = self.shown_chat()?;
        let name = chat.answer_name(seq).trim();
        Some(Command::Change(Change::SaveAnswer {
            context: chat.context,
            session: chat.id,
            seq,
            name: (!name.is_empty()).then(|| name.to_owned()),
        }))
    }

    pub(super) fn check_save_answer(&self, session: SessionId, seq: u32) -> Result<(), Refusal> {
        if let Some(chat) = self.chat(session)
            && chat.thread.shown().is_some()
        {
            let is_there = self.answers_of(chat).iter().any(|it| it.seq == seq);
            is_there.then_some(()).ok_or(Refusal::NotThere)?;
            if chat.saved_as(seq).is_some() {
                return Err(Refusal::IsSaved);
            }
        }
        if self.doubts.may_have_saved(session, seq) {
            return Err(Refusal::Unfinished(IN_DOUBT.to_owned()));
        }
        Ok(())
    }

    /// Whether `change` saves an answer that the open dialog lists.
    pub(super) fn is_of_answers(&self, change: &Change) -> bool {
        let is_open = matches!(self.dialog(), Some(Dialog::Answers { .. }));
        let shown = self.shown_chat().map(|chat| chat.id);
        is_open && matches!(change, Change::SaveAnswer { session, .. } if Some(*session) == shown)
    }

    /// Whether the open dialog has a field for the name of this answer, which it has until the answer is saved.
    pub(super) fn names_answer(&self, seq: u32) -> bool {
        let is_open = matches!(self.dialog(), Some(Dialog::Answers { .. }));
        let is_saved = |seq| {
            self.shown_chat()
                .is_some_and(|it| it.saved_as(seq).is_some())
        };
        is_open && self.answers().iter().any(|it| it.seq == seq) && !is_saved(seq)
    }

    pub(super) fn write_answer_name(&mut self, seq: u32, text: String) {
        let shown = self.shown_chat().map(|chat| chat.id);
        if let Some(chat) = shown.and_then(|id| self.chat_mut(id)) {
            chat.names.retain(|(of, _)| *of != seq);
            chat.names.push((seq, text));
        }
    }

    /// The first answer of the session that shows that isn't saved, as far as is known here.
    pub(super) fn first_unsaved(&self) -> Option<u32> {
        let answers = self.answers().into_iter().map(|it| it.seq);
        answers.into_iter().find(|seq| self.names_answer(*seq))
    }

    /// Notes which answer the open dialog sends, so that it can say of which one there is trouble.
    pub(super) fn note_tried(&mut self, change: &Change) {
        if let (Some(Dialog::Answers { tried }), Change::SaveAnswer { seq, .. }) =
            (self.dialog_mut(), change)
        {
            *tried = Some(*seq);
        }
    }

    pub(super) fn answer_saved(&mut self, session: SessionId, saved: SavedAnswer) {
        let seq = saved.seq;
        if let Some(chat) = self.chat_mut(session) {
            chat.names.retain(|(of, _)| *of != seq);
            chat.saved.retain(|it| it.seq != seq);
            chat.saved.push(saved);
        }
    }

    /// Goes on from the field of an answer that is saved, which is gone with that, to its button, which stays.
    pub(super) fn leave_saved(&mut self, seq: u32) {
        self.request_focus(Focus::Dialog(InDialog::Answer(seq)));
    }

    /// Forgets that an answer was saved as an item that is gone, so that it can be saved again.
    pub(super) fn forget_saved(&mut self, item: ItemId) {
        for chat in &mut self.chats {
            chat.saved.retain(|it| it.item != item);
        }
    }

    pub(super) fn session_saved(&mut self, session: SessionId, is_saved: bool) {
        if let Some(chat) = self.chat_mut(session)
            && let Some(thread) = chat.thread.shown_mut()
        {
            thread.set_saved(is_saved);
        }
        self.view.read_again();
    }

    /// Takes a session as it is, for a change in doubt that was to save or unsave it.
    pub(super) fn see_session(
        &mut self,
        (context, session): (ContextId, SessionId),
        read: Result<&Session, &Error>,
    ) {
        let look = Look::Session(context, session);
        if read.is_err_and(Error::is_gone) {
            if self.doubts.end_kept(look).is_some() {
                self.tell("The session is gone.".to_owned());
            }
            return;
        }
        let now = read.ok().map(|it| it.is_saved);
        let is_done = now.map(|now| {
            move |change: &Change| matches!(change, Change::SaveSession(_, _, to) if *to == now)
        });
        match self.doubts.see_kept(look, is_done) {
            Some(Seen::Done(doubt)) => {
                self.session_saved(session, now.unwrap_or_default());
                self.tell(told_of_session(&doubt));
            }
            Some(Seen::NotYet(Some(trouble))) => self.say_not_kept(look, trouble),
            Some(Seen::NotYet(None)) | None => {}
        }
    }

    /// Takes what an answer was saved as, for a save of it in doubt. Whoever saved it, it is saved.
    pub(super) fn see_saved(
        &mut self,
        (context, session, seq): (ContextId, SessionId, u32),
        read: Result<Vec<(ItemId, String)>, Error>,
    ) {
        let look = Look::Answer(context, session, seq);
        let is_done = read.as_ref().ok().map(|saved| {
            let is_any = !saved.is_empty();
            move |_: &Change| is_any
        });
        match self.doubts.see_kept(look, is_done) {
            Some(Seen::Done(doubt)) => {
                let saved = read.unwrap_or_default();
                let Some((item, name)) = named_as_asked(&doubt, seq, saved) else {
                    return;
                };
                self.tell(format!("Answer {seq} is saved as {name}."));
                self.answer_saved(session, SavedAnswer { seq, item, name });
                self.end_trouble_of(session, seq);
            }
            Some(Seen::NotYet(Some(trouble))) => self.say_not_kept(look, trouble),
            Some(Seen::NotYet(None)) | None => {}
        }
    }

    /// Whether what the open dialog says went wrong is of this answer.
    fn tried(&self, session: SessionId, seq: u32) -> bool {
        let is_its =
            matches!(self.dialog(), Some(Dialog::Answers { tried }) if *tried == Some(seq));
        is_its && self.shows(session) && self.sending().is_none()
    }

    fn end_trouble_of(&mut self, session: SessionId, seq: u32) {
        if self.tried(session, seq)
            && let Some(Overlay::Dialog(_, shown)) = &mut self.overlay
        {
            *shown = None;
        }
    }

    /// Tells that a change in doubt wasn't done, which its notice says by now, and its dialog where that is open.
    fn say_not_kept(&mut self, look: Look, trouble: Trouble) {
        let told = match self.doubts.change_of(look) {
            Some(change) => noticed(change, None, &trouble),
            None => trouble.to_string(),
        };
        if let Look::Answer(_, session, seq) = look
            && self.tried(session, seq)
            && let Some(Overlay::Dialog(_, shown)) = &mut self.overlay
        {
            *shown = Some(trouble);
        }
        self.tell(told);
    }
}

/// Of what an answer was saved as, the newest that has the name this save was to give it, or else the newest.
fn named_as_asked(
    doubt: &Doubt,
    seq: u32,
    mut saved: Vec<(ItemId, String)>,
) -> Option<(ItemId, String)> {
    let asked = match doubt.change() {
        Change::SaveAnswer { name, .. } => name.clone(),
        _ => None,
    };
    let asked = asked.unwrap_or_else(|| usual_name(seq));
    let own = saved.iter().position(|(_, name)| *name == asked);
    (!saved.is_empty()).then(|| saved.swap_remove(own.unwrap_or(0)))
}

/// What the service calls the analysis of an answer that is saved under no name.
pub fn usual_name(seq: u32) -> String {
    format!("answer-{seq}.md")
}

/// What is told of a session that a change in doubt has saved or unsaved, as its answer would have.
fn told_of_session(doubt: &Doubt) -> String {
    let is_saved = matches!(doubt.change(), Change::SaveSession(_, _, true));
    crate::request::session_saved(is_saved)
}
