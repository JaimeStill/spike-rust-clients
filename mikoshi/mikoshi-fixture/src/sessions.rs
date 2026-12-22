//! The sessions of the contexts, the newest first, as Mikoshi's `domain/chat` at `ce3a365` lists, reads, and makes
//! them. What an agent says in one is a stream, which each test scripts.

use crate::answers::{SHARE, problem};
use crate::chat::{Held, numbered, session, transcript};
use crate::contexts::{Contexts, Refusal};
use crate::pages::{List, Part};

/// A session that [`Sessions`] holds.
#[derive(Debug, Clone)]
pub struct Kept {
    /// Its id.
    pub id: String,
    /// The context it is in.
    pub context: String,
    /// Whether a person saved it.
    pub is_saved: bool,
    /// What is in it.
    pub held: Held,
}

impl Kept {
    /// One in `context` that nobody saved.
    pub fn new(id: &str, context: &str, held: Held) -> Self {
        Self {
            id: id.to_owned(),
            context: context.to_owned(),
            is_saved: false,
            held,
        }
    }

    fn placed(&self, json: &str) -> String {
        let (context, is_saved) = (&self.context, self.is_saved);
        let usual = format!(r#""context_id":"{SHARE}","saved":false"#);
        assert!(json.contains(&usual), "{json}");
        let own = format!(r#""context_id":"{context}","saved":{is_saved}"#);
        json.replacen(&usual, &own, 1)
    }

    /// The session as a list has it.
    pub fn row(&self) -> String {
        self.placed(&session(&self.id))
    }

    /// The session with what is in it, as a read of it gives.
    pub fn json(&self) -> String {
        self.placed(&transcript(&self.id, &self.held))
    }
}

fn missing() -> Refusal {
    problem(404, "the session does not exist", "")
}

/// The sessions a service holds.
#[derive(Debug, Clone, Default)]
pub struct Sessions {
    /// All of them, in any order.
    pub all: Vec<Kept>,
    /// The number of the last one made, whose id is [`numbered`] by it.
    pub made: u32,
}

impl Sessions {
    /// Those in `context`, in any order.
    fn of(&self, context: &str) -> Vec<&Kept> {
        self.all.iter().filter(|it| it.context == context).collect()
    }

    /// One session, which has to be in `context`.
    pub fn find(&self, context: &str, id: &str) -> Result<&Kept, Refusal> {
        let mut all = self.all.iter();
        let found = all.find(|it| it.context == context && it.id == id);
        found.ok_or_else(missing)
    }

    /// What is in the session `id`, for a test to change as if it had happened there.
    pub fn held(&mut self, id: &str) -> &mut Held {
        let found = self.all.iter_mut().find(|it| it.id == id);
        &mut found.unwrap().held
    }

    /// Makes a session in `context`.
    pub fn create(&mut self, context: &str) -> &Kept {
        self.made += 1;
        let made = Kept::new(&numbered(self.made), context, Held::default());
        self.all.push(made);
        &self.all[self.all.len() - 1]
    }

    /// The status and the body that answer `method` on `parts` of a path beneath `/api`, or `None` when they aren't
    /// about sessions alone. A page holds `usual` sessions when `query` names no size.
    pub(crate) fn answer(
        &mut self,
        contexts: &Contexts,
        (method, parts, query): (&str, &[&str], &str),
        usual: usize,
    ) -> Option<Result<(u16, String), Refusal>> {
        Some(match (method, parts) {
            ("POST", ["contexts", context, "sessions"]) => contexts
                .check(context)
                .map(|()| (201, self.create(context).row())),
            ("GET", ["contexts", context, "sessions"]) => Part::of(query, usual).and_then(|part| {
                contexts.check(context)?;
                let sessions = List {
                    base: "sessions",
                    all: self.of(context),
                    key: |it| vec![it.id.clone()],
                    is_descending: true,
                };
                Ok((200, part.answer(sessions, |it| it.row())?))
            }),
            ("GET", ["contexts", context, "sessions", id]) => {
                // A session goes with its context.
                let there = contexts.find(context).map_err(|_| missing());
                let found = there.and_then(|_| self.find(context, id));
                found.map(|kept| (200, kept.json()))
            }
            _ => return None,
        })
    }
}
