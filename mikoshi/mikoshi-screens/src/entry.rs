//! What each part of a session is in the conversation: who says it or which step it is, its title, and its text.

use mikoshi_domain::chat::turn::{Author, Call, CallId, Outcome, Part, SubagentStatus};
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::SubagentId;
use mikoshi_domain::legible;
use mikoshi_state::agents::AgentName;
use mikoshi_state::location::Location;
use native_markdown::{Citations, Content, Form, Speaker, Title, Tone};
use std::borrow::Cow;

/// What is said of a sub-agent that ended without an answer, while the answer that ran it goes on: it alone is told then.
const UNTOLD: &str = "Why is told once the session is read again.";

/// How an entry stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stands {
    /// It is all there.
    Whole,
    /// It still arrives.
    Arriving,
    /// What there is of it was cut off there.
    Cut,
    /// A person's message that is on its way to the service.
    Sending,
    /// One that waits for the answer under way.
    Queued,
    /// One that waits, and stops the answer under way at the next step.
    Interrupts,
}

/// One message of the conversation.
pub(crate) struct Entry<'a> {
    pub speaker: Speaker,
    pub title: Title,
    form: Form,
    /// What it says, as the state has it.
    pub text: Cow<'a, str>,
}

impl<'a> Entry<'a> {
    /// What a part shows as. `name_of` is the tool that a call named, for what it gave, and `who` what a sub-agent is called.
    pub(crate) fn of(
        part: &'a Part,
        stands: Stands,
        name_of: impl FnOnce(&CallId) -> Option<&'a str>,
        who: impl FnOnce(SubagentId) -> Option<AgentName>,
    ) -> Self {
        match part {
            Part::Said {
                by,
                text,
                refusal,
                to,
            } => {
                let name = match by {
                    Author::Person => {
                        let to = to.map(|agent| match who(agent) {
                            Some(name) => format!("to {}, which had ended", name.within()),
                            None => "to a sub-agent that had ended".to_owned(),
                        });
                        return Self::said(text, to.as_deref(), stands);
                    }
                    Author::Agent => "Assistant",
                    // Nobody else's words pass for the agent's.
                    Author::Unknown(word) => word.as_str(),
                };
                Self {
                    speaker: Speaker::Answer,
                    title: title(&[(Tone::Name, name)], stands, false),
                    form: Form::Markdown,
                    text: match refusal {
                        Some(refusal) if text.is_empty() => refusal.into(),
                        // Under what it said before, as a paragraph of its own.
                        Some(refusal) => format!("{text}\n\n{refusal}").into(),
                        None => text.into(),
                    },
                }
            }
            Part::Called(Call {
                id,
                name,
                arguments,
            }) => {
                let pieces = [
                    (Tone::Name, "Function call"),
                    (Tone::Code, name),
                    (Tone::Quiet, id.as_str()),
                ];
                Self::step(&pieces, stands, arguments, "No arguments.", Form::Code)
            }
            Part::Returned { call, output } => {
                let mut pieces = vec![(Tone::Name, "Function output")];
                pieces.extend(name_of(call).map(|name| (Tone::Code, name)));
                pieces.push((Tone::Quiet, call.as_str()));
                Self::step(&pieces, stands, output, "No output.", Form::Code)
            }
            Part::Thought(text) => {
                let pieces = [(Tone::Name, "Reasoning")];
                Self::step(&pieces, stands, text, "No reasoning text.", Form::Markdown)
            }
            Part::Reported(outcome) => Self::outcome(outcome, who(outcome.subagent), stands),
            Part::Unknown(word) => {
                let kind = word.to_string();
                let pieces = [(Tone::Name, "Something else"), (Tone::Code, kind.as_str())];
                let why = "This client has no name for it.";
                Self::step(&pieces, stands, "", why, Form::Plain)
            }
        }
    }

    /// What a person wrote.
    pub(crate) fn person(text: &'a str, stands: Stands) -> Self {
        Self::said(text, None, stands)
    }

