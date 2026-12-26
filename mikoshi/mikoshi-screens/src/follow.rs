//! Brings a transcript to the conversation the state shows, changing only what has changed.
//!
//! The state owns what is said, and the transcript how a message changes ([`Transcript::set`]). This says which message
//! each part of the session is: the turns the service keeps, then what arrives, and a message on its way.

use crate::entry::{Entry, Stands};
use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::chat::thread::{Lane, Thread, Waiting};
use mikoshi_domain::chat::turn::{Author, Call, Part};
use mikoshi_domain::content::Text;
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::id::{ContextId, ItemId, MessageId, SubagentId};
use mikoshi_state::chat::{Chat, Standing};
use mikoshi_state::command::Address;
use mikoshi_state::location::Location;
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::Transcript;
use native_markdown::{Citations, Cited, Document, Speaker};
use serde::Deserialize;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// How far the transcript shows the side of a session that its place has. Another session, or side, is another place's.
pub(crate) struct Shown {
    /// Which text of the session it is ([`Chat::edition`]). While that stays, text only grows.
    edition: (u64, u64),
    /// How many turns there were, and how many messages they are.
    turns: usize,
    kept: usize,
    /// Where the handles lead that the turns cite.
    citations: Citations,
    /// The names of items that the turns' own calls gave.
    names: HashMap<ItemId, String>,
    /// How each of the messages after those was shown, and how long its text was: all that can change of one while the
    /// edition stays.
    tail: Vec<(u64, Stands, usize)>,
    /// Whether a person's message was on its way.
    is_sending: bool,
    /// What nothing is cited by.
    none: Citations,
}

/// What names a message, wherever it comes to stand: its turn, what it is there, and which of those alike it is.
#[derive(Default)]
struct Keys(HashMap<u64, u32>);

impl Keys {
    fn next(&mut self, own: impl Hash) -> u64 {
        let hash = |it: &dyn Fn(&mut DefaultHasher)| {
            let mut hasher = DefaultHasher::new();
            it(&mut hasher);
            hasher.finish()
        };
        let own = hash(&|hasher| own.hash(hasher));
        let count = self.0.entry(own).or_default();
        *count += 1;
        hash(&|hasher| (own, *count).hash(hasher))
    }

    /// The key of a part of the turn with this number. It is the same while the part arrives and once it is kept, and
    /// whatever comes or goes before it that is of another kind.
    fn part(&mut self, turn: u32, part: &Part) -> u64 {
        match part {
            Part::Said {
                by: Author::Person, ..
            } => self.person(turn),
            Part::Said { .. } => self.next((turn, "said")),
            Part::Called(call) => self.next((turn, "call", call.id.as_str())),
            Part::Returned { call, .. } => self.next((turn, "output", call.as_str())),
            Part::Thought(_) => self.next((turn, "thought")),
            Part::Reported(_) => self.next((turn, "report")),
            Part::Unknown(_) => self.next((turn, "else")),
        }
    }

    fn person(&mut self, turn: u32) -> u64 {
        self.next((turn, "person"))
    }
}

