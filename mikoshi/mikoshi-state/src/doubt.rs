//! The changes of contexts, items, tool rules and what is kept of a chat, and the decisions on calls, whose answer was lost,
//! each until somebody knows what became of it.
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
//! - **An answer** saved as an analysis is [looked for](Keep::Answer) by its text and its turn, and again whenever an item is
//!   made. Until that was read it isn't [saved again](Doubts::may_have_saved): the service makes another analysis each time. Where no look
//!   can say it, it is in doubt no more, and its notice says that.
//! - **Decisions** on the calls a session waits with are looked for in that, by the calls that wait still.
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
use crate::request::{Request, Trouble, rule_called, saving_answer};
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
    /// It keeps this of a chat, or lets it go.
    Keep(Keep),
    /// It decides on the calls that this session waits with. That is no change that a later try repeats: the session is
    /// read, and says by the calls that wait still.
    Decide(SessionId),
}

/// What can be kept of a chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keep {
    /// This session of this context.
    Session(ContextId, SessionId),
    /// The answer of this turn of a session.
    Answer(ContextId, SessionId, u32),
}

impl Keep {
    /// The read that says whether it is kept: of the session, or of what the answer was saved as.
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
            Change::SaveSession(context, session, _) => {
                Some(Self::Keep(Keep::Session(*context, *session)))
            }
            Change::SaveAnswer {
                context,
                session,
                seq,
                ..
            } => Some(Self::Keep(Keep::Answer(*context, *session, *seq))),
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
            | Self::Keep(_)
            | Self::Decide(_) => None,
        }
    }

    /// What it was to keep of a chat.
    fn keep(&self) -> Option<Keep> {
        match self {
            Self::Keep(keep) => Some(*keep),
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
    /// None of decisions, which are none.
    change: Option<Change>,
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
            matches!(aim, Aim::Alter(_)) || aim.ruled().is_some() || aim.keep().is_some();
        let mut doubt = Self {
            aim,
            change: Some(change.clone()),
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

    /// Of the decisions sent to a session, of which `notice` tells.
    pub(crate) fn of_decisions(
        session: SessionId,
        trouble: Trouble,
        notice: Notice<Location>,
    ) -> Self {
        Self {
            aim: Aim::Decide(session),
            change: None,
            key: NoticeKey::Decided(session),
            name: None,
            before: None,
            is_undo: false,
            trouble,
            notice,
            // Its session is read again anyway for as long as the choices are held.
            is_looked_for: false,
        }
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

    /// The change, as it was sent. `None` of decisions.
    pub(crate) fn change(&self) -> Option<&Change> {
        self.change.as_ref()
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
            Some(Change::RenameContext(_, name)) => now.name() == name,
            Some(Change::MoveContext(_, to)) => {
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
        match &self.change {
            Some(change) => f.write_str(&noticed(change, self.name(), &self.trouble)),
            None => f.write_str(&self.trouble.of_decisions()),
        }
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
        Change::SaveAnswer { seq, .. } => return saving_answer(*seq, trouble),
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
}

impl Doubts {
    /// Takes one, in place of an earlier one of the same aim.
    pub(crate) fn put(&mut self, doubt: Doubt) {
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
        Some(self.held.remove(place))
    }

    /// The person has dismissed its notice, and wants to know no more of it.
    pub(crate) fn dismiss(&mut self, key: &NoticeKey) {
        self.held.retain(|it| it.key != *key);
    }

    /// Has each context that was to be deleted and that `may_be_gone` looked for.
    pub(crate) fn look_for(&mut self, may_be_gone: impl Fn(ContextId) -> bool) {
        for doubt in &mut self.held {
            if let Aim::Delete(Target::Context(id)) = doubt.aim {
                doubt.is_looked_for |= may_be_gone(id);
            }
        }
    }

    /// The contexts that were to be altered, each once.
    pub(crate) fn altered(&self) -> impl Iterator<Item = ContextId> {
        let held = self.held.iter().filter_map(|it| match it.aim {
            Aim::Alter(id) => Some(id),
            _ => None,
        });
        each_once(held)
    }

    /// Has a context looked for again.
    pub(crate) fn look_at(&mut self, context: ContextId) {
        for doubt in &mut self.held {
            doubt.is_looked_for |= doubt.aim.context() == Some(context);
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

    /// Takes a context as it is now, where it was to be altered. An answer that `is_old` can say that it was, and not that it
    /// wasn't, which another read is to say: so with the others here.
    pub(crate) fn see(&mut self, now: &Context, is_old: bool) -> Option<Seen> {
        let aim = Aim::Alter(now.id());
        let place = self.held.iter().position(|it| it.aim == aim)?;
        if self.held[place].is_done(now) {
            return self.end(&aim).map(|it| Seen::Done(Box::new(it)));
        }
        if is_old {
            return None;
        }
        let trouble = match &self.held[place].change {
            Some(Change::MoveContext(..)) => Trouble::NotMoved,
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
    pub(crate) fn see_rules(
        &mut self,
        context: ContextId,
        now: Option<&Ruled>,
        is_old: bool,
    ) -> Vec<Seen> {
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
            .filter_map(|aim| self.see_rule(aim, now, is_old))
            .collect()
    }

    fn see_rule(&mut self, aim: &Aim, now: &Ruled, is_old: bool) -> Option<Seen> {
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
        if is_old {
            return None;
        }
        Some(Seen::NotYet(self.say(place, trouble)))
    }

    /// Ends every change in doubt of the rules of a context that is gone, and hands them back.
    pub(crate) fn end_rules_of(&mut self, context: ContextId) -> Vec<Doubt> {
        let is_its = |it: &mut Doubt| it.aim.ruled() == Some(context);
        self.held.extract_if(.., is_its).collect()
    }

    fn on_rules_of(&mut self, context: ContextId) -> impl Iterator<Item = &mut Doubt> {
        let held = self.held.iter_mut();
        held.filter(move |it| it.aim.ruled() == Some(context))
    }

    /// Whether the answer of a turn may have been saved, and nobody has looked yet.
    pub(crate) fn may_have_saved(&self, session: SessionId, seq: u32) -> bool {
        let mut held = self.held.iter();
        held.any(|it| {
            matches!(it.aim, Aim::Keep(Keep::Answer(_, on, of)) if (on, of) == (session, seq))
                && it.trouble.may_be_done()
        })
    }

    /// What is being read to know whether it is kept of a chat.
    pub(crate) fn looks_at_kept(&self) -> impl Iterator<Item = Keep> {
        let looks = self.held.iter().filter(|it| it.is_looked_for);
        looks.filter_map(|it| it.aim.keep())
    }

    /// What of a chat another read may say more of.
    pub(crate) fn kept(&self) -> impl Iterator<Item = Keep> {
        let held = self.held.iter();
        let may_be_told = held.filter(|it| !matches!(it.trouble, Trouble::CannotTell(_)));
        may_be_told.filter_map(|it| it.aim.keep())
    }

    /// Has one of them read again.
    pub(crate) fn look_at_kept(&mut self, keep: Keep) {
        for doubt in &mut self.held {
            doubt.is_looked_for |= doubt.aim.keep() == Some(keep);
        }
    }

    /// Takes what a read said of what was to be kept: whether that `is_done`, or what there is to say where the read failed.
    pub(crate) fn see_kept(
        &mut self,
        keep: Keep,
        is_done: Result<bool, Trouble>,
        is_old: bool,
    ) -> Option<Seen> {
        let aim = Aim::Keep(keep);
        let place = self.held.iter().position(|it| it.aim == aim)?;
        let doubt = &mut self.held[place];
        doubt.is_looked_for = false;
        let trouble = match (is_done, &doubt.change) {
            (Ok(true), _) => return self.end(&aim).map(|it| Seen::Done(Box::new(it))),
            _ if is_old => return None,
            (Ok(false), Some(Change::SaveSession(_, _, is_saved))) => Trouble::NotKept {
                is_saved: *is_saved,
            },
            (Ok(false), _) => Trouble::NotSaved,
            (Err(trouble), _) => trouble,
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
        Some(trouble)
    }

    pub(crate) fn notices(&self) -> impl Iterator<Item = (&NoticeKey, &Notice<Location>)> {
        self.held.iter().map(|it| (&it.key, &it.notice))
    }
}

fn each_once(contexts: impl Iterator<Item = ContextId>) -> impl Iterator<Item = ContextId> {
    let contexts: BTreeSet<ContextId> = contexts.collect();
    contexts.into_iter()
}
