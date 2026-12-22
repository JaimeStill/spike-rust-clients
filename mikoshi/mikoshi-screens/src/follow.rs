//! Brings a transcript to the conversation the state shows, changing only what has changed.
//!
//! The state owns what is said, and the transcript how a message changes ([`Transcript::set`]). This says which message
//! each part of the session is: the turns the service keeps, then what arrives, a message on its way, and those that
//! wait.

use crate::entry::{Entry, Stands};
use mikoshi_domain::chat::thread::{Lane, Thread};
use mikoshi_domain::chat::turn::{Call, Part};
use mikoshi_domain::id::{SessionId, SubagentId};
use mikoshi_state::chat::{Chat, Standing};
use mikoshi_state::command::Address;
use mikoshi_state::location::Location;
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::Transcript;
use native_markdown::{Citations, Speaker, Title};
use std::hash::Hash;

/// What the transcript shows: whose side of which session, and how far.
pub(crate) struct Shown {
    of: (SessionId, Option<SubagentId>),
    /// The number that the state gives a thread whenever its text does something else than grow.
    edition: u64,
    /// How many turns there were, and how many messages they are.
    turns: usize,
    kept: usize,
    /// Where the handles lead that the turns cite.
    citations: Citations,
    /// The messages after those: the title of each, and its text as the state has it.
    tail: Vec<(Title, String)>,
    /// Whether a person's message was on its way.
    is_sending: bool,
}

/// Brings the transcript to what the state has. A message that says the same costs nothing, so an answer that streams
/// costs what is new of it, and a person keeps their place, what they have selected, and what they opened.
pub(crate) fn follow<I: Clone + PartialEq + Hash>(
    state: &State,
    shown: &mut Option<Shown>,
    transcript: &mut Transcript<I>,
    empty: impl FnOnce() -> Transcript<I>,
) {
    let View::Session(view) = state.view() else {
        return;
    };
    let of = (view.session, view.agent);
    // One that isn't read yet shows nothing, rather than what another says.
    if shown.as_ref().is_some_and(|shown| shown.of != of) {
        *transcript = empty();
        *shown = None;
    }
    let Some((chat, thread)) = state
        .shown_chat()
        .and_then(|chat| Some((chat, chat.thread().shown()?)))
    else {
        return;
    };
    let lane = thread.lane(view.agent);
    let is_new = shown.is_none();
    let shown = shown.get_or_insert_with(|| Shown {
        of,
        edition: thread.edition(),
        turns: 0,
        kept: 0,
        citations: Citations::default(),
        tail: Vec::new(),
        is_sending: false,
    });
    if let Some(lane) = lane {
        shown.keep(chat, thread, lane, transcript);
    }
    let is_sending = shown.end(state, chat, thread, lane, transcript);
    if is_sending && !shown.is_sending && !is_new {
        // Who sends something reads on from there.
        transcript.follow();
    }
    shown.is_sending = is_sending;
}

/// Makes the message of this number say this, whether it is there or not.
fn put<I: Clone + PartialEq + Hash>(
    transcript: &mut Transcript<I>,
    at: usize,
    entry: &Entry<'_>,
    citations: &Citations,
) {
    if at == transcript.conversation().messages().len() {
        transcript.add(Speaker::Answer);
    }
    entry.show(citations, |content| transcript.set(at, content));
}

/// Where each handle leads that the turns cite: to the first item it stands for.
fn cited(chat: &Chat, lane: &Lane) -> Citations {
    let all = lane.citations().into_iter();
    let known = all.filter_map(|it| {
        let item = Location::Item {
            context: chat.context(),
            item: it.occurrences.first()?.item,
        };
        Some((it.handle.clone(), item.to_string()))
    });
    known.collect()
}