/// What comes after the turns the service keeps.
enum Later<'a> {
    /// A part that arrives, and which of them it is.
    Part(usize, &'a Part),
    Waits(&'a Waiting),
    Sent(&'a NewMessage),
}

impl Later<'_> {
    /// How long its text is.
    fn length(&self) -> usize {
        match self {
            Self::Part(_, Part::Said { text, .. } | Part::Thought(text)) => text.len(),
            Self::Waits(it) => it.message.text.len(),
            Self::Sent(message) => message.text().len(),
            // The rest comes whole.
            Self::Part(..) => 0,
        }
    }
}

/// Brings the transcript to what the state has. A message that says the same costs nothing, so an answer that streams
/// costs what is new of it, and a person keeps their place, what they have selected, and what they opened.
pub(crate) fn follow<I: Clone + PartialEq + Hash>(
    state: &State,
    shown: &mut Option<Shown>,
    transcript: &mut Transcript<I>,
) {
    let View::Session(view) = state.view() else {
        return;
    };
    let chat = state.shown_chat();
    let Some((chat, thread, edition)) =
        chat.and_then(|chat| Some((chat, chat.thread().shown()?, chat.edition()?)))
    else {
        // The state let it go, as refused or gone: nor does it show on.
        if chat.is_some_and(|it| it.thread().error().is_some()) && shown.take().is_some() {
            transcript.arrange(0, &[]);
        }
        return;
    };
    let lane = thread.lane(view.agent);
    let is_new = shown.is_none();
    let shown = shown.get_or_insert_with(|| Shown {
        edition,
        turns: 0,
        kept: 0,
        citations: Citations::default(),
        names: HashMap::new(),
        tail: Vec::new(),
        is_sending: false,
        none: Citations::default(),
    });
    let turns = lane.map_or(&[][..], Lane::turns);
    // The turns that were there before, where nothing but growth happened.
    let known = if shown.edition == edition && shown.turns <= turns.len() {
        shown.turns
    } else {
        0
    };
    let start = if known == 0 { 0 } else { shown.kept };
    let mut keys = Keys::default();
    let mut names = Vec::new();
    for (index, turn) in turns.iter().enumerate().skip(known) {
        match turn {
            Ok(turn) => names.extend(turn.parts.iter().map(|part| match part {
                Ok(part) => keys.part(turn.seq, part),
                Err(_) => keys.next((turn.seq, "unreadable")),
            })),
            Err(_) => names.push(keys.next(("unreadable", index))),
        }
    }
    let kept = start + names.len();
    let later = later(state, chat, thread, lane, view.agent);
    let turn = lane.map_or(1, Lane::next_seq);
    names.extend(later.iter().map(|it| match it {
        Later::Part(_, part) => keys.part(turn, part),
        Later::Waits(it) => keys.next(("waits", it.message.id)),
        // It stays the same once the answer has taken it.
        Later::Sent(_) => keys.person(turn),
    }));
    transcript.arrange(start, &names);
    if let Some(lane) = lane
        && (shown.edition, shown.turns) != (edition, turns.len())
    {
        shown.keep(state, (chat, view.agent), (lane, known), transcript);
        (shown.edition, shown.turns, shown.kept) = (edition, turns.len(), kept);
    }
    let is_answering = state.standing(view.session) == Standing::Answering;
    shown.end(
        state,
        (&later, &names[kept - start..]),
        (lane, is_answering),
        transcript,
    );
    let is_sending = matches!(later.last(), Some(Later::Sent(_)));
    if is_sending && !shown.is_sending && !is_new {
        // Who sends something reads on from there.
        transcript.follow();
    }
    shown.is_sending = is_sending;
}

/// Shows the text in an item as the one message there is, read as what it is, unless it is the one that was `read` last.
/// What it cites leads nowhere, and what can be followed of its links is the transcript's to say.
pub(crate) fn read<I: Clone + PartialEq + Hash>(
    text: &Text,
    read: &mut Option<Arc<Document>>,
    transcript: &mut Transcript<I>,
) {
    let document = &text.document;
    if read.as_ref().is_some_and(|it| Arc::ptr_eq(it, document)) {
        return;
    }
    if transcript.conversation().messages().is_empty() {
        transcript.add(Speaker::Nobody);
    }
    transcript.show_document(0, document.clone());
    *read = Some(document.clone());
}

/// What comes after the turns: what arrives, then what is on its way. A message that waits again, since the answer that took
/// it was cut off, stands over the words that answered it for as long as they show; the others that wait are
/// [`queued`]'s.
fn later<'a>(
    state: &'a State,
    chat: &Chat,
    thread: &'a Thread,
    lane: Option<&'a Lane>,
    agent: Option<SubagentId>,
) -> Vec<Later<'a>> {
    let mut asked = lane.map_or(&[][..], Lane::asked).iter().peekable();
    let waits = |id| {
        let mut waiting = thread.queued().iter().flatten();
        waiting.find(|it| it.message.id == id).map(Later::Waits)
    };
    let mut later = Vec::new();
    for (index, part) in lane.map_or(&[][..], Lane::arriving).iter().enumerate() {
        while let Some((_, id)) = asked.next_if(|(place, _)| *place <= index) {
            later.extend(waits(*id));
        }
        later.push(Later::Part(index, part));
    }
    later.extend(asked.filter_map(|(_, id)| waits(*id)));
    let sent = sent(state, chat).filter(|message| message.agent() == agent);
    // One that will wait is shown where it does.
    let sent = sent.filter(|_| state.standing(chat.id()) != Standing::Answering);
    later.extend(sent.map(Later::Sent));
    later
}

fn sent<'a>(state: &'a State, chat: &Chat) -> Option<&'a NewMessage> {
    state.sent_to(Address::Session(chat.context(), chat.id()))
}

