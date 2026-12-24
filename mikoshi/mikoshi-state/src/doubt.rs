//! The changes of contexts, items, tool rules and what is kept of a chat whose answer was lost, each until somebody knows what became of it.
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
//! - **A rule** added or removed is looked for the same way, in the rules of its context, whether or not their dialog is open.
//!   Until they are read no other is [added](Doubts::may_have_added): the service takes the same rule twice.
//! - **A session** saved or no longer saved is read again, and says which it is.
//! - **An answer** saved as an analysis is [looked for](Look::Answer) by its text and its turn, and again whenever an item is
//!   made. Until that was read it isn't [saved again](Doubts::may_have_saved): the service makes another analysis each time.
//! - **A create** leaves nothing to look for by its id. A context by its name, where it was to be, may be it.

use std::collections::BTreeSet;
use std::fmt;

use mikoshi_domain::contexts::{Context, Name};
use mikoshi_domain::id::{ContextId, RuleId, SessionId};
use mikoshi_domain::rules::NewRule;

use crate::command::{Change, NoticeKey};
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::removal::Target;
use crate::request::{Request, Trouble, rule_called};
use crate::rules::Ruled;

/// What a change in doubt was to do, which a later try of the same is told by.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Aim {
    /// It deletes this.
    Delete(Target),
    /// It names or places this context otherwise.
    Alter(ContextId),
    /// It makes a context by this name in this one.
    Create(ContextId, Name),
    /// It adds this rule to this context.
    AddRule(ContextId, NewRule),
    /// It removes this rule from this context.
    RemoveRule(ContextId, RuleId),
    /// It keeps this session of this context, or lets it go.
    SaveSession(ContextId, SessionId),
    /// It saves the answer of this turn of a session.
    SaveAnswer(ContextId, SessionId, u32),
}

/// A read that says what became of something that was to be kept of a chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// The session, which says whether it is saved.
    Session(ContextId, SessionId),
    /// What the answer of a turn was saved as.
    Answer(ContextId, SessionId, u32),
}

impl Look {
    pub(crate) fn request(self) -> Request {
        match self {
            Self::Session(context, session) => Request::Session(context, session),
            Self::Answer(context, session, seq) => Request::SavedAs(context, session, seq),
        }
    }
}

impl Aim {
    /// What `change` is to do, if it is one whose doubt is kept here.
    pub(crate) fn of(change: &Change) -> Option<Self> {
        match change {
            Change::CreateContext(new) => Some(Self::Create(new.parent, new.name.clone())),
            Change::RenameContext(id, _) | Change::MoveContext(id, _) => Some(Self::Alter(*id)),
            Change::AddRule(context, rule) => Some(Self::AddRule(*context, rule.clone())),
            Change::RemoveRule(context, rule) => Some(Self::RemoveRule(*context, *rule)),
            Change::SaveSession(context, session, _) => Some(Self::SaveSession(*context, *session)),
            Change::SaveAnswer {
                context,
                session,
                seq,
                ..
            } => Some(Self::SaveAnswer(*context, *session, *seq)),
            Change::DeleteContext { .. } | Change::DeleteItem(_) | Change::RetryIngest(_) => {
                Target::of(change).map(Self::Delete)
            }
        }
    }

    /// The context that can be looked for to know what became of it.
    fn context(&self) -> Option<ContextId> {
        match self {
            Self::Delete(Target::Context(id)) | Self::Alter(id) => Some(*id),
            Self::Delete(Target::Item(_))
            | Self::Create(..)
            | Self::AddRule(..)
            | Self::RemoveRule(..)
            | Self::SaveSession(..)
            | Self::SaveAnswer(..) => None,
        }
    }

    /// The read that says what became of what it was to keep of a chat.
    fn look(&self) -> Option<Look> {
        match self {
            Self::SaveSession(context, session) => Some(Look::Session(*context, *session)),
            Self::SaveAnswer(context, session, seq) => Some(Look::Answer(*context, *session, *seq)),
            _ => None,
        }
    }