impl Shown {
    /// Takes in the turns the service keeps, where there are others than before.
    fn keep<I: Clone + PartialEq + Hash>(
        &mut self,
        chat: &Chat,
        thread: &Thread,
        lane: &Lane,
        transcript: &mut Transcript<I>,
    ) {
        let grows = self.edition == thread.edition() && self.turns <= lane.turns().len();
        if grows && self.turns == lane.turns().len() {
            return;
        }
        let known = if grows { self.turns } else { 0 };
        let citations = cited(chat, lane);
        let is_cited_anew = std::mem::replace(&mut self.citations, citations) != self.citations;
        let mut calls: Vec<&Call> = Vec::new();
        let mut at = 0;
        for (index, turn) in lane.turns().iter().enumerate() {
            let parts = match turn {
                Ok(turn) => &turn.parts,
                Err(unreadable) => {
                    let entry = Entry::unreadable(unreadable.to_string());
                    put(transcript, at, &entry, &self.citations);
                    at += 1;
                    continue;
                }
            };
            for part in parts {
                if let Ok(Part::Called(call)) = part {
                    calls.push(call);
                }
                // What was there before says what it did, but for what it cites.
                let is_said = matches!(part, Ok(Part::Said { .. }));
                if index >= known || is_cited_anew && is_said {
                    let entry = match part {
                        Ok(part) => Entry::of(part, Stands::Whole, |id| {
                            let own = calls.iter().rev().find(|call| call.id == *id);
                            own.map(|call| call.name.as_str())
                        }),
                        Err(unreadable) => Entry::unreadable(unreadable.to_string()),
                    };
                    put(transcript, at, &entry, &self.citations);
                }
                at += 1;
            }
        }
        self.edition = thread.edition();
        self.turns = lane.turns().len();
        self.kept = at;
        // Each was of a message that may be a turn's now.
        self.tail.clear();
    }

    /// Takes in what comes after the turns. Returns whether a message of the person's is on its way.
    fn end<I: Clone + PartialEq + Hash>(
        &mut self,
        state: &State,
        chat: &Chat,
        thread: &Thread,
        lane: Option<&Lane>,
        transcript: &mut Transcript<I>,
    ) -> bool {
        let (session, agent) = self.of;
        let arriving = lane.map_or(&[][..], Lane::arriving);
        let last = arriving.len().checked_sub(1);
        let is_answering = state.standing(session) == Standing::Answering;
        let stands = |index: usize, part: &Part| {
            let is_its_own = !matches!(
                part,
                Part::Returned { .. }
                    | Part::Reported(_)
                    | Part::Said {
                        by: mikoshi_domain::chat::turn::Author::Person,
                        ..
                    }
            );
            if Some(index) != last || !is_its_own {
                Stands::Whole
            } else if lane.is_some_and(Lane::is_cut) {
                Stands::Cut
            } else if is_answering {
                Stands::Arriving
            } else {
                Stands::Whole
            }
        };
        let name_of = |id: &_| {
            let turns = lane.into_iter().flat_map(Lane::turns).flatten();
            let kept = turns.flat_map(|turn| &turn.parts).flatten();
            // From the end, for a call is seldom far from what it gave.
            kept.chain(arriving).rev().find_map(|part| match part {
                Part::Called(call) if call.id == *id => Some(call.name.as_str()),
                _ => None,
            })
        };
        let sent = state.sent_to(Address::Session(chat.context(), session));
        let sent = sent.filter(|message| message.agent() == agent);
        let queued = thread.queued().iter().flatten();
        let queued = queued.filter(|it| it.to == agent);
        let entries = arriving
            .iter()
            .enumerate()
            .map(|(index, part)| Entry::of(part, stands(index, part), name_of));
        let entries = entries
            .chain(queued.map(|it| Entry::person(&it.message.text, Stands::Queued)))
            .chain(sent.map(|message| Entry::person(message.text(), Stands::Sending)));
        let mut count = 0;
        for (index, entry) in entries.enumerate() {
            count = index + 1;
            let was = self.tail.get(index);
            if was.is_some_and(|(title, text)| *title == entry.title && *text == entry.text) {
                continue;
            }
            put(transcript, self.kept + index, &entry, &self.citations);
            match self.tail.get_mut(index) {
                Some((title, text)) => {
                    *title = entry.title;
                    entry.text.as_ref().clone_into(text);
                }
                None => self.tail.push((entry.title, entry.text.into_owned())),
            }
        }
        self.tail.truncate(count);
        transcript.truncate(self.kept + count);
        sent.is_some()
    }
}
