//! What a person writes to an agent: one text for each place they write in, and beside it the messages from there that
//! weren't sent. A closed module of the state.
//!
//! A draft goes with its message when that is sent. A message that doesn't arrive comes back:
//!
//! - into the draft, where nothing is written there;
//! - and otherwise [apart](Unsent) from it, whole, with why. What the person is typing by then isn't touched, so no key and
//!   no Enter that is meant for that sends the first words again within it.
//!
//! This is how a client keeps an unsent message by custom: beside what is being written, to be sent again, and never
//! mixed with it. The draft that takes it back while it is empty is what this client adds, since there it can be mended
//! and sent as anything else is.
//!
//! # What was written in a session that is gone
//!
//! A session goes as a person deletes it, here or in another client, or with its context; an older service deletes one by its
//! age too. Once that is known, what is written there is an unsent message too, [for no session](Unsent::is_homeless): there is no agent left to write to, so none of it is a
//! draft any more. It stays where the session was, until the person sends it as a new session or discards it. Should the
//! session be there after all, what was only written is in its draft again.
//!
//! # A message that nobody knows of
//!
//! The service gives a message no id that this client could ask about, and takes the same words twice. So one whose
//! send got no answer comes back too, and is in doubt. Words leave their place only when it is certain that they
//! arrived. The doubt ends in one of three ways:
//!
//! - The very agent that the message was for is seen to have been told its words more often than it can have been
//!   without it. Where the person has changed its words since, theirs stay, and they are told.
//! - The person sends the words, knowing of the doubt: from that draft, or again as they are.
//! - The person clears the draft and writes something else, or discards the message and goes on.
//!
//! What is certain is what an agent's turns hold, and what waits for it: the service's queue doesn't say for whom a
//! message is, so one there counts only where this client sent it and heard so, or where the session has no sub-agent.
//! Any other ends no doubt until an agent takes it.
//!
//! What an agent can have been told is counted the other way, at each send, as the most it can be: what it was seen to
//! be told, every message that waits for nobody known, and every one sent to it from here before, seen or not and given
//! up or not (`Said`). So whichever of them shows later, or is taken later, was counted, and is no sign of this one.
//! And the same words sent after it, while it is still in doubt, are counted against it: which of the two an agent then
//! has, nobody can tell.
//!
//! The price is that a doubt can stay though the message arrived, until the person sends or gives it up:
//!
//! - where the agent's turns weren't all read when it was sent, or when the same words were sent to it before;
//! - where the same words were sent to it before or after and never arrived, as after a second try;
//! - where the same words waited for nobody known when it was sent, and another agent took those.
//!
//! # A press that was meant for the send before
//!
//! A connection can break at once, and then the words are back before the second press of a double click, which would send
//! them again unread. So for `SEEN` after they came back the state refuses to send them, whoever asks. Words that the
//! person has changed since are theirs, and go.
//!
//! The buttons of a message that lies apart are held (`Hold`) as well: once one of them took it away, others stand in its
//! place, and the focus is elsewhere. So for as long none of them acts, and what is in the draft isn't sent as it is.
//!
//! Where the answer ends while the focus is on Stop, that falls to the draft, and an Enter for Stop would send what is written
//! there. So for as long the draft's own keys don't send it as it is (`Held::Keys`), once whoever shows the state has said
//! that the focus fell ([`Command::HoldDraft`](crate::command::Command::HoldDraft)). Nobody aimed them there. The button that sends is another
//! matter, as are those of a message that lies apart: a click on one is for that.
//!
//! The same words sent from another window can't be told from one's own, and end the doubt.
//!
//! # What it owns, derives, and keeps (C14)
//!
//! It owns the drafts, the messages that weren't sent, and how often each text was. Nothing outside it writes them. It is
//! handed the session's thread, where that is read, and the turns, which the state that holds it counts for all that it
//! asks.
//!
//! # Its interface (C15)
//!
//! - **Queries:** `Model::text`, `Model::returned`, `Model::apart`, what a session has of them, and `check_seen`,
//!   `check_act`, `check_again`, `check_anew`, `check_edit` and `check_put_back`, which alone say whether one can go now.
//! - **Commands:** `write`; `hold`; `take`, which a message goes with, and `note_sent`, which says how it can be recognised;
//!   `come_back`, for one that didn't arrive; `take_apart`, `edit`, `discard` and `put_back` for one that lies apart; `dismiss`, for
//!   what is told of a doubt elsewhere; `strand`, once a session is gone; and `go_along`, for what was written before a session was made.
//! - **Requests:** the time in which a person can have seen what came back, by `Model::waits` and `Model::seen`.
//! - **Events:** each operation that ends a doubt returns what the state that holds it has to do.

