//! Brings a transcript to the conversation the state shows, adding only what has grown.

use mikoshi_domain::chat::turn::{Author, Part};
use mikoshi_domain::id::{SessionId, SubagentId};
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::Transcript;
use native_markdown::Speaker;

/// What the transcript shows: whose side of which session, and each message in it.
pub(crate) struct Shown {
    of: (SessionId, Option<SubagentId>),
    /// The number that the state gives a thread whenever its text does something else than grow.
    edition: u64,
    messages: Vec<(Speaker, String)>,
}

/// Brings the transcript to what the state has. What has grown is added to, so that an answer that streams costs
/// only what is new of it, and a person keeps their place and what they have selected.
pub(crate) fn follow<I: Clone + PartialEq + std::hash::Hash>(
    state: &State,
    shown: &mut Option<Shown>,
    transcript: &mut Transcript<I>,
    empty: impl FnOnce() -> Transcript<I>,
) {
    let View::Session(view) = state.view() else {
        return;
    };
    let chat = state.shown_chat();
    let Some(thread) = chat.and_then(|chat| chat.thread().shown()) else {
        return;
    };
    let of = (view.session, view.agent);
    let edition = thread.edition();
    let lane = thread.lane(view.agent);
    let parts = lane.into_iter().flat_map(|lane| {
        let kept = lane.turns().iter().flatten().flat_map(|turn| &turn.parts);
        kept.flatten().chain(lane.arriving())
    });
    let messages = parts.filter_map(|part| match part {
        Part::Said { by, text, .. } => Some((
            match by {
                Author::Person => Speaker::Person,
                _ => Speaker::Answer,
            },
            text.as_str(),
        )),
        _ => None,
    });
    let messages: Vec<(Speaker, &str)> = messages.collect();
    let grows = shown.as_ref().is_some_and(|shown| {
        let mut both = shown.messages.iter().zip(&messages);
        let is_same = shown.edition == edition;
        shown.of == of
            && shown.messages.len() <= messages.len()
            && both.all(|((speaker, before), (now, text))| {
                speaker == now && (is_same || text.starts_with(before.as_str()))
            })
    });
    if !grows {
        *transcript = empty();
        *shown = None;
    }
    let shown = shown.get_or_insert_with(|| Shown {
        of,
        edition,
        messages: Vec::new(),
    });
    shown.edition = edition;
    for (index, (speaker, text)) in messages.into_iter().enumerate() {
        if index == shown.messages.len() {
            transcript.add(speaker);
            shown.messages.push((speaker, String::new()));
        }
        let before = &mut shown.messages[index].1;
        if let Some(more) = text.get(before.len()..).filter(|more| !more.is_empty()) {
            transcript.push(index, more);
            before.push_str(more);
        }
    }
}
