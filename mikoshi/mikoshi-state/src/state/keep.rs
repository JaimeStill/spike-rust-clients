//! What is kept of a chat: a session that is saved, and an answer saved as an analysis.
//!
//! The service saves the same answer as often as it is asked to, an analysis each time. So one is saved from here once: not
//! while another change is on its way, not after it was saved here, and not while an earlier try is in doubt.

use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::{Lasts, Session};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId, SessionId};

use super::State;
use crate::command::{Change, Command, NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::doubt::{Aim, Doubt, Keep, Seen, noticed};
use crate::kept_answers::SavedAnswer;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::request::{Outcome, Trouble, answer_saved, becomes_of, session_saved as told_of};

/// Why an answer isn't saved while it may have been.
const IN_DOUBT: &str =
    "Nobody knows yet whether this answer was saved. The items have to be looked through first.";

/// Why a look for what became of a change says nothing. The session or its context is gone, or what is there can't be told
/// apart, and another look would find no more; or it may go better the next time.
fn unseen(error: &Error) -> Trouble {
    if error.is_gone() || matches!(error, Error::Invalid(_)) {
        Trouble::CannotTell(error.clone())
    } else {
        Trouble::NotLooked(error.clone())
    }
}

impl State {
    /// What becomes of the session that shows: whether the service keeps it, and else until when.
    pub fn becomes_of_session(&self) -> String {
        let thread = self.shown_chat().and_then(|chat| chat.thread.shown());
        // Before it is read there is no control that says it.
        let session = thread.map(Thread::session);
        session.map_or(String::new(), |it| becomes_of(it.is_saved, it.lasts))
    }

    /// What to tell of a session that is no longer saved where the service deletes such a one by itself, as an older one does.
    pub(super) fn said_of_unsaved(
        &self,
        change: &Change,
        result: &Result<Outcome, Trouble>,
    ) -> Option<String> {
        let (Change::SaveSession(context, session, _), Ok(Outcome::SessionSaved(is_saved))) =
            (change, result)
        else {
            return None;
        };
        let lasts = self.known_session(*context, *session)?.lasts;
        (lasts != Lasts::UntilDeleted).then(|| told_of(*is_saved, lasts))
    }

    /// What the answer of a turn of the session that shows was saved as, when that was done here and that is still there.
    pub fn saved_answer(&self, seq: u32) -> Option<&SavedAnswer> {
        self.kept_answers.saved_as(self.shown_chat()?.id, seq)
    }

    /// What the answer of a turn of the session that shows is to be saved under, as it is written so far.
    pub fn answer_name(&self, seq: u32) -> &str {
        let chat = self.shown_chat();
        chat.map_or("", |chat| self.kept_answers.name(chat.id, seq))
    }

    /// What saves the answer of a turn of the session that shows, under the name that is written for it.
    pub(crate) fn save_answer(&self, seq: u32) -> Option<Command> {
        let chat = self.shown_chat()?;
        let name = self.kept_answers.name(chat.id, seq).trim();
        Some(Command::Change(Change::SaveAnswer {
            context: chat.context,
            session: chat.id,
            seq,
            name: (!name.is_empty()).then(|| name.to_owned()),
        }))
    }

    pub(super) fn check_save_answer(&self, session: SessionId, seq: u32) -> Result<(), Refusal> {
        if self.kept_answers.saved_as(session, seq).is_some() {
            return Err(Refusal::IsSaved);
        }
        if let Some(chat) = self.chat(session)
            && chat.thread.shown().is_some()
        {
            let is_there = self.answers_of(chat).iter().any(|it| it.seq == seq);
            is_there.then_some(()).ok_or(Refusal::NotThere)?;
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
        let is_listed = self.answers().iter().any(|it| it.seq == seq);
        is_open && is_listed && self.saved_answer(seq).is_none()
    }

    pub(super) fn write_answer_name(&mut self, seq: u32, text: String) {
        if let Some(session) = self.shown_chat().map(|chat| chat.id) {
            self.kept_answers.write(session, seq, text);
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

    pub(super) fn session_saved(&mut self, session: SessionId, is_saved: bool) {
        if let Some(chat) = self.chat_mut(session)
            && let Some(thread) = chat.thread.shown_mut()
        {
            thread.set_saved(is_saved);
        }
        self.view.read_again();
        // No event tells of it.
        let all = self.topic_of_conversations();
        self.touch(all.as_slice());
    }

    /// Takes a session as it is, for a change in doubt that was to save or unsave it.
    pub(super) fn see_session(
        &mut self,
        (context, session): (ContextId, SessionId),
        read: Result<&Session, &Error>,
        is_old: bool,
    ) {
        let keep = Keep::Session(context, session);
        if read.is_err_and(Error::is_gone) {
            if self.doubts.end(&Aim::Keep(keep)).is_some() {
                self.tell("The session is gone.".to_owned());
            }
            return;
        }
        let now = read.map(|it| it.is_saved);
        let own = self.doubts.of(&Aim::Keep(keep)).and_then(Doubt::change);
        let is_done = |now| matches!(own, Some(Change::SaveSession(_, _, to)) if *to == now);
        let seen = now.map(is_done).map_err(unseen);
        match self.doubts.see_kept(keep, seen, is_old) {
            Some(Seen::Done(doubt)) => {
                self.session_saved(session, now.unwrap_or_default());
                let known = self.known_session(context, session);
                let lasts = known.map_or(Lasts::default(), |it| it.lasts);
                let to = matches!(doubt.change(), Some(Change::SaveSession(_, _, true)));
                self.tell(told_of(to, lasts));
            }
            Some(Seen::NotYet(Some(trouble))) => self.say_not_kept(keep, trouble),
            Some(Seen::NotYet(None)) | None => {}
        }
    }

    /// Keeps what an answer was saved as by `change`. Its dialog says so and leads there. Where that isn't open, a notice does,
    /// once.
    pub(super) fn answer_saved(&mut self, change: &Change, saved: SavedAnswer) {
        let Change::SaveAnswer {
            context, session, ..
        } = change
        else {
            return;
        };
        if !self.is_of_answers(change) {
            let (context, item) = (*context, saved.item);
            let notice = Notice {
                text: answer_saved(saved.seq, &saved.name),
                to: Location::Item { context, item },
            };
            self.notices.set(NoticeKey::SavedAnswer(item), notice);
        }
        self.kept_answers.save(*session, saved);
    }

    /// Forgets what an answer was saved as, with the notice that leads there: the item is gone.
    pub(super) fn forget_saved_answer(&mut self, item: ItemId) {
        self.kept_answers.forget(item);
        self.notices.clear(&NoticeKey::SavedAnswer(item));
    }

    /// Takes what an answer was saved as, for a save of it in doubt. Whoever saved it, it is saved.
    pub(super) fn see_saved(
        &mut self,
        (context, session, seq): (ContextId, SessionId, u32),
        read: Result<Vec<(ItemId, String)>, Error>,
        is_old: bool,
    ) {
        let keep = Keep::Answer(context, session, seq);
        let is_done = read.as_ref().map(|saved| !saved.is_empty());
        match self.doubts.see_kept(keep, is_done.map_err(unseen), is_old) {
            Some(Seen::Done(doubt)) => {
                let saved = read.unwrap_or_default();
                let Some((item, name)) = named_as_asked(&doubt, seq, saved) else {
                    return;
                };
                self.tell(answer_saved(seq, &name));
                if let Some(change) = doubt.change() {
                    self.answer_saved(change, SavedAnswer { seq, item, name });
                }
                self.end_trouble_of(session, seq);
            }
            Some(Seen::NotYet(Some(trouble))) => self.say_not_kept(keep, trouble),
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
        if self.tried(session, seq) {
            self.set_trouble(None);
        }
    }

    /// Tells that a change in doubt wasn't done, or that this can't be found out. Its notice says so by now, and its dialog
    /// where that is open.
    fn say_not_kept(&mut self, keep: Keep, trouble: Trouble) {
        let told = match self.doubts.of(&Aim::Keep(keep)).and_then(Doubt::change) {
            Some(change) => noticed(change, None, &trouble),
            None => trouble.to_string(),
        };
        if let Keep::Answer(_, session, seq) = keep
            && self.tried(session, seq)
        {
            self.set_trouble(Some(trouble));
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
        Some(Change::SaveAnswer { name, .. }) => name.clone(),
        _ => None,
    };
    let asked = asked.unwrap_or_else(|| Session::usual_name(seq));
    let own = saved.iter().position(|(_, name)| *name == asked);
    (!saved.is_empty()).then(|| saved.swap_remove(own.unwrap_or(0)))
}
