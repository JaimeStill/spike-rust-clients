//! The drafts as the state holds them: which one the view writes in, what the drafts' events mean for the shell, and what
//! a delete does to them.

use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId, SubagentId};

use super::State;
use crate::agents::AgentName;
use crate::area::Talk;
use crate::command::{Address, NoticeKey, Refusal};
use crate::drafts::{Draft, Event, Held, Unsent, UnsentId};
use crate::focus::InView;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::removal::{Target, Unsent as Fate};
use crate::request::Trouble;
use crate::view::SessionView;

/// What a person is told of what they wrote in a session that is gone, wherever they are.
const STRANDED: &str = "A chat session is gone. What you wrote there is kept where it was.";

/// What shows.
impl State {
    /// The message being written where the client is.
    pub fn draft(&self) -> &str {
        self.here().map_or("", |here| self.drafts.text(here))
    }

    /// Why the message that is in the draft again came back. It is told for as long as the draft
    /// holds something that could be sent again.
    pub fn returned(&self) -> Option<&Trouble> {
        self.drafts.returned(self.here()?)
    }

    /// The messages from where the client is that weren't sent and lie beside the draft, in the order they were sent.
    pub fn unsent(&self) -> impl Iterator<Item = &Unsent> + Clone {
        let here = self.here().into_iter();
        here.flat_map(|here| self.drafts.apart(here))
    }

    /// Whether the view has words of a person's that would be out of sight with it: written there, or sent from there
    /// and not arrived, or on their way, which come back there when they don't arrive. A session has its conversation as well.
    pub(super) fn holds_words(&self) -> bool {
        self.here().is_some_and(|(address, _)| match address {
            Address::Session(..) => true,
            Address::New(_) => {
                let has_unsent = self.unsent().any(|it| !it.is_discarded());
                !self.draft().is_empty() || has_unsent || self.sent_to(address).is_some()
            }
        })
    }

    /// Whether the context that shows is known to be gone while the view stays for its words, so that they can go nowhere
    /// from here.
    pub fn is_cut_off(&self) -> bool {
        // The way down is the selected one's, and a chat beside the view can be of another.
        let context = self.address_here().map(Address::context);
        context == Some(self.selected) && self.path.error().is_some_and(Error::is_gone)
    }

    /// Where what a person writes goes, in the chat that shows: the one place that says where they can write one.
    pub(crate) fn here(&self) -> Option<Draft> {
        match self.talk()? {
            Talk::All => None,
            Talk::New(context) => Some((Address::New(context), None)),
            Talk::One(context, SessionView { session, agent }) => {
                Some((Address::Session(context, session), agent))
            }
        }
    }

    /// What deleting something does to the messages that were written in a chat and not sent.
    pub(super) fn unsent_with(&self, target: Target) -> Fate {
        match target {
            Target::Context(id) => self.unsent_in(id),
            Target::Item(_) => Fate::Stays,
            Target::Chat(_, session) if self.drafts.holds(session) => Fate::Kept,
            Target::Chat(..) => Fate::Stays,
        }
    }

    fn unsent_in(&self, gone: ContextId) -> Fate {
        let path = self.path.shown().map_or(&[][..], Path::contexts);
        let on_path = |id| path.iter().position(|it| it.id() == id);
        let of = |at: ContextId| {
            let is_under = on_path(gone).is_some_and(|gone| on_path(at) > Some(gone));
            if at == gone || is_under || self.tree.is_below(at, gone) {
                Fate::Goes
            } else if at == ContextId::ROOT
                || on_path(at).is_some()
                || self.tree.names(at).is_some()
            {
                Fate::Stays
            } else {
                Fate::MayGo
            }
        };
        self.drafts.contexts().map(of).max().unwrap_or_default()
    }
}

/// What a person does.
impl State {
    pub(super) fn check_message(&self) -> Result<(), Refusal> {
        let (address, agent) = self.here().ok_or(Refusal::NotThere)?;
        match address {
            Address::Session(_, session) => self.check_agent(session, agent),
            Address::New(_) => Ok(()),
        }
    }

    pub(super) fn write_message(&mut self, text: String) {
        if let Some(here) = self.here() {
            let event = self.drafts.write(here, text);
            self.take_draft_events(event);
        }
    }

    pub(super) fn check_send_again(&self, id: UnsentId) -> Result<(), Refusal> {
        let (address, message) = self.drafts.check_again(self.writes_here()?, id)?;
        self.check_say(address, &message)
    }

    /// Sends a message that wasn't sent once more, alone. What is written beside it stays as it is.
    pub(super) fn send_again(&mut self, id: UnsentId) -> Result<(), Refusal> {
        let here = self.writes_here()?;
        let (address, message) = self.drafts.check_again(here, id)?;
        self.drafts.take_apart(id, here, &mut self.turns);
        self.send_message(address, message);
        Ok(())
    }

    /// Whether one can be copied or discarded.
    pub(super) fn check_unsent(&self, id: UnsentId) -> Result<(), Refusal> {
        self.drafts.check_act(self.writes_here()?, id).map(|_| ())
    }

    pub(super) fn writes_here(&self) -> Result<Draft, Refusal> {
        self.here().ok_or(Refusal::NotThere)
    }

    /// Hands the text of one to the shell, for the clipboard.
    pub(super) fn copy_unsent(&mut self, id: UnsentId) {
        let text = self.unsent().find(|it| it.id() == id);
        if let Some(text) = text.map(|it| it.text().to_owned()) {
            self.outbox.push(super::Event::CopyWanted(text));
        }
    }