use std::time::Duration;

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::id::{ContextId, SessionId, SubagentId};

use crate::agents::AgentName;
use crate::command::{Address, Refusal};
use crate::kit::turns::Turns;
use crate::request::{Pace, Request, Trouble, Wait};

/// Where a text that a person writes goes.
pub(crate) type Draft = (Address, Option<SubagentId>);

/// How long after a message came back a person can have seen that it did. It is longer than a double click, which
/// systems let take half a second, with the time to look on top.
pub(crate) const SEEN: Duration = Duration::from_secs(1);

/// What became of what came back, for the state that holds it.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// The person goes on from there, so what was told of it holds no more.
    Forgotten(Draft),
    /// A message in doubt there did arrive.
    Arrived {
        /// Where it was written.
        to: Draft,
        /// Whether what is written there now is the person's own, made of its words, which weren't sent.
        is_changed: bool,
    },
    /// The session is gone, and what was written there is kept.
    Stranded(SessionId),
}

/// The time after a button took a message out of its place, or the focus fell to the draft from what had gone, in which a press
/// or a key can't be for what is there now.
#[derive(Debug, Clone, PartialEq)]
struct Hold {
    /// The turn of the wait for its end.
    turn: u64,
    /// What the draft held then. Once the person has changed that they mean to send it.
    draft: String,
    of: Held,
}

/// What a [`Hold`] is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    /// Whatever sends the draft, and the buttons of the messages that lie apart.
    All,
    /// The draft's own keys.
    Keys,
}

/// Names a message that wasn't sent, for as long as the client runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnsentId(u64);

/// A message that a person sent and that came back, or that they wrote in a session that is gone.
#[derive(Debug, Clone, PartialEq)]
pub struct Unsent {
    id: UnsentId,
    to: Draft,
    message: NewMessage,
    /// Why it did.
    trouble: Trouble,
    /// The most often that its agent can have been told the same words without it, where that is known.
    known: Option<usize>,
    /// Whether it lies beside the draft, and isn't in it.
    is_apart: bool,
    /// What the draft held when the person cleared it, while it is empty.
    cleared: Option<String>,
    /// While nobody can have seen it yet: the turn of the wait for [`SEEN`].
    unseen: Option<u64>,
    /// Whether the person has dismissed the notice of it.
    is_dismissed: bool,
    /// Whether its session is gone.
    is_homeless: bool,
    /// Whether the person has given it up, and can still put it back.
    is_discarded: bool,
    /// What the sub-agent that it was for is called, where the session is gone and that was known.
    name: Option<AgentName>,
}

impl Unsent {
    /// Its name.
    pub fn id(&self) -> UnsentId {
        self.id
    }

    /// What the person wrote.
    pub fn text(&self) -> &str {
        self.message.text()
    }

    /// Why it wasn't sent, or that it may have been.
    pub fn trouble(&self) -> &Trouble {
        &self.trouble
    }

    /// The sub-agent that it was for.
    pub fn agent(&self) -> Option<SubagentId> {
        self.to.1
    }

