//! What each dialog holds, and the command it comes to.

use std::fmt;

use mikoshi_domain::chat::SessionName;
use mikoshi_domain::contexts::{Move, Name, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Filter;
use mikoshi_domain::id::{ContextId, ItemId, RuleId, SessionId, SubagentId};
use mikoshi_domain::rules::Tool;
use mikoshi_domain::search::{Conditions, Query};
use mikoshi_domain::time::Zone;

use crate::adding::Adding;
use crate::command::{Change, Command, Field, Kind, Pick, Refusal};
use crate::filter::{FilterDraft, Purpose};
use crate::handed::shown;
use crate::kit::load::Load;
use crate::location::{Location, Terms};
use crate::picker::Picker;
use crate::removal::{Removal, Target};
use crate::request::{Names, Request};
use crate::rules::{Missing, Outdone, RuleDraft, RuleNews, RuleRow, RuleWords, Ruled};

/// The open dialog, with what was filled in so far.
#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    /// What the keys do.
    Help,
    /// What can be chosen about the client itself. Each choice holds at once, so there is nothing to confirm.
    Settings,
    /// Uploading files, over the list of uploads. It can close while they go on.
    Upload {
        /// The context to upload into, as it is chosen. One is from the start, until it is gone.
        to: Picker,
        /// The files that wait for the person's word, and what else it holds beside its tree.
        adding: Adding,
    },
    /// Every place that one side of the session that shows cites.
    Citations {
        /// The sub-agent whose side it is, or `None` for the main agent's.
        agent: Option<SubagentId>,
        /// The names of the cited items, as far as they are read.
        names: Names,
        /// The items whose names were asked for. One that couldn't be read shows its id.
        asked: Vec<ItemId>,
    },
    /// The answers of the session that shows, each of which can be saved as an analysis. It stays open while they are.
    Answers {
        /// The turn whose answer was last to be saved from here, which is what the dialog's trouble is of.
        tried: Option<u32>,
    },
    /// Every event that the signal-flow view read. They go on coming while it is open.
    Events,
    /// Making a context.
    CreateContext {
        /// The context to make it in.
        parent: Subject,
        /// Its name.
        name: String,
        /// Its kind.
        kind: Kind,
        /// Its filter, which counts for a query context alone, and is kept while the other kind is chosen.
        filter: FilterDraft,
    },
    /// Renaming a context.
    RenameContext {
        /// The context.
        context: Subject,
        /// Its new name.
        name: String,
    },
    /// Giving a chat another name.
    RenameChat {
        /// The chat's context.
        context: ContextId,
        /// The chat.
        session: SessionId,
        /// What it is called wherever it shows.
        called: String,
        /// The name that the person was given to change.
        offered: String,
        /// Its new name.
        name: String,
    },
    /// Moving a context.
    MoveContext {
        /// The context.
        context: Subject,
        /// The context to move it into, as it is chosen.
        to: Picker,
    },
    /// Deleting a context, an item or a chat.
    Delete(Removal),
    /// The tool rules of a context. It stays open while rules are added and removed.
    Rules {
        /// The context.
        context: Subject,
        /// Its rules and the tools.
        read: Load<Ruled, Error>,
        /// What became of its rules since it opened.
        news: Box<RuleNews>,
        /// The rule being written.
        draft: RuleDraft,
    },
    /// Narrowing a search.
    FilterSearch {
        /// The context it searches.
        context: ContextId,
        /// What it finds, when it was asked for something.
        query: Option<Query>,
        /// The conditions.
        filter: FilterDraft,
    },
    /// Choosing the context whose chats, and those of all beneath it, the list of every context's is to be of. A choice holds
    /// at once, and closes it.
    LookWithin {
        /// The context, as it was chosen before.
        to: Picker,
    },
}

/// The context a dialog is about. It shows as its path of names, each as it can be [`shown`], or as its id when they aren't
/// known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// Its id.
    pub id: ContextId,
    /// The names from below the root down to it.
    pub names: Vec<String>,
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.names[..] {
            [] if self.id == ContextId::ROOT => f.write_str("root"),
            [] => self.id.fmt(f),
            names => {
                let names: Vec<_> = names.iter().map(|it| shown(it)).collect();
                f.write_str(&names.join("/"))
            }
        }
    }
}

