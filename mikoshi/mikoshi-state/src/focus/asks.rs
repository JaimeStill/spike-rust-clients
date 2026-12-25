//! PROBE (m3-page-once): the calls that wait for a person, declared once and without a window: what there is, in what order,
//! and what is said. A screen lays it out by name.

use mikoshi_domain::chat::{Decision, Pending};
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::InteractionId;
use native_interface::aria::Role;
use native_interface::{Control, Kind, Page, Stop};

use super::{Focus, InView, Offer};
use crate::always::Allows;
use crate::chat::Chat;
use crate::command::{Command, Field, Refusal};
use crate::state::State;
use crate::view::View;

/// A call that shows: its id, and which it is of those with that id, from 0. The service may give one to two of them, and what
/// is laid out by name has to be found by one.
pub type Which = (InteractionId, usize);

/// What of the calls that wait is no control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InCalls {
    /// All of them, with the button that sends what is chosen.
    All,
    /// One.
    Call(Which),
    /// What it is a call of, and whose it is, which a tool is told as the call's name.
    Tool(Which),
    /// See [`Self::Tool`].
    Whose(Which),
    /// All that there is to read of one before it is decided, which a tool is told as one text.
    Told(Which),
    /// What there is to know before its arguments, by its place among that.
    Note(Which, usize),
    /// The same, where that is a warning.
    Warning(Which, usize),
    /// Its arguments.
    Given(Which),
    /// Why it can't be decided yet, or, as a warning, at all.
    Later(Which),
    /// See [`Self::Later`].
    Twice(Which),
    /// How many are chosen on.
    Count,
}

/// What is said of a call that can't be decided yet.
const LATER: &str = "Decidable once the answer stops.";
/// What is said of a call that can't be decided at all, since the service gave its id to another too.
const TWICE: &str = "Another call that waits has the same id, so this one can't be decided here.";

impl State {
    /// Declares the calls of the side that shows, each with what can be chosen on it, and the button that sends that. `name`
    /// and `offered` are the screen's words for what the state calls a thing and offers.
    pub fn declare_calls<I, C, F>(
        &self,
        page: &mut Page<'_, I, C, F>,
        list: &'static str,
        name: &impl Fn(Result<InView, InCalls>) -> I,
        offered: fn(Offer) -> C,
    ) where
        I: Clone + PartialEq + std::hash::Hash,
        C: Clone,
    {
        let Some(chat) = self.shown_chat() else {
            return;
        };
        let (asks, is_open) = self.calls();
        let count = chosen_count(chat);
        if asks.is_empty() && count.is_none() {
            return;
        }
        let text = |text: &str| Control::inert(text, Role::Text);
        let all = Control {
            stop: Stop::Program,
            ..Control::inert("Decisions", Role::Group)
        };
        page.open(name(Err(InCalls::All)), all, Vec::new());
        page.scrolls(list);
        for (at, ask) in asks.iter().enumerate() {
            let id = ask.id;
            let which = (id, asks[..at].iter().filter(|it| it.id == id).count());
            let tool = marked_strictly(&ask.call.name);
            let whose = chat.whose(ask);
            let call = Control::inert(format!("{tool}, {whose}"), Role::Group);
            page.open(name(Err(InCalls::Call(which))), call, Vec::new());
            page.open(name(Err(InCalls::Told(which))), text(""), Vec::new());
            page.add(name(Err(InCalls::Tool(which))), Control::seen(tool));
            page.add(name(Err(InCalls::Whose(which))), Control::seen(whose));
            for (at, (note, is_warning)) in self.notes_on(ask).into_iter().enumerate() {
                let of = if is_warning {
                    InCalls::Warning
                } else {
                    InCalls::Note
                };
                page.add(name(Err(of(which, at))), text(&note));
            }
            let given = Control::inert(ask.legible(), Role::Text);
            page.add(name(Err(InCalls::Given(which))), given);
            let can_choose = is_open && chat.takes_choices(ask);
            if !is_open {
                page.add(name(Err(InCalls::Later(which))), text(LATER));
            } else if !can_choose {
                page.add(name(Err(InCalls::Twice(which))), text(TWICE));
            }
            page.close();
            if can_choose {
                self.declare(
                    page,
                    name,
                    offered,
                    [InView::Verdict(id), InView::Always(id), InView::Note(id)],
                );
            }
            page.close();
        }
        if let Some(count) = count {
            page.add(name(Err(InCalls::Count)), text(&count));
        }
        self.declare(page, name, offered, [InView::Undecided, InView::Decide]);
        page.close();
    }