    /// Whom it was written to, where that can't be seen any more: a sub-agent, whose session is gone.
    pub fn addressee(&self) -> Option<String> {
        self.agent().filter(|_| self.is_homeless)?;
        Some(match &self.name {
            Some(name) => format!("the {}", name.within()),
            None => "a sub-agent".to_owned(),
        })
    }

    /// Whether its session is gone, so that it can only be sent as a new one.
    pub fn is_homeless(&self) -> bool {
        self.is_homeless
    }

    /// Whether the person has discarded it. It keeps its place, to be put back, until they send something or go elsewhere.
    pub fn is_discarded(&self) -> bool {
        self.is_discarded
    }

    /// The message as it goes again: it waits its turn, since what it was to interrupt is over.
    fn again(&self) -> Result<NewMessage, Refusal> {
        if self.unseen.is_some() {
            return Err(Refusal::CameBack);
        }
        NewMessage::new(self.text()).map_err(|_| Refusal::NotThere)
    }

    fn is_in_doubt(&self) -> bool {
        self.trouble.may_be_done()
    }

    fn is_in_draft(&self, to: Draft) -> bool {
        !self.is_apart && self.to == to
    }

    fn is_again(&self, from: Draft, message: &NewMessage) -> bool {
        self.is_in_doubt() && self.to == from && self.text() == message.text()
    }
}

/// The same words, sent from one draft. It is kept for as long as the client runs, since a message can show late. There
/// is one for each distinct text that a person sends from a draft, so what a person writes bounds them, and they are
/// walked only at a send and at a refusal.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    from: Draft,
    text: String,
    /// The most often that the agent can have been told them, or nothing where its turns hadn't all been read.
    most: Option<usize>,
}

/// The drafts, and what came back to them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Model {
    drafts: Vec<(Draft, String)>,
    /// In the order they came back.
    unsent: Vec<Unsent>,
    said: Vec<Said>,
    holds: Vec<Hold>,
}

/// What shows.
impl Model {
    /// What is written there.
    pub(crate) fn text(&self, to: Draft) -> &str {
        let found = self.drafts.iter().find(|(known, _)| *known == to);
        found.map_or("", |(_, text)| text.as_str())
    }

    /// Why a message that is in the draft again came back: of several that the person took into it, the last that its agent
    /// has or may have, so that nobody sends it twice unwarned, or the last. It is told for as long as the draft holds something that could be sent again.
    pub(crate) fn returned(&self, to: Draft) -> Option<&Trouble> {
        let found = self.last_returned(to)?;
        (!self.text(to).is_empty()).then_some(&found.trouble)
    }

    fn last_returned(&self, to: Draft) -> Option<&Unsent> {
        let mut here = self.unsent.iter().filter(|it| it.is_in_draft(to));
        let is_risky = |it: &&Unsent| it.is_in_doubt() || it.trouble == Trouble::Arrived;
        let mut risky = here.clone().filter(is_risky);
        risky.next_back().or(here.next_back())
    }

    /// The messages from there that weren't sent and lie apart, in the order they came back, which is that in which they
    /// were sent. Of a session that is gone those of every agent are there, since none of its sides shows any more.
    pub(crate) fn apart(&self, to: Draft) -> impl Iterator<Item = &Unsent> + Clone {
        let is_there = move |it: &&Unsent| match to.0 {
            Address::Session(_, session) if it.is_homeless => is_in(it.to, session),
            _ => it.to == to,
        };
        self.unsent.iter().filter(|it| it.is_apart).filter(is_there)
    }

    /// Whether anything is kept of a session that is gone, and whether a person is to be told of it who isn't there.
    pub(crate) fn has_homeless(&self, session: SessionId) -> bool {
        self.homeless(session).next().is_some()
    }

    /// See [`has_homeless`](Self::has_homeless).
    pub(crate) fn tells_of_homeless(&self, session: SessionId) -> bool {
        self.homeless(session)
            .any(|it| !it.is_dismissed && !it.is_discarded)
    }