    /// The context whose rules say what became of it.
    fn ruled(&self) -> Option<ContextId> {
        match self {
            Self::AddRule(context, _) | Self::RemoveRule(context, _) => Some(*context),
            _ => None,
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
        let is_looked_for =
            matches!(aim, Aim::Alter(_)) || aim.ruled().is_some() || aim.look().is_some();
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
        f.write_str(&noticed(&self.change, self.name(), &self.trouble))
    }
}

/// What a notice says of a change that wasn't done, or that nobody knows of. What the change is about is called `name`.
pub(crate) fn noticed(change: &Change, name: Option<&str>, trouble: &Trouble) -> String {
    let (doing, name) = match change {
        Change::CreateContext(new) => ("Creating", Some(new.name.to_string())),
        Change::RenameContext(..) => ("Renaming", name.map(str::to_owned)),
        Change::MoveContext(..) => ("Moving", name.map(str::to_owned)),
        Change::DeleteContext { .. } | Change::DeleteItem(_) => {
            ("Deleting", name.map(str::to_owned))
        }
        // These name the rule themselves.
        _ if matches!(
            trouble,
            Trouble::NotAdded { .. } | Trouble::NotRemoved { .. }
        ) =>
        {
            ("", None)
        }
        Change::AddRule(..) => ("Adding", Some(rule_called(name))),
        Change::RemoveRule(..) => ("Removing", Some(rule_called(name))),
        Change::SaveSession(_, _, true) => ("Saving", Some("the session".to_owned())),
        Change::SaveSession(_, _, false) => ("Unsaving", Some("the session".to_owned())),
        Change::SaveAnswer { seq, .. } => ("Saving", Some(format!("answer {seq}"))),
        _ => ("", None),
    };
    match name {
        Some(name) => format!("{doing} {name}: {trouble}"),
        None => trouble.to_string(),
    }
}

/// What a look for what a change was to do says of that.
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
        each_once(looks.filter_map(|it| it.aim.context()))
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

    /// Whether a rule may have been added to a context that isn't among those read of it yet.
    pub(crate) fn may_have_added(&self, context: ContextId) -> bool {
        let mut held = self.held.iter();
        held.any(|it| {
            matches!(&it.aim, Aim::AddRule(on, _) if *on == context) && it.trouble.may_be_done()
        })
    }

    /// The contexts whose rules are being read to know what became of a change of them, each once.
    pub(crate) fn rule_looks(&self) -> impl Iterator<Item = ContextId> {
        let looks = self.held.iter().filter(|it| it.is_looked_for);
        each_once(looks.filter_map(|it| it.aim.ruled()))
    }

    /// The contexts with a change of their rules in doubt, each once.
    pub(crate) fn ruled(&self) -> impl Iterator<Item = ContextId> {
        each_once(self.held.iter().filter_map(|it| it.aim.ruled()))
    }

    /// Has a context's rules read, where a change of them is in doubt.
    pub(crate) fn look_at_rules(&mut self, context: ContextId) {
        for doubt in self.on_rules_of(context) {
            doubt.is_looked_for = true;
        }
    }

    /// Takes a context's rules as they are `now`, or that they couldn't be read, and returns what that says of each change
    /// of them in doubt.
    pub(crate) fn see_rules(&mut self, context: ContextId, now: Option<&Ruled>) -> Vec<Seen> {
        for doubt in self.on_rules_of(context) {
            doubt.is_looked_for = false;
        }
        let Some(now) = now else {
            return Vec::new();
        };
        let own = self.held.iter().map(|it| &it.aim);
        let own = own.filter(|it| it.ruled() == Some(context));
        let own: Vec<Aim> = own.cloned().collect();
        own.iter()
            .filter_map(|aim| self.see_rule(aim, now))
            .collect()
    }