/// A message that waits for the answer under way, of those that stand over the one to send.
pub(crate) enum Queued<'a> {
    /// One that the service has.
    Waits(&'a Waiting),
    /// One of those that can't be read.
    Unreadable(&'a Unreadable<MessageId>),
    /// The one on its way there.
    Sent(&'a NewMessage),
}

/// The messages in the queue of the session that shows, whichever agent they are for, but for those that a cut-off answer
/// gave back: these stand in the conversation, over what there is of their answer.
pub(crate) fn queued(state: &State) -> Vec<Queued<'_>> {
    let (View::Session(view), Some(chat)) = (state.view(), state.shown_chat()) else {
        return Vec::new();
    };
    let Some(thread) = chat.thread().shown() else {
        return Vec::new();
    };
    let asked = thread.lane(view.agent).map_or(&[][..], Lane::asked);
    let is_asked = |id| asked.iter().any(|(_, own)| *own == id);
    let waits = thread.queued().iter().filter_map(|it| match it {
        Ok(it) => (!is_asked(it.message.id)).then_some(Queued::Waits(it)),
        Err(unreadable) => Some(Queued::Unreadable(unreadable)),
    });
    let is_answering = state.standing(chat.id()) == Standing::Answering;
    let sent = sent(state, chat).filter(|_| is_answering);
    waits.chain(sent.map(Queued::Sent)).collect()
}

/// Makes the message of this number say this.
fn put<I: Clone + PartialEq + Hash>(
    transcript: &mut Transcript<I>,
    at: usize,
    entry: &Entry<'_>,
    citations: &Citations,
) {
    entry.show(citations, |content| transcript.set(at, content));
}

/// What is told of a cited item whose name isn't known here.
const CITED: &str = "Opens the cited item";

/// The items that a call's output names: the one that was read, or those that were listed.
fn named(output: &str) -> Vec<(ItemId, String)> {
    #[derive(Deserialize)]
    struct Named {
        id: ItemId,
        name: String,
    }
    #[derive(Deserialize)]
    struct Output {
        item: Option<Named>,
        #[serde(default)]
        items: Vec<Named>,
    }
    let Ok(output) = serde_json::from_str::<Output>(output) else {
        return Vec::new();
    };
    let all = output.item.into_iter().chain(output.items);
    all.map(|it| (it.id, it.name)).collect()
}

/// Where each handle leads that the turns cite: to the first item it stands for, by its name where the turns gave it, under
/// the context that the agent works over.
fn cited(context: ContextId, lane: &Lane, names: &HashMap<ItemId, String>) -> Citations {
    let all = lane.citations().into_iter();
    let known = all.filter_map(|it| {
        let item = it.occurrences.first()?.item;
        let place = Location::Item { context, item };
        let cited = Cited {
            target: place.to_string().into(),
            about: Some(names.get(&item).map_or(CITED, String::as_str).into()),
        };
        Some((it.handle.clone(), cited))
    });
    known.collect()
}

/// How a part of the turn under way stands, where `is_last` says whether it is the last of the agent's.
fn stands(part: &Part, is_last: bool, is_cut: bool, is_answering: bool) -> Stands {
    let comes_whole = matches!(part, Part::Returned { .. });
    if !is_last {
        Stands::Whole
    } else if is_cut {
        Stands::Cut
    } else if is_answering && !comes_whole {
        Stands::Arriving
    } else {
        Stands::Whole
    }
}

/// Whether a part is the agent's own, and not a message it took or a report it was given.
fn is_its_own(part: &Part) -> bool {
    !matches!(
        part,
        Part::Reported(_)
            | Part::Said {
                by: Author::Person,
                ..
            }
    )
}

impl Shown {
    /// Where the handles lead in a part. Those of a sub-agent's answer are of its own side, and would lead astray by these.
    fn cited_by(&self, part: Option<&Part>) -> &Citations {
        match part {
            Some(Part::Reported(_)) => &self.none,
            _ => &self.citations,
        }
    }

    /// Takes in the turns the service keeps, those `known` before for what they cite alone.
    fn keep<I: Clone + PartialEq + Hash>(
        &mut self,
        state: &State,
        (chat, agent): (&Chat, Option<SubagentId>),
        (lane, known): (&Lane, usize),
        transcript: &mut Transcript<I>,
    ) {
        if known == 0 {
            self.names.clear();
        }
        for turn in lane.turns().iter().skip(known).flatten() {
            for part in turn.parts.iter().flatten() {
                if let Part::Returned { output, .. } = part {
                    self.names.extend(named(output));
                }
            }
        }
        let citations = cited(chat.works_over(agent), lane, &self.names);
        let is_cited_anew = std::mem::replace(&mut self.citations, citations) != self.citations;
        let mut calls: Vec<&Call> = Vec::new();
        let mut at = 0;
        for (index, turn) in lane.turns().iter().enumerate() {
            let parts = match turn {
                Ok(turn) => &turn.parts,
                Err(unreadable) => {
                    if index >= known {
                        let entry = Entry::unreadable(unreadable.to_string());
                        put(transcript, at, &entry, &self.citations);
                    }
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
                        Ok(part) => {
                            let name_of = |id: &_| {
                                let own = calls.iter().rev().find(|call| call.id == *id);
                                own.map(|call| call.name.as_str())
                            };
                            Entry::of(part, Stands::Whole, name_of, |it| state.agent_named(it))
                        }
                        Err(unreadable) => Entry::unreadable(unreadable.to_string()),
                    };
                    put(transcript, at, &entry, self.cited_by(part.as_ref().ok()));
                }
                at += 1;
            }
        }
        // What follows may be of another edition, and cites by these too.
        self.tail.clear();
    }

    /// Takes in what comes after the turns, by its keys.
    fn end<I: Clone + PartialEq + Hash>(
        &mut self,
        state: &State,
        (later, keys): (&[Later<'_>], &[u64]),
        (lane, is_answering): (Option<&Lane>, bool),
        transcript: &mut Transcript<I>,
    ) {
        let arriving = lane.map_or(&[][..], Lane::arriving);
        let last = arriving.iter().rposition(is_its_own);
        let is_cut = lane.is_some_and(Lane::is_cut);
        // While an answer streams, what a person sent since isn't the end of what arrives.
        let is_open = last.is_some_and(|last| last + 1 == arriving.len());
        let name_of = |id: &_| {
            let turns = lane.into_iter().flat_map(Lane::turns).flatten();
            let kept = turns.flat_map(|turn| &turn.parts).flatten();
            // From the end, for a call is seldom far from what it gave.
            kept.chain(arriving).rev().find_map(|part| match part {
                Part::Called(call) if call.id == *id => Some(call.name.as_str()),
                _ => None,
            })
        };
        for (index, (it, key)) in later.iter().zip(keys).enumerate() {
            let how = match it {
                Later::Part(place, part) => {
                    stands(part, Some(*place) == last, is_cut, is_answering && is_open)
                }
                Later::Waits(it) if it.message.interrupts => Stands::Interrupts,
                Later::Waits(_) => Stands::Queued,
                Later::Sent(_) => Stands::Sending,
            };
            let now = (*key, how, it.length());
            // Another message can be sent under the same key, where the one before was refused.
            if self.tail.get(index) == Some(&now) && how != Stands::Sending {
                continue;
            }
            let entry = match it {
                Later::Part(_, part) => Entry::of(part, how, name_of, |it| state.agent_named(it)),
                Later::Waits(it) => Entry::person(&it.message.text, how),
                Later::Sent(message) => Entry::person(message.text(), how),
            };
            let part = match it {
                Later::Part(_, part) => Some(*part),
                Later::Waits(_) | Later::Sent(_) => None,
            };
            let citations = self.cited_by(part);
            put(transcript, self.kept + index, &entry, citations);
            match self.tail.get_mut(index) {
                Some(was) => *was = now,
                None => self.tail.push(now),
            }
        }
        self.tail.truncate(later.len());
    }
}

#[cfg(test)]
mod tests {
    use super::{Text, read};
    use crate::screen::Id;
    use mikoshi_domain::content::Part;
    use mikoshi_domain::content::kind::Kind;
    use native_components::{Names, Transcript};

    fn text(letters: &str) -> Text {
        Text::read(Kind::Text, letters.to_owned(), Part::Whole, None, || true).unwrap()
    }

    /// Each frame asks for the text that shows, and 30 MB take 4 ms to compare.
    #[test]
    fn a_text_is_taken_over_once_and_another_in_its_place() {
        let names = Names {
            whole: Id::Said(0),
            link: Id::Link,
            fold: Id::Fold,
            touch: Id::Grip,
            read: |_| None,
        };
        let mut transcript = Transcript::document("test", names, "Content".to_owned());
        let (mut last, one) = (None, text("one"));
        read(&one, &mut last, &mut transcript);
        let shown = |it: &Transcript<Id>| {
            let ends = it.conversation().ends();
            ends.map(|ends| it.conversation().copy(ends))
        };
        assert_eq!(shown(&transcript).as_deref(), Some("one"));
        transcript.push(0, " more");
        read(&one, &mut last, &mut transcript);
        assert_eq!(shown(&transcript).as_deref(), Some("one more"), "not anew");
        read(&text("two"), &mut last, &mut transcript);
        assert_eq!(shown(&transcript).as_deref(), Some("two"));
    }
}