    /// The context that a session was in that is gone, where anything is kept of it.
    pub(crate) fn home_of(&self, session: SessionId) -> Option<ContextId> {
        let first = self.homeless(session).next()?;
        Some(first.to.0.context())
    }

    fn homeless(&self, session: SessionId) -> impl Iterator<Item = &Unsent> {
        let unsent = self.unsent.iter();
        unsent.filter(move |it| it.is_homeless && is_in(it.to, session))
    }

    /// The doubt that a person is to be told of who isn't there: the last whose notice they haven't dismissed.
    pub(crate) fn doubt(&self, to: Draft) -> Option<&Trouble> {
        let is_written = !self.text(to).is_empty();
        let unsent = self.unsent.iter().filter(|it| it.to == to);
        let unsent = unsent.filter(|it| !it.is_homeless && !it.is_discarded);
        let mut doubts = unsent.filter(|it| it.is_in_doubt() && !it.is_dismissed);
        let last = doubts.rfind(|it| it.is_apart || is_written);
        last.map(|it| &it.trouble)
    }

    /// The contexts that have something written which wasn't sent.
    pub(crate) fn contexts(&self) -> impl Iterator<Item = ContextId> {
        self.written().map(|(to, _)| to.context())
    }

    /// Whether something is written in a session, to any agent, which wasn't sent.
    pub(crate) fn holds(&self, session: SessionId) -> bool {
        self.written().any(|to| is_in(*to, session))
    }

    /// Where something is written which wasn't sent. Blanks alone are nothing: they can't be sent, and [`strand`](Self::strand)
    /// keeps none.
    fn written(&self) -> impl Iterator<Item = &Draft> {
        let apart = self.unsent.iter().filter(|it| it.is_apart);
        let apart = apart.filter(|it| !it.is_discarded);
        let drafts = self.drafts.iter();
        let drafts = drafts.filter(|(_, text)| !NewMessage::is_blank(text));
        drafts.map(|(to, _)| to).chain(apart.map(|it| &it.to))
    }

    /// Whether a message of this session came back and is there still, and whether one of those is in doubt that a look at
    /// the session can end, which it can't once that is gone.
    pub(crate) fn has_returned(&self, session: SessionId) -> bool {
        self.unsent.iter().any(|it| is_in(it.to, session))
    }

    /// See [`has_returned`](Self::has_returned).
    pub(crate) fn is_in_doubt(&self, session: SessionId) -> bool {
        self.doubts(session)
            .any(|it| !it.is_homeless && !it.is_discarded)
    }

    fn doubts(&self, session: SessionId) -> impl Iterator<Item = &Unsent> {
        let unsent = self.unsent.iter();
        unsent.filter(move |it| is_in(it.to, session) && it.is_in_doubt())
    }
}