    fn see_rule(&mut self, aim: &Aim, now: &Ruled) -> Option<Seen> {
        let place = self.held.iter().position(|it| it.aim == *aim)?;
        let rule = rule_called(self.held[place].name());
        let (is_done, trouble) = match aim {
            Aim::AddRule(_, new) => (now.has(new), Trouble::NotAdded { rule }),
            Aim::RemoveRule(_, id) => (!now.lists(*id), Trouble::NotRemoved { rule }),
            _ => return None,
        };
        if is_done {
            return self.end(aim).map(|it| Seen::Done(Box::new(it)));
        }
        Some(Seen::NotYet(self.say(place, trouble)))
    }

    /// Ends every change in doubt of the rules of a context that is gone, and hands them back.
    pub(crate) fn end_rules_of(&mut self, context: ContextId) -> Vec<Doubt> {
        let is_its = |it: &mut Doubt| it.aim.ruled() == Some(context);
        let ended: Vec<Doubt> = self.held.extract_if(.., is_its).collect();
        self.version += u64::from(!ended.is_empty());
        ended
    }

    fn on_rules_of(&mut self, context: ContextId) -> impl Iterator<Item = &mut Doubt> {
        let held = self.held.iter_mut();
        held.filter(move |it| it.aim.ruled() == Some(context))
    }

    /// Whether the answer of a turn may have been saved, and nobody has looked yet.
    pub(crate) fn may_have_saved(&self, session: SessionId, seq: u32) -> bool {
        let mut held = self.held.iter();
        held.any(|it| {
            matches!(it.aim, Aim::SaveAnswer(_, on, of) if (on, of) == (session, seq))
                && it.trouble.may_be_done()
        })
    }

    /// The reads that are under way to know what became of what was to be kept of a chat.
    pub(crate) fn looks_at_kept(&self) -> impl Iterator<Item = Look> {
        let looks = self.held.iter().filter(|it| it.is_looked_for);
        looks.filter_map(|it| it.aim.look())
    }

    /// The reads that would say what became of each in doubt.
    pub(crate) fn kept(&self) -> impl Iterator<Item = Look> {
        self.held.iter().filter_map(|it| it.aim.look())
    }

    /// Has one of them read again.
    pub(crate) fn look_at_kept(&mut self, look: Look) {
        for doubt in &mut self.held {
            doubt.is_looked_for |= doubt.aim.look() == Some(look);
        }
    }

    /// The change in doubt that this read would settle.
    pub(crate) fn change_of(&self, look: Look) -> Option<&Change> {
        let mut held = self.held.iter();
        held.find(|it| it.aim.look() == Some(look))
            .map(Doubt::change)
    }

    /// Ends the one that this read would have settled, where what it was about is gone.
    pub(crate) fn end_kept(&mut self, look: Look) -> Option<Doubt> {
        let aim = self.held.iter().map(|it| &it.aim);
        let aim = aim.clone().find(|it| it.look() == Some(look)).cloned()?;
        self.end(&aim)
    }

    /// Takes what a read said of what was to be kept: whether it `is_done` for the change it is given, or `None` where the
    /// read failed, which says nothing.
    pub(crate) fn see_kept(
        &mut self,
        look: Look,
        is_done: Option<impl Fn(&Change) -> bool>,
    ) -> Option<Seen> {
        let is_its = |it: &Doubt| it.aim.look() == Some(look);
        let place = self.held.iter().position(is_its)?;
        let doubt = &mut self.held[place];
        doubt.is_looked_for = false;
        if is_done?(&doubt.change) {
            let aim = doubt.aim.clone();
            return self.end(&aim).map(|it| Seen::Done(Box::new(it)));
        }
        let trouble = match doubt.change {
            Change::SaveSession(_, _, is_saved) => Trouble::NotKept { is_saved },
            _ => Trouble::NotSaved,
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

fn each_once(contexts: impl Iterator<Item = ContextId>) -> impl Iterator<Item = ContextId> {
    let contexts: BTreeSet<ContextId> = contexts.collect();
    contexts.into_iter()
}
