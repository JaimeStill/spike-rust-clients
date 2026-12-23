//! The deletes whose answer was lost, each until somebody knows what became of it.
//!
//! [`Doubts`] is the one owner of that. The dialog that sent the delete and the notice that says so while it is closed are
//! two views of the same [`Doubt`], so neither has to hand it to the other. It ends when a later delete of the same is
//! answered, when what was to go is known to be gone, or when the person dismisses its notice.
//!
//! That something inside a context can't be found says nothing of the context: another client can have deleted that
//! alone. So a context above is [looked for](Doubts::look_for) before it is called gone.

use mikoshi_domain::id::ContextId;

use crate::command::{Change, NoticeKey};
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::removal::Target;
use crate::request::Trouble;

/// A delete that may have been done.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Doubt {
    target: Target,
    /// What it was to delete, as the person was shown it, where they were.
    name: Option<String>,
    trouble: Trouble,
    key: NoticeKey,
    notice: Notice<Location>,
    /// Whether what it was to delete is being looked for.
    is_looked_for: bool,
}

impl Doubt {
    /// Of a delete that `trouble` says may have been done. What it was to delete is seen at `to`.
    pub(crate) fn of(
        (change, target): (&Change, Target),
        name: Option<String>,
        trouble: &Trouble,
        to: Location,
    ) -> Self {
        let text = match &name {
            Some(name) => format!("Deleting {name}: {trouble}"),
            None => trouble.to_string(),
        };
        Self {
            target,
            name,
            trouble: trouble.clone(),
            key: NoticeKey::Failed(change.clone()),
            notice: Notice { text, to },
            is_looked_for: false,
        }
    }

    pub(crate) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Why nobody knows.
    pub(crate) fn trouble(&self) -> &Trouble {
        &self.trouble
    }
}

/// Every delete in doubt, one for each thing, in the order they came to be.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Doubts {
    held: Vec<Doubt>,
    /// How often the notices made of them have changed.
    version: u64,
}

impl Doubts {
    /// Takes one, in place of an earlier one of the same.
    pub(crate) fn put(&mut self, doubt: Doubt) {
        self.version += 1;
        let mut held = self.held.iter_mut();
        match held.find(|it| it.target == doubt.target) {
            Some(own) => *own = doubt,
            None => self.held.push(doubt),
        }
    }

    pub(crate) fn of(&self, target: Target) -> Option<&Doubt> {
        self.held.iter().find(|it| it.target == target)
    }

    /// Ends the one about `target`, which is known now, and hands it back.
    pub(crate) fn end(&mut self, target: Target) -> Option<Doubt> {
        let place = self.held.iter().position(|it| it.target == target)?;
        self.version += 1;
        Some(self.held.remove(place))
    }

    /// The person has dismissed its notice, and wants to know no more of it.
    pub(crate) fn dismiss(&mut self, key: &NoticeKey) {
        let count = self.held.len();
        self.held.retain(|it| it.key != *key);
        self.version += u64::from(self.held.len() != count);
    }

    /// Has each context in doubt that `may_be_gone` looked for.
    pub(crate) fn look_for(&mut self, may_be_gone: impl Fn(ContextId) -> bool) {
        for doubt in &mut self.held {
            if let Target::Context(id) = doubt.target {
                doubt.is_looked_for |= may_be_gone(id);
            }
        }
    }

    /// The contexts that are being looked for.
    pub(crate) fn looks(&self) -> impl Iterator<Item = ContextId> {
        let looks = self.held.iter().filter(|it| it.is_looked_for);
        looks.filter_map(|it| match it.target {
            Target::Context(id) => Some(id),
            Target::Item(_) => None,
        })
    }

    /// Ends the look for a context, and says whether there was one.
    pub(crate) fn looked(&mut self, id: ContextId) -> bool {
        let mut held = self.held.iter_mut();
        let own = held.find(|it| it.target == Target::Context(id));
        own.is_some_and(|it| std::mem::take(&mut it.is_looked_for))
    }

    pub(crate) fn notices(&self) -> impl Iterator<Item = (&NoticeKey, &Notice<Location>)> {
        self.held.iter().map(|it| (&it.key, &it.notice))
    }

    pub(crate) fn version(&self) -> u64 {
        self.version
    }
}