    /// The same, with whom it was sent `to` where another agent took it.
    fn said(text: &'a str, to: Option<&str>, stands: Stands) -> Self {
        let to = to.map(|to| (Tone::Quiet, to));
        let pieces: Vec<_> = [(Tone::Name, "User")].into_iter().chain(to).collect();
        Self {
            speaker: Speaker::Person,
            title: title(&pieces, stands, false),
            form: Form::Lines,
            text: text.into(),
        }
    }

    /// What can't be read, with why, so that nothing goes missing in silence.
    pub(crate) fn unreadable(why: String) -> Self {
        Self {
            speaker: Speaker::Refusal,
            title: title(&[(Tone::Name, "Unreadable")], Stands::Whole, false),
            form: Form::Plain,
            text: why.into(),
        }
    }

    /// A step of the work, folded beneath its title. `none` is what it says where there is nothing in it.
    fn step(
        pieces: &[(Tone, &str)],
        stands: Stands,
        text: &'a str,
        none: &'static str,
        form: Form,
    ) -> Self {
        let (form, text) = match form {
            _ if text.trim().is_empty() => (Form::Plain, none.into()),
            _ => (form, text.into()),
        };
        Self {
            speaker: Speaker::Step,
            title: title(pieces, stands, true),
            form,
            text,
        }
    }

    /// What a sub-agent came to, by what it is `called`: its answer, under the way to the analysis that it is saved as, or why
    /// it has none.
    fn outcome(outcome: &'a Outcome, called: Option<AgentName>, stands: Stands) -> Self {
        let name = called.unwrap_or_else(|| AgentName::given(outcome.name.as_deref()));
        let name = name.own();
        let pieces = [
            (Tone::Name, "Sub-agent"),
            (Tone::Code, name.as_str()),
            (Tone::Quiet, outcome.status.as_str()),
        ];
        let pieces: Vec<_> = pieces
            .into_iter()
            .filter(|(_, it)| !it.is_empty())
            .collect();
        if let Some(why) = &outcome.error {
            return Self::step(&pieces, stands, why, "", Form::Plain);
        }
        let Some(content) = &outcome.content else {
            let none = if outcome.status == SubagentStatus::Finished {
                "No answer."
            } else {
                UNTOLD
            };
            return Self::step(&pieces, stands, "", none, Form::Plain);
        };
        let mut own = Self::step(&pieces, stands, content, "No answer.", Form::Markdown);
        if let Some((context, item)) = outcome.target.zip(outcome.item) {
            let place = Location::Item { context, item };
            own.text = format!("[Saved analysis]({place})\n\n{content}").into();
            own.form = Form::Markdown;
        }
        own
    }

    /// Gives it to the transcript, with the JSON of a call set out to be read. That costs as much as it is long, and so
    /// is done only as what it says changes.
    pub(crate) fn show<R>(&self, citations: &Citations, show: impl FnOnce(&Content<'_>) -> R) -> R {
        let text = match self.form {
            Form::Code => readable(&self.text),
            _ => Cow::Borrowed(self.text.as_ref()),
        };
        show(&Content {
            speaker: self.speaker,
            title: Some(&self.title),
            text: (self.form, &text),
            citations,
        })
    }
}

fn title(pieces: &[(Tone, &str)], stands: Stands, folds: bool) -> Title {
    let state = match stands {
        Stands::Whole => None,
        Stands::Arriving => Some((Tone::Busy, "Streaming")),
        Stands::Cut => Some((Tone::Cut, "Incomplete")),
        Stands::Sending => Some((Tone::Busy, "Sending")),
        Stands::Queued => Some((Tone::Quiet, "Queued")),
        Stands::Interrupts => Some((Tone::Urgent, "Interrupt")),
    };
    let pieces = pieces.iter().copied().chain(state);
    Title {
        pieces: pieces
            .map(|(tone, words)| (tone, marked_strictly(words)))
            .collect(),
        folds,
    }
}

/// JSON with each member on a line of its own, as the web client shows it, and anything else as it is.
fn readable(text: &str) -> Cow<'_, str> {
    legible::json(text).map_or_else(|| legible::plain(text), Cow::Owned)
}
