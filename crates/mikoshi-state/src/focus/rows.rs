//! The rows of the trees.

use std::ops::Range;

use mikoshi_domain::contexts::Contents;
use mikoshi_domain::id::ContextId;

use super::{Control, Focus, Offer};
use crate::command::{Command, Refusal, RuleEdit};
use crate::dialog::Dialog;
use crate::kit::router::{Key, Role};
use crate::location::Location;
use crate::state::State;
use crate::tree::{Rest, Row, RowKey, Shows, Tree, TreeId};

impl State {
    /// The rows of a tree from `range`, each with its control, for a UI that draws those in sight alone.
    /// It costs the same however many there are. [`Tree::count`] says that.
    pub fn row_controls(&self, id: TreeId, range: Range<usize>) -> Vec<(Row<'_>, Control)> {
        let Some(tree) = self.tree(id) else {
            return Vec::new();
        };
        let is_covered = self.covers(&Focus::row(id, RowKey::Context(ContextId::ROOT)));
        let rows = range.map_while(|index| {
            let mut control = self.row_control(id, tree, index)?;
            if is_covered {
                control.role = control.role.map(|_| Err(Refusal::Covered));
            }
            Some((tree.row(index)?, control))
        });
        rows.collect()
    }

    pub(super) fn row_focuses(&self, tree: TreeId) -> Vec<Focus> {
        let rows = self.tree(tree).map(|tree| tree.rows());
        let rows = rows.into_iter().flatten();
        rows.map(|row| Focus::row(tree, row.key)).collect()
    }

    pub(super) fn keyed_row(&self, id: TreeId, key: RowKey) -> Option<Control> {
        let tree = self.tree(id)?;
        self.row_control(id, tree, tree.index(key)?)
    }

    pub(super) fn row_control(&self, id: TreeId, tree: &Tree, index: usize) -> Option<Control> {
        let row = tree.row(index)?;
        let go = |to: RowKey| self.offer(Command::GoToRow(id, to));
        let key_at = |index: usize| tree.row(index).map(|row| row.key);
        let moves = [
            (Key::Up, index.checked_sub(1)),
            (Key::Down, Some(index + 1)),
            (Key::Home, Some(0)),
            (Key::End, tree.count().checked_sub(1)),
        ];
        let moves = moves.into_iter();
        let moves = moves.filter_map(|(key, to)| Some((key, go(key_at(to?)?))));
        let mut moves: Vec<(Key, Offer)> = moves.collect();
        let mut acts = Vec::new();
        let is_open = match row.shows {
            Shows::Context { is_open, .. } => is_open,
            Shows::More(_) | Shows::Unreadable(_) => None,
        };
        match (is_open, row.key) {
            (Some(true), RowKey::Context(context)) => {
                let child = tree.row(index + 1).filter(|below| below.level > row.level);
                moves.extend(child.map(|child| (Key::Right, go(child.key))));
                let collapse = Command::Collapse(id, context);
                acts.push((Key::Left, self.offer(collapse)));
            }
            (Some(false), RowKey::Context(context)) => {
                acts.push((Key::Right, self.offer(Command::Expand(id, context))));
            }
            _ => {}
        }
        if is_open != Some(true) {
            moves.extend(tree.above_row(index).map(|above| (Key::Left, go(above))));
        }
        let activate = match row.key {
            RowKey::Context(context) => Some(self.offer(match id {
                TreeId::Side => Command::Open(Location::Context(context)),
                TreeId::Target if matches!(self.dialog(), Some(Dialog::Rules { .. })) => {
                    Command::EditRule(RuleEdit::Target(context))
                }
                TreeId::Target if matches!(self.dialog(), Some(Dialog::Upload { .. })) => {
                    Command::ChooseTarget(context)
                }
                TreeId::Target => Command::ChooseParent(context),
            })),
            RowKey::More(context) => Some(self.offer(Command::ReadMore(id, context))),
            RowKey::Unreadable(..) => None,
        };
        let label = match &row.shows {
            Shows::Context { name, contents, .. } => {
                let kind = match contents {
                    Contents::Explicit => "explicit",
                    Contents::Query(_) => "query",
                    Contents::Unknown(word) => word.as_str(),
                };
                format!("{name}, {kind}")
            }
            Shows::More(Rest::Reading(_)) => "Reading more".to_owned(),
            Shows::More(Rest::Failed(_, error)) => format!("Try again: {error}"),
            Shows::More(_) => "More".to_owned(),
            Shows::Unreadable(unreadable) => unreadable.to_string(),
        };
        Some(Control {
            label,
            role: Role::Row {
                activate,
                moves,
                acts,
            },
        })
    }
}