/// What a person writes and sends.
impl Model {
    /// Puts `text` in place of what is written there.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn write(&mut self, to: Draft, text: String) -> Option<Event> {
        let mut event = None;
        // A draft that was cleared may be filled again, by undoing that or by pasting, and then what came back there is
        // still what it was. Other words are another message.
        let held = Some(self.text(to)).filter(|held| !held.is_empty());
        let held = held.map(str::to_owned);
        let mut is_another = false;
        for returned in self.unsent.iter_mut().filter(|it| it.is_in_draft(to)) {
            if text.is_empty() {
                returned.cleared = held.clone().or(returned.cleared.take());
            } else if let Some(cleared) = returned.cleared.take() {
                is_another |= !text.starts_with(&cleared);
            }
        }
        if is_another {
            event = Some(self.forget(to));
        }
        self.set(to, text);
        event
    }

    /// Refuses to send words that have only just come back there, or that a press for something else would send.
    pub(crate) fn check_seen(&self, from: Draft, message: &NewMessage) -> Result<(), Refusal> {
        let mut back = self.unsent.iter().filter(|it| it.to == from);
        if back.any(|it| it.unseen.is_some() && !it.is_discarded && it.text() == message.text()) {
            return Err(Refusal::CameBack);
        }
        self.check_held(Held::All, message.text())
    }

    fn check_held(&self, of: Held, draft: &str) -> Result<(), Refusal> {
        let mut holds = self.holds.iter();
        let is_held = holds.any(|hold| hold.of == of && hold.draft == draft);
        (!is_held).then_some(()).ok_or(Refusal::JustMoved)
    }

    /// The message that lies apart and shows `here`, where a button of it can act: for a copy, or to discard it.
    pub(crate) fn check_act(&self, here: Draft, id: UnsentId) -> Result<&Unsent, Refusal> {
        let mut there = self.apart(here).filter(|it| !it.is_discarded);
        self.held(there.find(|it| it.id == id))
    }

    /// It, to go once more where it was to go.
    pub(crate) fn check_again(
        &self,
        here: Draft,
        id: UnsentId,
    ) -> Result<(Address, NewMessage), Refusal> {
        let unsent = self.check_edit(here, id)?;
        Ok((unsent.to.0, unsent.again()?.to(unsent.to.1)))
    }

    /// It, to go to the main agent of a new session, where its own is gone.
    pub(crate) fn check_anew(
        &self,
        here: Draft,
        id: UnsentId,
    ) -> Result<(Address, NewMessage), Refusal> {
        let unsent = self.check_act(here, id)?;
        if !unsent.is_homeless {
            return Err(Refusal::NotThere);
        }
        Ok((Address::New(unsent.to.0.context()), unsent.again()?))
    }

    /// It, to go into the draft, which there is while its session is.
    pub(crate) fn check_edit(&self, here: Draft, id: UnsentId) -> Result<&Unsent, Refusal> {
        let unsent = self.check_act(here, id)?;
        let is_at_home = !unsent.is_homeless;
        is_at_home.then_some(unsent).ok_or(Refusal::NotThere)
    }

    /// One that was discarded, to be put back.
    pub(crate) fn check_put_back(&self, here: Draft, id: UnsentId) -> Result<&Unsent, Refusal> {
        let mut discarded = self.apart(here).filter(|it| it.is_discarded);
        self.held(discarded.find(|it| it.id == id))
    }

    fn held<'a>(&self, unsent: Option<&'a Unsent>) -> Result<&'a Unsent, Refusal> {
        let unsent = unsent.ok_or(Refusal::NotThere)?;
        let is_held = self.holds.iter().any(|hold| hold.of == Held::All);
        (!is_held).then_some(unsent).ok_or(Refusal::JustMoved)
    }

    /// Takes the words of a message that goes out of its draft, and ends what is told of that, since the person goes on
    /// from there.
    pub(crate) fn take(&mut self, from: Draft, message: &NewMessage) -> Event {
        self.take_away(from, message.text());
        self.forget(from)
    }

    /// Notes a message that goes to a session, and says how often its agent can have been told its words before, by the
    /// session's `thread`.
    pub(crate) fn note_sent(
        &mut self,
        from: Draft,
        message: &NewMessage,
        thread: Option<&Thread>,
    ) -> Option<usize> {
        let before = self.most_said(from, message, thread);
        for unsent in self
            .unsent
            .iter_mut()
            .filter(|it| it.is_again(from, message))
        {
            unsent.known = unsent.known.map(|known| known + 1);
        }
        self.set_said(from, message.text(), before.map(|before| before + 1));
        before
    }

    /// What was written in the list goes along into the session that was made from there.
    pub(crate) fn go_along(&mut self, from: Draft, to: Draft) {
        let since = self.text(from).to_owned();
        self.set(from, String::new());
        self.set(to, since);
        let goes = |it: &&mut Unsent| it.is_in_draft(from) && it.cleared.is_none();
        for returned in self.unsent.iter_mut().filter(goes) {
            returned.to = to;
        }
    }

    /// Takes away a message that lies apart, since the person sends it. `beside` is the draft that shows from then on. No
    /// notice has to go with it: one is left only where the person isn't.
    pub(crate) fn take_apart(&mut self, id: UnsentId, beside: Draft, turns: &mut Turns) {
        self.unsent.retain(|it| it.id != id);
        self.hold(beside, Held::All, turns);
    }

    /// Has this send nothing of the draft for [`SEEN`], unless the person changes what is written there.
    pub(crate) fn hold(&mut self, draft: Draft, of: Held, turns: &mut Turns) {
        self.holds.push(Hold {
            turn: turns.take(),
            draft: self.text(draft).to_owned(),
            of,
        });
    }

    /// Whether the keys of the draft may send what is written there.
    pub(crate) fn check_keys(&self, draft: Draft) -> Result<(), Refusal> {
        self.check_held(Held::Keys, self.text(draft))
    }

    /// The person gives up a message that lies apart. It stays where it is, so that nothing else comes to stand there under a
    /// second press, and so that they can [put it back](Self::put_back).
    pub(crate) fn discard(&mut self, id: UnsentId) {
        if let Some(unsent) = self.unsent.iter_mut().find(|it| it.id == id) {
            unsent.is_discarded = true;
        }
    }

    /// The person takes that back. The button that sends it comes back under the press that did, so for [`SEEN`] it isn't
    /// sent.
    pub(crate) fn put_back(&mut self, id: UnsentId, turns: &mut Turns) {
        if let Some(unsent) = self.unsent.iter_mut().find(|it| it.id == id) {
            unsent.is_discarded = false;
            unsent.unseen = Some(turns.take());
        }
    }

    /// Forgets what was discarded, since the person goes on.
    pub(crate) fn forget_discarded(&mut self) {
        self.unsent.retain(|it| !it.is_discarded);
    }

    /// Puts a message that lies apart into the draft, before what is written there. It stays known for what came back, so
    /// that its doubt is told and ends there as it would have.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn edit(&mut self, id: UnsentId, turns: &mut Turns) -> Option<Event> {
        let unsent = self.unsent.iter().find(|it| it.id == id)?;
        let to = unsent.to;
        let text = match self.text(to) {
            "" => unsent.text().to_owned(),
            since => joined(unsent.text(), since),
        };
        let event = self.write(to, text);
        if let Some(unsent) = self.unsent.iter_mut().find(|it| it.id == id) {
            (unsent.is_apart, unsent.unseen) = (false, None);
        }
        self.hold(to, Held::All, turns);
        event
    }

    /// The person has dismissed the notice of the doubts there, or of what is kept of a session that is gone. It isn't to
    /// come back for the same ones.
    pub(crate) fn dismiss(&mut self, session: SessionId, agent: Option<SubagentId>) {
        let there = self.unsent.iter_mut();
        let mine = there.filter(|it| is_in(it.to, session));
        for unsent in mine.filter(|it| it.is_homeless || it.to.1 == agent) {
            unsent.is_dismissed = true;
        }
    }

    /// Puts a message back where it was written, or beside it where anything is there by now, with why it came back.
    /// `known` is what [`note_sent`](Self::note_sent) said of it.
    pub(crate) fn come_back(
        &mut self,
        to: Draft,
        message: NewMessage,
        (trouble, known): (Trouble, Option<usize>),
        turns: &mut Turns,
    ) {
        // What came back before and was cleared may be put back by an undo, so that draft is in use.
        let has_cleared = |it: &Unsent| it.is_in_draft(to) && it.cleared.is_some();
        let is_apart = !self.text(to).is_empty() || self.unsent.iter().any(has_cleared);
        if !is_apart {
            self.set(to, message.text().to_owned());
            self.unsent.retain(|it| !it.is_in_draft(to));
        }
        if matches!(to.0, Address::Session(..)) && !trouble.may_be_done() {
            // It is known not to have arrived. Nothing else is sent to a session while one is on its way, so no later one
            // was counted, and those before it were counted for it.
            self.set_said(to, message.text(), known);
            for unsent in self
                .unsent
                .iter_mut()
                .filter(|it| it.is_again(to, &message))
            {
                unsent.known = unsent.known.map(|known| known.saturating_sub(1));
            }
        }
        let turn = turns.take();
        self.unsent.push(Unsent {
            id: UnsentId(turn),
            to,
            message,
            trouble,
            known,
            is_apart,
            cleared: None,
            unseen: Some(turn),
            is_dismissed: false,
            is_homeless: false,
            is_discarded: false,
            name: None,
        });
    }
}

