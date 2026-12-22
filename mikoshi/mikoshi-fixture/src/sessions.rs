//! The sessions of the contexts, the newest first, as Mikoshi's `domain/chat` at `ce3a365` lists, reads, and makes
//! them. What an agent says in one is a stream, which each test scripts.

use crate::answers::{SHARE, problem};
use crate::chat::{Held, numbered, session, transcript};
use crate::contexts::{Part, Refusal};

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
        json.replacen(
            &format!(r#""context_id":"{SHARE}","saved":false"#),
            &format!(r#""context_id":"{context}","saved":{is_saved}"#),
            1,
        )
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

/// The sessions a service holds.
#[derive(Debug, Clone, Default)]
pub struct Sessions {
    /// All of them, the newest first.
    pub all: Vec<Kept>,
    /// The number of the last one made, whose id is [`numbered`] by it.
    pub made: u32,
}

impl Sessions {
    /// Those in `context`, the newest first.
    pub fn of(&self, context: &str) -> Vec<&Kept> {
        self.all.iter().filter(|it| it.context == context).collect()
    }

    /// One session, which has to be in `context`.
    pub fn find(&self, context: &str, id: &str) -> Result<&Kept, Refusal> {
        let mut all = self.all.iter();
        let found = all.find(|it| it.context == context && it.id == id);
        found.ok_or_else(|| problem(404, "the session does not exist", ""))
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
        self.all.insert(0, made);
        &self.all[0]
    }

    /// The status and the body that answer `method` on `parts` of a path beneath `/api`, or `None` when they aren't
    /// about sessions alone.
    pub(crate) fn answer(
        &mut self,
        method: &str,
        parts: &[&str],
        query: &str,
    ) -> Option<(u16, String)> {
        Some(match (method, parts) {
            ("POST", ["contexts", context, "sessions"]) => (201, self.create(context).row()),
            ("GET", ["contexts", context, "sessions"]) => {
                let (all, part) = (self.of(context), Part::of(query));
                let here = all.iter().skip(part.from).take(part.size);
                let here: Vec<String> = here.map(|it| it.row()).collect();
                (200, part.page(&here, all.len()))
            }
            ("GET", ["contexts", context, "sessions", id]) => match self.find(context, id) {
                Ok(kept) => (200, kept.json()),
                Err(refusal) => refusal,
            },
            _ => return None,
        })
    }
}
