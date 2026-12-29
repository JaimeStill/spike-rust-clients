//! Contexts: the trees that show them, and making, renaming, moving, and deleting one.

use mikoshi_domain::contexts::{Contents, Context, NewContext, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::id::ContextId;
use native_core::page::{Page, PageRequest};

use super::State;
use super::changes::Origin;
use crate::command::{Kind, Refusal};
use crate::dialog::{Dialog, Subject};
use crate::filter::{FilterDraft, Purpose};
use crate::focus::Focus;
use crate::location::Location;
use crate::picker::Picker;
use crate::request::Trouble;
use crate::tree::{Rest, RowKey, Tree, TreeId};

/// The trees.
impl State {
    fn check_in(&self, tree: TreeId, is_so: impl FnOnce(&Tree) -> bool) -> Result<(), Refusal> {
        let is_so = self.tree(tree).is_some_and(is_so);
        is_so.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_expand(&self, tree: TreeId, id: ContextId) -> Result<(), Refusal> {
        self.check_in(tree, |tree| tree.is_open(id) == Some(false))
    }

    pub(super) fn check_collapse(&self, tree: TreeId, id: ContextId) -> Result<(), Refusal> {
        self.check_in(tree, |tree| tree.is_open(id) == Some(true))
    }

    pub(super) fn check_read_more(&self, tree: TreeId, id: ContextId) -> Result<(), Refusal> {
        self.check_in(tree, |tree| {
            matches!(tree.rest(id), Some(Rest::More(_) | Rest::Failed(..)))
        })
    }

    pub(super) fn check_row(&self, tree: TreeId, key: RowKey) -> Result<(), Refusal> {
        self.check_in(tree, |tree| tree.shows(key))
    }

    pub(super) fn with_tree(&mut self, tree: TreeId, change: impl FnOnce(&mut Tree)) {
        match tree {
            TreeId::Side => change(&mut self.tree),
            TreeId::Target => {
                let picker = self.dialog_mut().and_then(Dialog::picker_mut);
                let lost = picker.and_then(|picker| picker.with_tree(change));
                if let Some(lost) = lost {
                    self.say_of_lost_choice(&lost);
                }
            }
        }
    }

    pub(super) fn go_to_row(&mut self, tree: TreeId, key: RowKey) {
        self.with_tree(tree, |tree| tree.go_to(key));
        self.request_focus(Focus::row(tree, key));
    }

    pub(super) fn take_children(
        &mut self,
        tree: TreeId,
        parent: ContextId,
        page: &PageRequest,
        children: Result<Page<Entry<Context, ContextId>>, Error>,
    ) {
        // Where the row that read them was current, the first of them is now. The focus isn't asked for: where it was
        // on that row, which is gone, the toolkit gives it to the row's fallback, the tree's current row; and where it
        // has gone elsewhere since, it stays there.
        self.with_tree(tree, |tree| tree.answer(parent, page, children));
    }
}

/// What can be begun on a context.
impl State {
    /// The context as the tree or the path has it.
    pub(crate) fn subject(&self, id: ContextId) -> Subject {
        let path = self.path.shown().filter(|_| id == self.selected);
        let path = path.map(|path| path.names().map(ToString::to_string).collect());
        let names = path.or_else(|| self.tree.names(id)).unwrap_or_default();
        Subject { id, names }
    }

    /// A context on the way down to the selected one, as it was read last.
    pub(super) fn on_path(&self, id: ContextId) -> Option<&Context> {
        let path = self.path.shown().map_or(&[][..], Path::contexts);
        path.iter().find(|it| it.id() == id)
    }

    /// The names down to the selected context or one above it.
    pub(super) fn names_on_path(&self, id: ContextId) -> Option<Vec<String>> {
        let path = self.path.shown()?;
        let depth = path.contexts().iter().position(|it| it.id() == id)?;
        Some(path.names().take(depth).map(ToString::to_string).collect())
    }

    fn selected_context(&self) -> Result<&Context, Refusal> {
        let path = self.path.shown().ok_or(Refusal::NotRead)?;
        path.contexts().last().ok_or(Refusal::NotRead)
    }

    pub(super) fn contents(&self, id: ContextId) -> Option<&Contents> {
        let path = self.path.shown().into_iter().flat_map(Path::contexts);
        let on_path = path.into_iter().find(|context| context.id() == id);
        on_path
            .map(Context::contents)
            .or_else(|| self.tree.contents(id))
    }

    pub(super) fn check_begin_create(&self) -> Result<(), Refusal> {
        match self.selected_context()?.contents() {
            Contents::Query(_) => Err(Refusal::HoldsNone),
            Contents::Explicit | Contents::Unknown(_) => Ok(()),
        }
    }

    pub(super) fn check_begin_on_context(&self) -> Result<(), Refusal> {
        self.check_not_root(self.selected)?;
        self.selected_context().map(|_| ())
    }

    pub(super) fn begin_create(&mut self) {
        self.ask(Dialog::CreateContext {
            parent: self.subject(self.selected),
            name: String::new(),
            kind: Kind::Explicit,
            filter: FilterDraft::new(Purpose::Context),
        });
    }

    pub(super) fn begin_rename(&mut self) -> Result<(), Refusal> {
        self.ask(Dialog::RenameContext {
            context: self.subject(self.selected),
            name: self.selected_context()?.name().to_string(),
        });
        Ok(())
    }

    pub(super) fn begin_move(&mut self) {
        self.ask(Dialog::MoveContext {
            context: self.subject(self.selected),
            to: Picker::new(),
        });
    }

    pub(super) fn write_name(&mut self, text: String) {
        if let Some(
            Dialog::CreateContext { name, .. }
            | Dialog::RenameContext { name, .. }
            | Dialog::RenameChat { name, .. },
        ) = self.dialog_mut()
        {
            *name = text;
        }
    }

    pub(super) fn choose_kind(&mut self, chosen: Kind) {
        if let Some(Dialog::CreateContext { kind, .. }) = self.dialog_mut() {
            *kind = chosen;
        }
    }

    pub(super) fn choose_parent(&mut self, chosen: ContextId) {
        if let Some(Dialog::MoveContext { to, .. }) = self.dialog_mut() {
            to.choose(chosen);
            self.end_lost_choice();
        }
    }

    /// Says no more that what was chosen before isn't there.
    pub(super) fn end_lost_choice(&mut self) {
        self.end_trouble_if(|it| matches!(it, Trouble::ChoiceLost { .. }));
    }
}

/// Changing contexts.
impl State {
    pub(super) fn check_create(&self, new: &NewContext) -> Result<(), Refusal> {
        match self.contents(new.parent) {
            Some(Contents::Query(_)) => Err(Refusal::HoldsNone),
            _ => Ok(()),
        }
    }

    pub(super) fn check_not_root(&self, context: ContextId) -> Result<(), Refusal> {
        let is_below = context != ContextId::ROOT;
        is_below.then_some(()).ok_or(Refusal::Root)
    }

    /// Opens the new context, unless its dialog was closed while it was made.
    pub(super) fn context_created(&mut self, context: &Context, from: Origin) {
        self.tree.put(context);
        if from == Origin::ClosedDialog {
            self.read_put(context.id(), Put::Made);
        } else {
            self.lead(Location::Context(context.id()));
        }
    }

    pub(super) fn context_altered(&mut self, after: &Context) {
        self.tree.put(after);
        self.path.again();
        self.read_put(after.id(), Put::Moved);
    }

    /// Opens the deleted context's parent in its place, when what shows was in it.
    pub(super) fn context_deleted(&mut self, context: ContextId, was_in: Option<ContextId>) {
        let on_path = self.on_path(context).map(Context::parent);
        let parent = on_path.unwrap_or_else(|| self.tree.parent(context));
        let is_inside = on_path.is_some()
            || context == self.selected
            || self.tree.is_below(self.selected, context);
        self.tree.remove(context);
        if is_inside {
            let left = was_in.or(parent).unwrap_or(ContextId::ROOT);
            self.show(Location::Context(left));
        } else {
            self.read_what_tells_of(&Happening::ContextDeleted(context));
        }
    }

    fn read_put(&mut self, context: ContextId, how: Put) {
        self.read_what_tells_of(&Happening::ContextPut {
            context,
            parent: None,
            how,
        });
    }
}