/// What is heard, and time.
impl Model {
    /// The waits for the time in which a person can have seen what came back, or what moved.
    pub(crate) fn waits(&self) -> impl Iterator<Item = Wait> {
        let unseen = self.unsent.iter().filter_map(|it| it.unseen);
        let held = self.holds.iter().map(|hold| hold.turn);
        unseen.chain(held).map(|turn| Wait {
            turn,
            request: Request::Pause(SEEN),
            pace: Pace::Now,
        })
    }

    /// That time has gone by.
    pub(crate) fn seen(&mut self, turn: u64) {
        for unsent in &mut self.unsent {
            unsent.unseen.take_if(|own| *own == turn);
        }
        self.holds.retain(|hold| hold.turn != turn);
    }

    /// The session is gone. What was written there is kept as messages that weren't sent, each with why it came back or
    /// may have arrived, where it did. `names` are its sub-agents', where those are known.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn strand(
        &mut self,
        session: SessionId,
        names: &[(SubagentId, AgentName)],
        turns: &mut Turns,
    ) -> Vec<Event> {
        let name = |agent: Option<SubagentId>| {
            let mut names = names.iter().filter(|(known, _)| Some(*known) == agent);
            names.next().map(|(_, name)| name.clone())
        };
        let mut events = Vec::new();
        let written = self
            .drafts
            .extract_if(.., |(to, _)| is_in(*to, session))
            .collect::<Vec<_>>();
        let apart = self.unsent.iter_mut().filter(|it| is_in(it.to, session));
        for unsent in apart.filter(|it| it.is_apart && !it.is_homeless) {
            unsent.is_homeless = true;
            unsent.name = name(unsent.to.1);
            events.push(Event::Forgotten(unsent.to));
        }
        for (to, text) in written {
            let came_back = self.last_returned(to);
            // As it came back and moved, so it is still to be seen.
            let as_it_came = came_back.filter(|it| it.text() == text);
            let unseen = as_it_came.and_then(|it| it.unseen);
            let came_back = came_back.map(|it| it.trouble.clone());
            // Blanks alone are nothing to send.
            if let Ok(message) = NewMessage::new(text) {
                self.unsent.push(Unsent {
                    id: UnsentId(turns.take()),
                    to,
                    message: message.to(to.1),
                    trouble: came_back.unwrap_or(Trouble::NoSession),
                    known: None,
                    is_apart: true,
                    cleared: None,
                    unseen,
                    is_dismissed: false,
                    is_homeless: true,
                    is_discarded: false,
                    name: name(to.1),
                });
            }
            events.push(Event::Forgotten(to));
        }
        self.unsent
            .retain(|it| it.is_apart || !is_in(it.to, session));
        if !events.is_empty() && self.tells_of_homeless(session) {
            events.push(Event::Stranded(session));
        }
        events
    }

    /// Takes the messages in doubt that a session's `thread` shows to have arrived away again. One that was discarded is asked
    /// about once it is put back.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn settle(&mut self, session: SessionId, thread: &Thread) -> Vec<Event> {
        // It is there after all, as when what stood before the service had said that it wasn't.
        for unsent in self.unsent.iter_mut().filter(|it| is_in(it.to, session)) {
            unsent.is_homeless = false;
        }
        let mut events = self.give_back(session);
        let has_arrived = |it: &&Unsent| {
            let now = thread.told(&it.message).sure;
            !it.is_discarded && it.known.is_some_and(|known| now > known)
        };
        let arrived = self.doubts(session).filter(has_arrived);
        let arrived: Vec<UnsentId> = arrived.map(|it| it.id).collect();
        events.extend(arrived.into_iter().filter_map(|id| self.arrived(id)));
        events
    }

    /// What was only written in a session that is there after all is what is being written there, unless the person is
    /// writing something else by now: then it lies beside that, as a message that comes back does. Where they have just put
    /// it back it isn't sent by a press that was meant for that.
    fn give_back(&mut self, session: SessionId) -> Vec<Event> {
        let is_draft = |it: &mut Unsent| {
            is_in(it.to, session) && it.trouble == Trouble::NoSession && !it.is_discarded
        };
        let written: Vec<_> = self.unsent.extract_if(.., is_draft).collect();
        let mut events = Vec::new();
        for mut unsent in written {
            if self.text(unsent.to).is_empty() {
                let text = unsent.text().to_owned();
                self.set(unsent.to, text.clone());
                if let Some(turn) = unsent.unseen {
                    self.holds.push(Hold {
                        turn,
                        draft: text,
                        of: Held::All,
                    });
                }
            } else {
                unsent.trouble = Trouble::OnlyWritten;
                let to = unsent.to;
                let order = self.unsent.partition_point(|it| it.id.0 < unsent.id.0);
                self.unsent.insert(order, unsent);
                events.push(Event::Forgotten(to));
                continue;
            }
            events.push(Event::Forgotten(unsent.to));
        }
        events
    }

    fn arrived(&mut self, id: UnsentId) -> Option<Event> {
        let place = self.unsent.iter().position(|it| it.id == id)?;
        let mut unsent = self.unsent.remove(place);
        let to = unsent.to;
        let mut is_changed = false;
        if !unsent.is_apart && !self.take_away(to, unsent.message.text()) {
            // One that was cleared holds nothing to say it of, until an undo puts it back.
            is_changed = !self.text(to).is_empty();
            unsent.trouble = Trouble::Arrived;
            self.unsent.insert(place, unsent);
        }
        Some(Event::Arrived { to, is_changed })
    }
}

