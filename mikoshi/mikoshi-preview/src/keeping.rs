//! What is kept of the made-up conversation: the dialog of its answers, and the analyses that say where they came from.

use crate::client::Client;
use crate::contexts::name_of;
use crate::session::{self, IN, QUESTION};
use mikoshi_domain::contexts::Path;
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{item, occurrence};
use mikoshi_fixture::chat::{AGENT, SESSION, numbered};
use mikoshi_screens::Feed as _;
use mikoshi_state::command::{Change, Command as Asked, Field};
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::request::{Answer, Gone, Names, Outcome, Request, Trouble};
use native_core::error::Error as ServiceError;
use serde_json::json;

/// How the dialog of the conversation's answers stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keeping {
    /// None is saved.
    Nothing,
    /// The first is saved, and the second under a name longer than its place.
    Saved,
    /// Six are saved, some under long names.
    Six,
    /// The first is on its way.
    Saving,
    /// The service refused the second.
    Refused,
    /// The answer to saving the first was lost, and what became of it can't be read.
    Doubt,
}

/// Which way an analysis was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Made {
    /// It is an answer of a chat.
    Answer,
    Extraction,
    /// It is a sub-agent's, and goes on from one before.
    Bound,
    /// The same, of which the contexts and the items were deleted since.
    Gone,
    /// In a way this client can't read.
    Unreadable,
}

const LONG_NAME: &str = "Aufbewahrungsfristen-der-Lagervereinbarungen-und-Zusatzvereinbarungen-für-Gefahrgut-im-Nordhafen.md";
/// The context a sub-agent worked over.
const TARGET: u64 = 12;

impl Keeping {
    /// What the made-up service says as an answer is saved, or `None` while it says nothing.
    pub(crate) fn change(self, change: &Change) -> Option<Answer> {
        let Change::SaveAnswer { seq, name, .. } = change else {
            return None;
        };
        let failed = |error: ServiceError| Some(Answer::Change(Err(Trouble::Failed(error.into()))));
        match self {
            Self::Saving => None,
            Self::Doubt => failed(ServiceError::Timeout),
            Self::Refused => {
                let why = "invalid chat request: the name has a character that no name can have";
                let why = session::refused(400, why);
                Some(Answer::Change(Err(Trouble::Failed(why))))
            }
            Self::Nothing | Self::Saved | Self::Six => {
                let name = name.clone().unwrap_or_else(|| format!("answer-{seq}.md"));
                let id = format!("00000000-0000-0000-0003-{seq:012}");
                let made = serde_json::from_str(&item(&id, &name)).ok()?;
                Some(Answer::Change(Ok(Outcome::AnswerSaved(Box::new(made)))))
            }
        }
    }
}

impl Client {
    /// Has the open dialog of answers stand so.
    pub(crate) fn keep(&mut self, keeping: Keeping) {
        let names: &[(u32, &str)] = match keeping {
            Keeping::Nothing => &[],
            Keeping::Saving | Keeping::Doubt => &[(1, "")],
            Keeping::Saved => &[(1, "Retention.md"), (2, LONG_NAME)],
            Keeping::Six => &[
                (1, "Retention.md"),
                (2, LONG_NAME),
                (3, ""),
                (4, "Ports.md"),
                (5, ""),
                (6, "東京倉庫との契約.md"),
            ],
            Keeping::Refused => &[(2, "Retention: all.md")],
        };
        for (seq, name) in names {
            let write = Asked::Write(Field::AnswerName(*seq), (*name).to_owned());
            self.ask(write);
            self.click(&Focus::Dialog(InDialog::Answer(*seq)));
            self.screen.feed_mut().settle();
        }
    }
}

