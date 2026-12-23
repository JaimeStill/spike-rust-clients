//! The changes of contexts and items whose answer was lost, each until somebody knows what became of it.
//!
//! [`Doubts`] is the one owner of that. The dialog that sent the change and the notice that says so while it is closed are
//! two views of the same [`Doubt`], so neither has to hand it to the other. It ends when a later try of the same is
//! answered, when what was to become of it is seen to be so, or when the person dismisses its notice.
//!
//! What became of one is read where it can be:
//!
//! - **A delete:** that something inside a context can't be found says nothing of the context: another client can have
//!   deleted that alone. So a context above is [looked for](Doubts::look_for) before it is called gone.
//! - **A rename or a move** is looked for at once, and whenever it may have changed since: the context has the new name or
//!   place by then, or it doesn't, and the person can try again.
//! - **A create** leaves nothing to look for by its id. A context by its name, where it was to be, may be it.

use std::fmt;

use mikoshi_domain::contexts::{Context, Name};
use mikoshi_domain::id::ContextId;

use crate::command::{Change, NoticeKey};
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::removal::Target;
use crate::request::Trouble;

/// What a change in doubt was to do, which a later try of the same is told by.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Aim {
    /// It deletes this.
    Delete(Target),
    /// It names or places this context otherwise.
    Alter(ContextId),
    /// It makes a context by this name in this one.
    Create(ContextId, Name),
}

impl Aim {
    /// What `change` is to do, if it is one whose doubt is kept here.
    pub(crate) fn of(change: &Change) -> Option<Self> {
        match change {
            Change::CreateContext(new) => Some(Self::Create(new.parent, new.name.clone())),
            Change::RenameContext(id, _) | Change::MoveContext(id, _) => Some(Self::Alter(*id)),
            _ => Target::of(change).map(Self::Delete),
        }
    }

    /// The context that can be looked for to know what became of it.
    fn context(&self) -> Option<ContextId> {
        match self {
            Self::Delete(Target::Context(id)) | Self::Alter(id) => Some(*id),
            Self::Delete(Target::Item(_)) | Self::Create(..) => None,
        }
    }
}

/// A change that may have been done.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Doubt {
    aim: Aim,
    change: Change,
    key: NoticeKey,
    /// What it was about, as the person was shown it.
    name: Option<String>,
    /// The context it was to alter, as it was before.
    before: Option<Context>,
    /// Whether it was to take another change back.
    is_undo: bool,
    trouble: Trouble,
    notice: Notice<Location>,
    /// Whether what it is about is being looked for.
    is_looked_for: bool,
}

impl Doubt {
    /// Of a change that `trouble` says may have been done. What it is about is seen at `to`.
    pub(crate) fn of(
        (aim, change): (Aim, &Change),
        name: Option<String>,
        before: Option<Context>,
        trouble: &Trouble,
        to: Location,
    ) -> Self {
        let is_looked_for = matches!(aim, Aim::Alter(_));
        let mut doubt = Self {
            aim,
            change: change.clone(),
            key: NoticeKey::Failed(change.clone()),
            name,
            before,
            is_undo: false,
            trouble: trouble.clone(),
            notice: Notice {
                text: String::new(),
                to,
            },
            is_looked_for,
        };
        doubt.notice.text = doubt.to_string();
        doubt
    }

    /// The same, of a change that `is_undo` says was to take another back.
    pub(crate) fn undoing(self, is_undo: bool) -> Self {
        Self { is_undo, ..self }
    }

    pub(crate) fn is_undo(&self) -> bool {
        self.is_undo
    }

    pub(crate) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The change, as it was sent.
    pub(crate) fn change(&self) -> &Change {
        &self.change
    }

    /// The context as it was before, where that is known.
    pub(crate) fn before(&self) -> Option<&Context> {
        self.before.as_ref()
    }

    /// What there is to say of it now.
    pub(crate) fn trouble(&self) -> &Trouble {
        &self.trouble
    }

    /// Whether `now` is what it was to make of the context.
    fn is_done(&self, now: &Context) -> bool {
        match &self.change {
            Change::RenameContext(_, name) => now.name() == name,
            Change::MoveContext(_, to) => {
                let is_named = to.name.as_ref().is_none_or(|name| now.name() == name);
                now.parent() == Some(to.parent) && is_named
            }
            _ => false,
        }
    }
}

/// What its notice says.
impl fmt::Display for Doubt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let doing = match &self.change {
            Change::CreateContext(new) => {
                return write!(f, "Creating {}: {}", new.name, self.trouble);
            }
            Change::RenameContext(..) => "Renaming",
            Change::MoveContext(..) => "Moving",
            _ => "Deleting",
        };
        match &self.name {
            Some(name) => write!(f, "{doing} {name}: {}", self.trouble),
            None => self.trouble.fmt(f),
        }
    }
}