impl Model {
    /// Ends what is told of what the draft holds. What lies apart stays.
    fn forget(&mut self, to: Draft) -> Event {
        self.unsent.retain(|it| !it.is_in_draft(to));
        Event::Forgotten(to)
    }

    fn most_said(
        &self,
        from: Draft,
        message: &NewMessage,
        thread: Option<&Thread>,
    ) -> Option<usize> {
        let mut said = self.said.iter();
        let said = said.find(|it| it.from == from && it.text == message.text());
        let sent = said.map_or(Some(0), |it| it.most)?;
        let told = thread?.told(message);
        told.is_all.then(|| sent.max(told.sure + told.unclear))
    }

    fn set_said(&mut self, from: Draft, text: &str, most: Option<usize>) {
        self.said.retain(|it| it.from != from || it.text != text);
        let text = text.to_owned();
        self.said.push(Said { from, text, most });
    }

    fn set(&mut self, to: Draft, text: String) {
        self.drafts.retain(|(known, _)| *known != to);
        if !text.is_empty() {
            self.drafts.push((to, text));
        }
    }

    /// Takes a text out of the draft that starts with it, and says whether it did. One that was changed since is
    /// what the person wrote, and stays.
    fn take_away(&mut self, to: Draft, text: &str) -> bool {
        let draft = self.text(to);
        let rest = if draft == text {
            Some("")
        } else {
            draft.strip_prefix(&joined(text, ""))
        };
        let rest = rest.map(str::to_owned);
        let is_there = rest.is_some();
        if let Some(rest) = rest {
            self.set(to, rest);
        }
        is_there
    }
}

fn is_in((address, _): Draft, session: SessionId) -> bool {
    matches!(address, Address::Session(_, id) if id == session)
}

fn joined(first: &str, then: &str) -> String {
    format!("{first}\n\n{then}")
}