impl Made {
    /// An item with its origin.
    pub(crate) fn origin(self, mut detail: ItemDetail) -> Option<ItemDetail> {
        let (home, target) = (name_of(IN)?.to_string(), name_of(TARGET)?.to_string());
        let mut origin = json!({
            "context_id": home,
            "session_id": SESSION,
            "model": "openai/gpt-oss-120b",
            "citations": [],
        });
        let own = origin.as_object_mut()?;
        let mut add = |name: &str, value| own.insert(name.to_owned(), value);
        let prompt = "You answer from the documents of one context.\n\nCite each thing you say. Say so where they don't tell.";
        match self {
            Self::Answer => {
                add("turn_seq", json!(3));
                add("messages", json!([QUESTION, "And *this* one?"]));
                add("system_prompt", json!(prompt));
                add("citations", cited()?);
            }
            Self::Extraction => {
                add(
                    "instruction",
                    json!("Give each agreement's period, and from when it counts."),
                );
                let schema = json!({
                    "type": "object",
                    "properties": {"periods": {"type": "array", "items": {"type": "string"}}},
                    "required": ["periods"],
                });
                add("schema", schema);
                add("citations", cited()?);
            }
            Self::Bound | Self::Gone => {
                add("target_context_id", json!(target));
                add(
                    "instruction",
                    json!("Say how long each warehouse keeps its records."),
                );
                add("system_prompt", json!(prompt));
                add("subagent_session_id", json!(AGENT));
                add("continues", json!(numbered(70)));
                if self == Self::Bound {
                    let approval = json!({
                        "decision_id": numbered(71),
                        "decided_at": "2026-12-19T16:01:09Z",
                        "request_id": "req-81",
                    });
                    add("approval", approval);
                }
                add("citations", cited()?);
            }
            Self::Unreadable => _ = own.remove("model"),
        }
        detail.origin = serde_json::from_str(&origin.to_string()).ok()?;
        Some(detail)
    }

    /// What the made-up service calls what an origin names.
    pub(crate) fn names(
        self,
        request: &Request,
        path: impl Fn(mikoshi_domain::id::ContextId) -> Option<Path>,
    ) -> Option<Answer> {
        let Request::Names(_, contexts, items) = request else {
            return None;
        };
        if self == Self::Gone {
            let gone = Gone {
                contexts: contexts.clone(),
                items: items.clone(),
            };
            return Some(Answer::Names(Names {
                gone,
                ..Names::default()
            }));
        }
        let paths = contexts.iter().filter_map(|id| Some((*id, path(*id)?)));
        let called = ["Waybill 1900.pdf", LONG_NAME, "東京倉庫との契約 1902.pdf"];
        let named = items.iter().zip(called.into_iter().cycle());
        Some(Answer::Names(Names {
            contexts: paths.collect(),
            items: named.map(|(id, name)| (*id, name.to_owned())).collect(),
            ..Names::default()
        }))
    }
}

/// Two texts, the first of which is in two items.
fn cited() -> Option<serde_json::Value> {
    let at = |item: u64| {
        let place = occurrence(&numbered(u32::try_from(item).ok()?), "extraction");
        serde_json::from_str::<serde_json::Value>(&place).ok()
    };
    Some(json!([
        {"handle": "h1", "occurrences": [at(72)?, at(73)?]},
        {"handle": "h2", "occurrences": [at(72)?]},
    ]))
}

#[cfg(test)]
mod tests {
    use crate::client::{Client, Id, Options};
    use mikoshi_state::focus::InView;
    use native_contract::{Driver, Watched};
    use native_frame::App as _;
    use native_interface::Kind;

    on_each_backend!(two_quick_clicks_leave_the_session_as_it_was);

    /// The box that saves the session is no button that starts something: the second click turns it back.
    fn two_quick_clicks_leave_the_session_as_it_was<D: Driver<Client>>() {
        let client = Client::new(Options::default(), crate::client::shipped(), "none");
        let mut window = D::open((1280.0, 720.0), Watched::new(client));
        window.rest();
        let keep = Id::View(InView::Keep);
        let is_saved = |window: &D| {
            let kind = window.app().page().find(&keep).unwrap().kind;
            matches!(kind, Kind::Check { checked: true, .. })
        };
        let place = window.app().places().find(|it| *it.0 == keep).unwrap().1;
        let before = is_saved(&window);
        for after in [!before, before, !before, before] {
            window.click(place.center());
            assert_eq!(is_saved(&window), after);
        }
    }
}