    pub(super) fn check_send_anew(&self, id: UnsentId) -> Result<(), Refusal> {
        let (address, message) = self.drafts.check_anew(self.writes_here()?, id)?;
        self.check_say(address, &message)
    }

    /// Starts a session with it from the list of them, as a first message does: that shows it on its way, goes on into
    /// the session, and has it back if none is made.
    pub(super) fn send_anew(&mut self, id: UnsentId) -> Result<(), Refusal> {
        let (address, message) = self.drafts.check_anew(self.writes_here()?, id)?;
        self.drafts.take_apart(id, (address, None), &mut self.turns);
        self.open(Location::Sessions(address.context()));
        self.send_message(address, message);
        Ok(())
    }

    /// Its text can go into the draft where that shows, which that of a session does once it is read.
    pub(super) fn check_edit_unsent(&self, id: UnsentId) -> Result<(), Refusal> {
        let here = self.writes_here()?;
        self.drafts.check_edit(here, id)?;
        let is_read = match here.0 {
            Address::Session(_, session) => {
                let chat = self.chat(session);
                chat.is_some_and(|chat| chat.thread.shown().is_some())
            }
            Address::New(_) => true,
        };
        is_read.then_some(()).ok_or(Refusal::NotRead)
    }

    pub(super) fn edit_unsent(&mut self, id: UnsentId) {
        let event = self.drafts.edit(id, &mut self.turns);
        self.take_draft_events(event);
        self.request_focus(self.in_chat(InView::Message));
    }

    /// Has the draft's own keys not send what is written here as it is, for [`SEEN`](crate::drafts::SEEN).
    pub(super) fn hold_draft(&mut self) {
        if let Some(here) = self.here() {
            self.drafts.hold(here, Held::Keys, &mut self.turns);
        }
    }

    /// Whether the draft's own keys may send what is written here.
    pub(crate) fn check_keys(&self) -> Result<(), Refusal> {
        self.drafts.check_keys(self.writes_here()?)
    }

    pub(super) fn discard_unsent(&mut self, id: UnsentId) {
        self.drafts.discard(id);
    }

    pub(super) fn check_put_back(&self, id: UnsentId) -> Result<(), Refusal> {
        self.drafts
            .check_put_back(self.writes_here()?, id)
            .map(|_| ())
    }

    /// Takes a discard back. The message may have been seen to arrive meanwhile, and goes then as it would have.
    pub(super) fn put_back(&mut self, id: UnsentId) {
        self.drafts.put_back(id, &mut self.turns);
        if let Some((Address::Session(_, session), _)) = self.here() {
            self.settle_doubts(session);
        }
    }

    /// Leaves a notice of a message in doubt where the client is, or of what is kept there of a session that is gone, since
    /// the person goes elsewhere. What a row said of the chat is over then: a call that comes later is told.
    pub(super) fn leave_talk(&mut self) {
        let Some(here) = self.here() else {
            return;
        };
        self.note_doubt(here);
        if let Address::Session(_, session) = here.0 {
            if let Some(chat) = self.chat_mut(session) {
                chat.is_said_to_wait = false;
            }
            self.note_homeless(session);
        }
    }

    fn note_homeless(&mut self, session: SessionId) {
        if !self.drafts.tells_of_homeless(session) {
            return;
        }
        let Some(context) = self.drafts.home_of(session) else {
            return;
        };
        let to = Location::Session {
            context,
            session,
            agent: None,
        };
        let text = STRANDED.to_owned();
        self.notices
            .set(NoticeKey::Unsent(session, None), Notice { text, to });
    }

    fn note_doubt(&mut self, to: Draft) {
        let (Address::Session(_, session), agent) = to else {
            return;
        };
        if let Some(what) = self.drafts.doubt(to).map(|it| it.of_message()) {
            self.set_wrong((session, agent), NoticeKey::Unsent(session, agent), &what);
        }
    }
}

/// What comes of it.
impl State {
    /// Takes the messages in doubt that a session shows to have arrived out of their drafts again.
    pub(super) fn settle_doubts(&mut self, session: SessionId) {
        let mut chats = self.chats.iter();
        let chat = chats.find(|chat| chat.id == session);
        if let Some(thread) = chat.and_then(|chat| chat.thread.shown()) {
            let events = self.drafts.settle(session, thread);
            self.take_draft_events(events);
        }
    }

    /// Keeps what was written in a session that is gone, where it was.
    pub(super) fn strand(&mut self, session: SessionId, names: &[(SubagentId, AgentName)]) {
        let events = self.drafts.strand(session, names, &mut self.turns);
        self.take_draft_events(events);
    }

    /// Does what the drafts' events say: the notice that a message came back goes, and one that arrived is told, as is what
    /// is kept of a session that is gone.
    pub(super) fn take_draft_events(&mut self, events: impl IntoIterator<Item = Event>) {
        for event in events {
            match event {
                Event::Forgotten(to) => self.renew_notice(to),
                Event::Arrived { to, is_changed } => {
                    self.renew_notice(to);
                    if let Address::Session(_, session) = to.0 {
                        // The last that was told is that no answer came, and that is over.
                        let told = if is_changed {
                            Trouble::Arrived.to_string()
                        } else {
                            "Your message did arrive.".to_owned()
                        };
                        self.tell_of(session, &told);
                    }
                }
                Event::Stranded(session) => {
                    self.tell(STRANDED.to_owned());
                    self.note_homeless(session);
                }
            }
        }
    }

    /// Takes the notice of a doubt away, unless another message there is in doubt still.
    fn renew_notice(&mut self, to: Draft) {
        if let (Address::Session(_, session), agent) = to {
            self.notices.clear(&NoticeKey::Unsent(session, agent));
            self.note_doubt(to);
        }
    }
}
