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
    /// Which it is of all that there were.
    edition: u64,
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
        format!("Someone else has changed {} since.", self.left.name())
    }

    /// Says that it is taken back.
    fn end(&mut self) {
        self.said.clone_from(&self.undone);
        self.is_offered = false;
    }

    /// Says why it isn't, or may not be. What was done stays beside that for as long as it can be taken back: who tries again
    /// sees what they do.
    fn fail(&mut self, trouble: &Trouble) {
        let why = match trouble {
            Trouble::Changed { .. } => self.changed(),
            Trouble::Gone => {
                let name = self.left.name().to_string();
                Trouble::NoPlace { name }.to_string()
            }
            trouble => trouble.to_string(),
        };
        self.said = if self.is_offered {
            format!("{} {why}", self.did)
        } else {
            why
        };
    }
}

impl State {
    /// What the line over the view says of the last rename or move of the context that shows, until the person goes
    /// elsewhere.
    pub fn altered(&self) -> Option<&str> {
        self.undo.as_ref().map(|undo| undo.said.as_str())
    }

    /// Which rename or move that line is of: two may say the same, of two contexts that have one name.
    pub fn altered_edition(&self) -> Option<u64> {
        self.undo.as_ref().map(|undo| undo.edition)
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
        let edition = self.next_turn();
        self.undo = (id == self.selected()).then(|| Undo {
            edition,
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

    /// Notes that it was taken back, and says whether there is a line that says so.
    pub(super) fn undone(&mut self, change: &Change) -> bool {
        let undo = self.undo.as_mut().filter(|undo| undo.change == *change);
        undo.map(Undo::end).is_some()
    }

    /// Notes why taking it back failed, or may have. It is offered on only where trying again may do it. It says whether
    /// there is a line to say so.
    pub(super) fn undo_failed(&mut self, trouble: &Trouble) -> bool {
        let undo = self.undo.as_mut();
        undo.map(|undo| {
            undo.is_offered = trouble.may_pass();
            undo.fail(trouble);
        })
        .is_some()
    }

    /// Says on the line what is known since of taking it back.
    pub(super) fn say_of_undo(&mut self, trouble: &Trouble) {
        if let Some(undo) = &mut self.undo {
            undo.fail(trouble);
        }
    }

    /// Notes that the context was deleted, where the view stays for what a person wrote there.
    pub(super) fn undo_is_gone(&mut self) {
        let was_offered = self.undo.as_ref().is_some_and(|undo| undo.is_offered);
        self.undo_failed(&Trouble::Gone);
        if was_offered {
            self.tell_of_undo();
        }
    }

    /// Notes what was read of the context since: where someone else has changed it, there is nothing to take back.
    pub(super) fn see_undo(&mut self) {
        // While it is being taken back, or may have been, what is read may be that.
        if self.sending().is_some() {
            return;
        }
        let Some(now) = self.on_path(self.selected()).cloned() else {
            return;
        };
        let Some(undo) = self.undo.as_mut().filter(|undo| undo.is_offered) else {
            return;
        };
        // It is as the undo was to make it: by that one, whose answer was lost, or by someone else, and nobody can tell by whom.
        // The line's words say what is so, and not who did it.
        if undo.change.is_done(&now) {
            undo.end();
        } else if (now.parent(), now.name()) != (undo.left.parent(), undo.left.name()) {
            undo.is_offered = false;
            undo.said = undo.changed();
        } else {
            return;
        }
        self.tell_of_undo();
    }

    /// Tells what the line says, as it comes to say something else by itself.
    pub(super) fn tell_of_undo(&mut self) {
        if let Some(said) = self.altered().map(str::to_owned) {
            self.tell(said);
        }
    }
}