    /// The calls of the agent that shows: those to decide, or while an answer goes on those it will wait with; and whether they
    /// are open.
    pub fn calls(&self) -> (Vec<&Pending>, bool) {
        let (View::Session(view), Some(chat)) = (self.view(), self.shown_chat()) else {
            return (Vec::new(), true);
        };
        let asks = chat.asks(view.agent);
        if asks.is_empty() {
            return (chat.asks_later(view.agent), false);
        }
        (asks, true)
    }

    /// What the box is called that allows a call for always, whether or not it shows.
    pub fn always_name(&self, call: InteractionId) -> String {
        let ask = self.shown_chat().and_then(|chat| chat.waits_with(call));
        ask.map(|ask| self.always_label(ask)).unwrap_or_default()
    }

    /// Declares each of these that is there now.
    fn declare<I, C, F>(
        &self,
        page: &mut Page<'_, I, C, F>,
        name: &impl Fn(Result<InView, InCalls>) -> I,
        offered: fn(Offer) -> C,
        all: impl IntoIterator<Item = InView>,
    ) where
        I: Clone + PartialEq + std::hash::Hash,
        C: Clone,
    {
        for at in all {
            let Some(own) = self.control(&Focus::View(at.clone())) else {
                continue;
            };
            let (refused, about) = match &at {
                InView::Note(id) => (self.check_typing(Field::Note(*id)).err(), None),
                InView::Always(id) => {
                    let about = self
                        .allows(*id)
                        .filter(|it| matches!(it, Allows::Rule { .. }));
                    (refusal(&own.kind).cloned(), about)
                }
                _ => (refusal(&own.kind).cloned(), None),
            };
            let own = Control {
                refused: refused.map(|it| it.to_string()),
                about: about.map(|it| it.to_string()),
                ..Control::new(own.label, own.kind.map(offered))
            };
            page.add(name(Ok(at)), own);
        }
    }

    /// What there is to know of a call before its arguments, and whether that is a warning.
    fn notes_on(&self, ask: &Pending) -> Vec<(String, bool)> {
        let mut notes = Vec::new();
        if self.lists_tool(ask) == Some(false) {
            let tool = marked_strictly(&ask.call.name);
            let said =
                format!("The service lists no tool called {tool}: what it does isn't known.");
            notes.push((said, true));
        }
        if let Some(target) = ask.target() {
            notes.push((format!("target: {}", self.called(target)), false));
        }
        if let Some(key) = ask.twice() {
            let said = format!(
                "\u{201c}{}\u{201d} stands twice in its arguments. Which of the two counts isn't known.",
                marked_strictly(key)
            );
            notes.push((said, true));
        }
        if !ask.is_json() {
            let said = "Its arguments can't be read as JSON. They show as they were written.";
            notes.push((said.to_owned(), true));
        }
        notes
    }
}

/// How many of the calls are chosen on, and once all are what was chosen, each call counted once; or why that can't be said.
fn chosen_count(chat: &Chat) -> Option<String> {
    let thread = chat.thread().shown()?;
    if thread.asks().next().is_none() && thread.unreadable_asks().next().is_none() {
        return None;
    }
    let all = match chat.decisions() {
        Ok(all) => all,
        Err(why) => return Some(why.to_string()),
    };
    let word = |it: &Decision| match it {
        Decision::Approve { always: false } => "approved",
        Decision::Approve { always: true } => "allowed always",
        Decision::Deny { .. } => "denied",
    };
    let each = ["approved", "allowed always", "denied"].map(|what| {
        let count = all.iter().filter(|it| word(&it.decision) == what).count();
        (count > 0).then(|| format!("{count} {what}"))
    });
    let each: Vec<_> = each.into_iter().flatten().collect();
    Some(format!(
        "{0} of {0} chosen: {1}",
        all.len(),
        each.join(", ")
    ))
}

/// The screen's own, copied for the probe: it moves here.
fn refusal(kind: &Kind<Offer>) -> Option<&Refusal> {
    let offer = match kind {
        Kind::Inert | Kind::Field { .. } | Kind::Area { .. } | Kind::Lines => return None,
        Kind::Button(offer) | Kind::Link(offer) => offer,
        Kind::Check { toggle, .. } => toggle,
        Kind::Choice { options, .. } => options
            .iter()
            .map(|(_, offer)| offer)
            .find(|it| it.is_err())?,
        Kind::Select { options, .. } => {
            options.iter().map(|it| &it.sends).find(|it| it.is_err())?
        }
        Kind::Row { activate, .. } => activate.as_ref()?,
    };
    offer.as_ref().err()
}
