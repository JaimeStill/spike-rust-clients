//! Taking the last rename or move back, and the line that says what that would be.
//!
//! There is one level, and only while the line of it shows: whoever takes it back sees what they do, in the view of the
//! context that it is about. The line stays until the person goes elsewhere, whatever it says by then, so that nothing
//! under it moves by itself.

use mikoshi_domain::contexts::{Context, Move};
use mikoshi_domain::id::ContextId;

use super::State;
use super::changes::Origin;
use crate::command::{Change, Command, Refusal};
use crate::request::{Expected, Trouble};

/// The last rename or move of the context that shows.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Undo {
    /// The change that takes it back.
    change: Change,
    /// The context as the change to take back left it. When it is otherwise now, someone else has changed it
    /// since, and taking ours back would undo theirs.
    left: Context,
    /// What was done.
    did: String,
    /// What is said once that was taken back.
    undone: String,
    /// What the line says now.
    said: String,
    /// Whether it can still be taken back.
    is_offered: bool,
}

impl Undo {
    /// What the line says once someone else has changed the context: by the name that the person knows.
    fn changed(&self) -> String {
        let now = self.left.clone();
        Trouble::Changed { now }.to_string()
    }
}

impl State {
    /// What the line over the view says of the last rename or move of the context that shows, until the person goes
    /// elsewhere.
    pub fn altered(&self) -> Option<&str> {
        self.undo.as_ref().map(|undo| undo.said.as_str())
    }

    /// What that line may come to say, but for why something failed: the UI keeps room for each, so that nothing under
    /// it moves as it says another.
    pub fn altered_may_say(&self) -> Vec<String> {
        let undo = self.undo.iter();
        undo.flat_map(|undo| [undo.did.clone(), undo.undone.clone(), undo.changed()])
            .collect()
    }

    pub(super) fn check_undo(&self) -> Result<(), Refusal> {
        if self.sending().is_some() {
            return Err(Refusal::Busy);
        }
        let is_offered = self.undo.as_ref().is_some_and(|undo| undo.is_offered);
        is_offered.then_some(()).ok_or(Refusal::NothingToUndo)
    }

    pub(super) fn take_back(&mut self) {
        if let Some(Undo { change, left, .. }) = self.undo.clone() {
            self.send(change, Some(Expected::Left(left)), Origin::Undo);
        }
    }

    /// Offers to take back what was just done to the context that shows. Of another nothing would say so.
    pub(super) fn keep_undo(&mut self, before: &Context, after: &Context) {
        let id = before.id();
        let renamed = before.name() != after.name();
        let (was, is) = (before.name(), after.name());
        let to = |place: Option<ContextId>| {
            let named = place.and_then(|it| self.known_place(it));
            named.map_or(String::new(), |named| format!(" to {named}"))
        };
        let (change, did, undone) = match before.parent() {
            Some(parent) if after.parent() != Some(parent) => {
                let name = renamed.then(|| was.clone());
                let did = format!("Moved {is}{}.", to(after.parent()));
                let undone = format!("Moved {was} back{}.", to(Some(parent)));
                (Change::MoveContext(id, Move { parent, name }), did, undone)
            }
            _ if renamed => (
                Change::RenameContext(id, was.clone()),
                format!("Renamed {was} to {is}."),
                format!("Renamed back to {was}."),
            ),
            _ => return,
        };
        self.undo = (id == self.selected()).then(|| Undo {
            change,
            left: after.clone(),
            said: did.clone(),
            did,
            undone,
            is_offered: true,
        });
    }

    /// Notes that something else was done since: Undo is for the last thing that a person did, or for nothing.
    pub(super) fn end_undo(&mut self) {
        if let Some(undo) = &mut self.undo {
            undo.is_offered = false;
        }
    }

    /// The same as a command is given that does something which no answer to a [`Change`] tells of.
    pub(super) fn end_undo_by(&mut self, command: &Command) {
        if matches!(
            command,
            Command::Say(..)
                | Command::SendAgain(_)
                | Command::SendAnew(_)
                | Command::Decide(..)
                | Command::Upload(..)
        ) {
            self.end_undo();
        }
    }

    /// Notes that it was taken back.
    pub(super) fn undone(&mut self, change: &Change) {
        if let Some(undo) = self.undo.as_mut().filter(|undo| undo.change == *change) {
            undo.said.clone_from(&undo.undone);
            undo.is_offered = false;
        }
    }

    /// Notes why taking it back failed, or may have. It is offered on only where trying again may do it. It says whether
    /// there is a line to say so.
    pub(super) fn undo_failed(&mut self, trouble: &Trouble) -> bool {
        self.say_of_undo(trouble);
        if let Some(undo) = &mut self.undo {
            undo.is_offered = trouble.may_pass();
        }
        self.undo.is_some()
    }

    /// Says on the line what became of taking it back.
    pub(super) fn say_of_undo(&mut self, trouble: &Trouble) {
        if let Some(undo) = &mut self.undo {
            undo.said = match trouble {
                Trouble::Changed { .. } => undo.changed(),
                Trouble::Gone => {
                    let name = undo.left.name().to_string();
                    Trouble::NoPlace { name }.to_string()
                }
                trouble => trouble.to_string(),
            };
        }
    }

    /// Notes that the context was deleted, where the view stays for what a person wrote there.
    pub(super) fn undo_is_gone(&mut self) {
        self.undo_failed(&Trouble::Gone);
    }

    /// Notes what was read of the context since: where someone else has changed it, there is nothing to take back.
    pub(super) fn see_undo(&mut self) {
        // While it is being taken back, or may have been, what is read may be that.
        if self.sending().is_some() {
            return;
        }
        let now = self.on_path(self.selected());
        let now = now.map(|now| (now.parent(), now.name().clone()));
        if let (Some(undo), Some((parent, name))) = (&mut self.undo, now)
            && undo.is_offered
            && (parent, &name) != (undo.left.parent(), undo.left.name())
        {
            undo.said = undo.changed();
            undo.is_offered = false;
        }
    }
}
