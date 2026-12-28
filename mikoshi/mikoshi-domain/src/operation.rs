//! What the service's refusal of an operation says of an earlier try whose answer was lost.

use crate::error::Error;

/// The operations that change what the service holds. Every other one only reads, and can always be sent again. Whether one
/// of these is, is for whoever sends it: nothing here does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operation {
    /// [`Contexts::create`](crate::contexts::Contexts::create).
    CreateContext,
    /// [`Contexts::rename`](crate::contexts::Contexts::rename).
    RenameContext,
    /// [`Contexts::relocate`](crate::contexts::Contexts::relocate).
    MoveContext,
    /// [`Contexts::delete`](crate::contexts::Contexts::delete).
    DeleteContext,
    /// [`Items::place`](crate::items::Items::place).
    PlaceItem,
    /// [`Items::withdraw`](crate::items::Items::withdraw).
    WithdrawItem,
    /// [`Items::delete`](crate::items::Items::delete).
    DeleteItem,
    /// [`Items::retry`](crate::items::Items::retry).
    RetryIngest,
    /// [`Sessions::create`](crate::chat::Sessions::create).
    CreateSession,
    /// [`Sessions::send`](crate::chat::Sessions::send).
    SendMessage,
    /// [`Sessions::decide`](crate::chat::Sessions::decide).
    Decide,
    /// [`Sessions::set_saved`](crate::chat::Sessions::set_saved).
    SaveSession,
    /// [`Sessions::rename`](crate::chat::Sessions::rename).
    RenameSession,
    /// [`Sessions::delete`](crate::chat::Sessions::delete).
    DeleteSession,
    /// [`Sessions::save_answer`](crate::chat::Sessions::save_answer).
    SaveAnswer,
    /// [`Rules::add`](crate::rules::Rules::add).
    AddRule,
    /// [`Rules::remove`](crate::rules::Rules::remove).
    RemoveRule,
}

impl Operation {
    /// Whether `again`, the error of sending it again after no answer came, says that it is done: a
    /// delete of what is [gone](Error::is_gone).
    ///
    /// It is for that error alone. On a first attempt the same error says that there was nothing to
    /// delete, and a person sees it.
    pub fn was_done(self, again: &Error) -> bool {
        let deletes = matches!(
            self,
            Self::DeleteContext | Self::DeleteItem | Self::DeleteSession | Self::RemoveRule
        );
        deletes && again.is_gone()
    }
}