/// What a look for a context that was to be altered says of that.
#[derive(Debug, PartialEq)]
pub(crate) enum Seen {
    /// It is as it was to be, so there is no doubt any more.
    Done(Box<Doubt>),
    /// It isn't, and this says so. Nothing where that was said already.
    NotYet(Option<Trouble>),
}

/// Every change in doubt, one for each aim, in the order they came to be.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Doubts {
    held: Vec<Doubt>,
    /// How often the notices made of them have changed.
    version: u64,
}

impl Doubts {
    /// Takes one, in place of an earlier one of the same aim.
    pub(crate) fn put(&mut self, doubt: Doubt) {
        self.version += 1;
        let mut held = self.held.iter_mut();
        match held.find(|it| it.aim == doubt.aim) {
            Some(own) => *own = doubt,
            None => self.held.push(doubt),
        }
    }

    pub(crate) fn of(&self, aim: &Aim) -> Option<&Doubt> {
        self.held.iter().find(|it| it.aim == *aim)
    }

    /// Ends the one with this aim, of which it is known now what became, and hands it back.
    pub(crate) fn end(&mut self, aim: &Aim) -> Option<Doubt> {
        let place = self.held.iter().position(|it| it.aim == *aim)?;
        self.version += 1;
        Some(self.held.remove(place))
    }

    /// The person has dismissed its notice, and wants to know no more of it.
    pub(crate) fn dismiss(&mut self, key: &NoticeKey) {
        let count = self.held.len();
        self.held.retain(|it| it.key != *key);
        self.version += u64::from(self.held.len() != count);
    }

    /// Has each context that was to be deleted and that `may_be_gone` looked for.
    pub(crate) fn look_for(&mut self, may_be_gone: impl Fn(ContextId) -> bool) {
        for doubt in &mut self.held {
            if let Aim::Delete(Target::Context(id)) = doubt.aim {
                doubt.is_looked_for |= may_be_gone(id);
            }
        }
    }

    /// Has each context that was to be altered, and that may have changed, looked for again.
    pub(crate) fn look_again(&mut self, may_have_changed: impl Fn(ContextId) -> bool) {
        for doubt in &mut self.held {
            if let Aim::Alter(id) = doubt.aim {
                doubt.is_looked_for |= may_have_changed(id);
            }
        }
    }

    /// The contexts that are being looked for, each once.
    pub(crate) fn looks(&self) -> impl Iterator<Item = ContextId> {
        let looks = self.held.iter().filter(|it| it.is_looked_for);
        let mut looks: Vec<ContextId> = looks.filter_map(|it| it.aim.context()).collect();
        looks.sort_unstable();
        looks.dedup();
        looks.into_iter()
    }

    /// Ends the look for a context, and says whether there was one.
    pub(crate) fn looked(&mut self, id: ContextId) -> bool {
        let mut was = false;
        let own = self.held.iter_mut();
        for doubt in own.filter(|it| it.aim.context() == Some(id)) {
            was |= std::mem::take(&mut doubt.is_looked_for);
        }
        was
    }

    /// Takes a context as it is now, where it was to be altered.
    pub(crate) fn see(&mut self, now: &Context) -> Option<Seen> {
        let aim = Aim::Alter(now.id());
        let place = self.held.iter().position(|it| it.aim == aim)?;
        if self.held[place].is_done(now) {
            return self.end(&aim).map(|it| Seen::Done(Box::new(it)));
        }
        let trouble = match &self.held[place].change {
            Change::MoveContext(..) => Trouble::NotMoved,
            _ => Trouble::NotRenamed {
                now: now.name().clone(),
            },
        };
        Some(Seen::NotYet(self.say(place, trouble)))
    }

    /// Takes the names of the contexts in one, where a context was to be made. Returns what there is to say anew.
    pub(crate) fn see_made(
        &mut self,
        is_there: impl Fn(ContextId, &str) -> bool,
    ) -> Option<(Aim, Trouble)> {
        let mut made = self.held.iter().enumerate();
        let (place, name) = made.find_map(|(place, it)| match &it.aim {
            Aim::Create(parent, name) if is_there(*parent, name.as_str()) => {
                let is_said = matches!(it.trouble, Trouble::MaybeMade { .. });
                (!is_said).then(|| (place, name.clone()))
            }
            _ => None,
        })?;
        let said = self.say(place, Trouble::MaybeMade { name })?;
        Some((self.held[place].aim.clone(), said))
    }

    /// Has the one at `place` say `trouble`, and returns that where it is news.
    fn say(&mut self, place: usize, trouble: Trouble) -> Option<Trouble> {
        let doubt = &mut self.held[place];
        if doubt.trouble == trouble {
            return None;
        }
        doubt.trouble = trouble.clone();
        doubt.notice.text = doubt.to_string();
        self.version += 1;
        Some(trouble)
    }

    pub(crate) fn notices(&self) -> impl Iterator<Item = (&NoticeKey, &Notice<Location>)> {
        self.held.iter().map(|it| (&it.key, &it.notice))
    }

    pub(crate) fn version(&self) -> u64 {
        self.version
    }
}