fn unfinished(error: Error) -> Refusal {
    Refusal::Unfinished(error.to_string())
}

impl Dialog {
    /// What it is called.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Help => "Keyboard shortcuts",
            Self::Settings => "Settings",
            Self::Upload { .. } => "Upload",
            Self::Citations { .. } => "Citations",
            Self::Answers { .. } => "Answers",
            Self::Events => "Events",
            Self::CreateContext { .. } => "New context",
            Self::RenameContext { .. } => "Rename context",
            Self::RenameChat { .. } => "Rename chat",
            Self::MoveContext { .. } => "Move context",
            Self::Delete(removal) => match removal.target() {
                Target::Context(_) => "Delete context",
                Target::Item(_) => "Delete item",
                Target::Chat(..) => "Delete chat",
            },
            Self::Rules { .. } => "Tool rules",
            Self::FilterSearch { .. } => "Filters",
            Self::LookWithin { .. } => "Choose a context",
        }
    }

    /// What its button that goes ahead says, if it has one.
    pub fn action(&self) -> Option<String> {
        Some(match self {
            Self::Help
            | Self::Settings
            | Self::Citations { .. }
            | Self::Answers { .. }
            | Self::Events
            | Self::LookWithin { .. } => return None,
            Self::Upload { adding, .. } => match adding.listed().files().len() {
                0 if !adding.listed().has_been_used() => return None,
                // It stays where it is: a press that comes late would else land on what takes its place.
                0 => "Upload files".to_owned(),
                1 => "Upload 1 file".to_owned(),
                count => format!("Upload {count} files"),
            },
            Self::CreateContext { .. } => "Create".to_owned(),
            Self::RenameContext { .. } | Self::RenameChat { .. } => "Rename".to_owned(),
            Self::MoveContext { .. } => "Move".to_owned(),
            Self::Delete(removal) => removal.action(),
            Self::Rules { .. } => "Add rule".to_owned(),
            Self::FilterSearch { .. } => "Apply".to_owned(),
        })
    }

    /// The command that goes ahead with what is filled in, or what is missing. It is the same command a person
    /// could have given with no dialog. A chat's name that is still as it was offered is none that they gave: that closes the
    /// dialog and sends nothing.
    pub fn command(&self, zone: &Zone) -> Result<Command, Refusal> {
        Ok(match self {
            Self::Help
            | Self::Settings
            | Self::Citations { .. }
            | Self::Answers { .. }
            | Self::Events
            | Self::LookWithin { .. } => return Err(Refusal::NotThere),
            Self::Upload { adding, .. } if adding.listed().files().is_empty() => {
                return Err(Refusal::Unfinished("No file is listed.".to_owned()));
            }
            Self::Upload { adding, .. } => Command::Upload(self.target()?, adding.listed().paths()),
            Self::CreateContext {
                parent,
                name,
                kind,
                filter,
            } => Command::Change(Change::CreateContext(NewContext {
                parent: parent.id,
                name: Name::new(name.as_str()).map_err(unfinished)?,
                filter: match kind {
                    Kind::Explicit => None,
                    Kind::Query => {
                        if let Some((index, problem)) = filter.problems(zone).into_iter().next() {
                            let said = format!("Condition {}: {problem}", index + 1);
                            return Err(Refusal::Unfinished(said));
                        }
                        let filter = filter.read(zone).and_then(Filter::new);
                        Some(filter.map_err(unfinished)?)
                    }
                },
            })),
            Self::RenameContext { context, name } => {
                let name = Name::new(name.as_str()).map_err(unfinished)?;
                Command::Change(Change::RenameContext(context.id, name))
            }
            Self::RenameChat {
                context,
                session,
                offered,
                name,
                ..
            } => {
                let name = SessionName::new(name).map_err(unfinished)?;
                // Nobody gave it this one: a chat without a name is offered what it is called by, which is a time in this
                // person's zone. Kept, it would be the chat's name for everyone, and no chat can go without one again.
                if SessionName::new(offered).is_ok_and(|it| it == name) {
                    return Ok(Command::Close);
                }
                Command::Change(Change::RenameSession(*context, *session, name))
            }
            Self::MoveContext { context, to } => {
                let missing =
                    || Refusal::Unfinished("Choose a context to move it into.".to_owned());
                let parent = to.chosen().ok_or_else(missing)?.id;
                let to = Move { parent, name: None };
                Command::Change(Change::MoveContext(context.id, to))
            }
            Self::Delete(removal) => Command::Change(removal.ready()?),
            Self::Rules {
                context,
                read,
                draft,
                ..
            } => {
                let unfinished = |why: &str| Refusal::Unfinished(why.to_owned());
                let Some(ruled) = read.shown() else {
                    return Err(unfinished("The rules aren't read yet."));
                };
                // Another may have added the same since, and the service would add it twice.
                if read.current().is_none() {
                    return Err(unfinished("The rules have to be read again first."));
                }
                let rule = draft.ready(self.tool());
                let rule = rule.map_err(|it| unfinished(&it.to_string()))?;
                if ruled.has(&rule) {
                    // Which one, since what became of another may be told beside it.
                    let rule = draft.words(&rule);
                    let there = format!("The context has the rule {rule} already.");
                    return Err(Refusal::Unfinished(there));
                }
                Command::Change(Change::AddRule(context.id, rule))
            }
            Self::FilterSearch {
                context,
                query,
                filter,
            } => {
                let conditions = filter.read(zone).and_then(Conditions::new);
                Command::Open(Location::Search {
                    context: *context,
                    terms: Terms {
                        query: query.clone(),
                        conditions: conditions.map_err(unfinished)?,
                    },
                })
            }
        })
    }

    /// The command that asks the person for files to upload, or what is missing.
    pub(crate) fn pick(&self) -> Result<Command, Refusal> {
        Ok(Command::Pick(Pick::Files(self.target()?)))
    }

    /// The context that files are uploaded into.
    fn target(&self) -> Result<ContextId, Refusal> {
        let Self::Upload { to, .. } = self else {
            return Err(Refusal::NotThere);
        };
        let missing = || Refusal::Unfinished("Choose a context to upload into.".to_owned());
        Ok(to.chosen().ok_or_else(missing)?.id)
    }

    /// The text in one of its fields, if it has that field.
    pub fn text(&self, field: Field) -> Option<&str> {
        match (self, field) {
            (
                Self::CreateContext { name, .. }
                | Self::RenameContext { name, .. }
                | Self::RenameChat { name, .. },
                Field::Name,
            ) => Some(name),
            (_, Field::Condition(index)) => Some(self.filter()?.drafts().get(index)?.text()),
            _ => None,
        }
    }

    /// Whether a person wrote something in it that is lost with it: a new context's name or its filter, or another name.
    pub(crate) fn holds_words(&self) -> bool {
        match self {
            Self::CreateContext { name, .. } => {
                let is_filtered = |it: &FilterDraft| *it != FilterDraft::new(Purpose::Context);
                !name.is_empty() || self.filter().is_some_and(is_filtered)
            }
            Self::RenameContext { context, name } => context.names.last() != Some(name),
            Self::RenameChat { offered, name, .. } => name != offered,
            _ => false,
        }
    }

    /// The conditions being edited, if it shows any.
    pub fn filter(&self) -> Option<&FilterDraft> {
        match self {
            Self::CreateContext {
                kind: Kind::Query,
                filter,
                ..
            }
            | Self::FilterSearch { filter, .. } => Some(filter),
            _ => None,
        }
    }

    pub(crate) fn filter_mut(&mut self) -> Option<&mut FilterDraft> {
        match self {
            Self::CreateContext { filter, .. } | Self::FilterSearch { filter, .. } => Some(filter),
            _ => None,
        }
    }

    /// The chosen tool of the rule being written.
    pub fn tool(&self) -> Option<&Tool> {
        let Self::Rules { read, draft, .. } = self else {
            return None;
        };
        read.shown()?.tool(draft.tool()?)
    }

    /// The context's own rules as they are listed, with those that went since it opened, once they are read.
    pub fn rule_rows(&self) -> Option<Vec<RuleRow<'_>>> {
        let Self::Rules { read, news, .. } = self else {
            return None;
        };
        Some(news.rows(&read.shown()?.rules.own))
    }

    /// What was done last to the rules here, until the person writes on.
    pub fn rule_done(&self) -> Option<&str> {
        match self {
            Self::Rules { news, .. } => news.done(),
            _ => None,
        }
    }

    /// What the rule being written says, once nothing is missing in it.
    pub fn rule_written(&self) -> Option<RuleWords> {
        let Self::Rules { draft, .. } = self else {
            return None;
        };
        Some(draft.words(&draft.ready(self.tool()).ok()?))
    }

    /// The rule that decides in place of the one being written, so that adding that would change nothing.
    pub fn rule_outdone(&self) -> Option<Outdone> {
        let Self::Rules { read, draft, .. } = self else {
            return None;
        };
        read.shown()?.outdone(&draft.ready(self.tool()).ok()?)
    }

    /// What the rule being written lacks first, once the rules are read.
    pub(crate) fn missing(&self) -> Option<Missing> {
        let Self::Rules { read, draft, .. } = self else {
            return None;
        };
        read.shown()?;
        draft.ready(self.tool()).err()
    }

    /// The context it is about, where it shows its name.
    pub fn subject(&self) -> Option<&Subject> {
        match self {
            Self::CreateContext { parent: it, .. }
            | Self::RenameContext { context: it, .. }
            | Self::MoveContext { context: it, .. }
            | Self::Rules { context: it, .. } => Some(it),
            Self::Delete(removal) => removal.subject(),
            _ => None,
        }
    }

    /// Whether it is about `what`, so that it is of no use once that is gone.
    pub(crate) fn is_about(&self, what: Target) -> bool {
        match (self, what) {
            (Self::Delete(removal), Target::Context(id)) if removal.goes_with(id) => true,
            (Self::Delete(removal), what) => removal.target() == what,
            (_, Target::Context(id)) => self.subject().is_some_and(|it| it.id == id),
            (
                Self::RenameChat {
                    context, session, ..
                },
                Target::Chat(of, id),
            ) => (*context, *session) == (of, id),
            (_, Target::Item(_) | Target::Chat(..)) => false,
        }
    }

    /// The same, to follow it. A removal takes that [itself](Removal::see_context), as it has to ask again.
    pub(crate) fn subject_mut(&mut self) -> Option<&mut Subject> {
        match self {
            Self::CreateContext { parent: it, .. }
            | Self::RenameContext { context: it, .. }
            | Self::MoveContext { context: it, .. }
            | Self::Rules { context: it, .. } => Some(it),
            _ => None,
        }
    }

    /// Whether `change` removes a rule that has a row here, which one that went since has too.
    pub(crate) fn lists(&self, change: &Change) -> bool {
        let Change::RemoveRule(from, rule) = change else {
            return false;
        };
        self.check_remove(*from, *rule) != Err(Refusal::NotThere)
    }

    /// Whether a rule can be removed here, and why not. One that has no row, such as a rule of a context above, can't.
    pub(crate) fn check_remove(&self, from: ContextId, rule: RuleId) -> Result<(), Refusal> {
        let subject = self.subject().filter(|it| it.id == from);
        let rows = subject.and_then(|_| self.rule_rows());
        let mut rows = rows.into_iter().flatten();
        let row = rows.find(|row| row.rule.is_ok_and(|it| it.id == rule));
        match row {
            Some(row) if row.is_gone => Err(Refusal::RuleGone),
            Some(_) => Ok(()),
            None => Err(Refusal::NotThere),
        }
    }

    /// What it waits for besides its tree.
    pub(crate) fn waits_for(&self) -> Option<Request> {
        match self {
            Self::Rules { context, read, .. } => {
                read.is_reading().then_some(Request::Rules(context.id))
            }
            Self::Delete(removal) => removal.waits_for(),
            _ => None,
        }
    }

    /// The tree it chooses a context from, while it shows: a rule's does for a tool whose rules are about one context.
    pub(crate) fn picker(&self) -> Option<&Picker> {
        match self {
            Self::Rules { draft, .. } if self.tool()?.key.is_some() => Some(draft.target()),
            Self::MoveContext { to, .. } | Self::Upload { to, .. } | Self::LookWithin { to } => {
                Some(to)
            }
            _ => None,
        }
    }

    /// The same, whether or not it shows.
    pub(crate) fn picker_mut(&mut self) -> Option<&mut Picker> {
        match self {
            Self::Rules { draft, .. } => Some(draft.target_mut()),
            Self::MoveContext { to, .. } | Self::Upload { to, .. } | Self::LookWithin { to } => {
                Some(to)
            }
            _ => None,
        }
    }
}
