//! What a runner of commands asks of an operation before it sends it again.

use crate::error::Error;

/// The operations that change what the service holds. Every other one only reads, and can always be
/// sent again.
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
    /// [`Sessions::save_answer`](crate::chat::Sessions::save_answer).
    SaveAnswer,
    /// [`Rules::add`](crate::rules::Rules::add).
    AddRule,
    /// [`Rules::remove`](crate::rules::Rules::remove).
    RemoveRule,
}

impl Operation {
    /// Whether sending it twice with the same input leaves what sending it once does, so that a runner
    /// may send it again when no answer came. The second of two deletes is refused, and
    /// [`was_done`](Self::was_done) tells that refusal from a failure.
    pub fn is_repeatable(self) -> bool {
        match self {
            Self::RenameContext
            | Self::MoveContext
            | Self::DeleteContext
            | Self::PlaceItem
            | Self::WithdrawItem
            | Self::DeleteItem
            | Self::SaveSession
            | Self::RemoveRule => true,
            Self::CreateContext
            | Self::RetryIngest
            | Self::CreateSession
            | Self::SendMessage
            | Self::Decide
            | Self::SaveAnswer
            | Self::AddRule => false,
        }
    }

    /// Whether `again`, the error of sending it again after no answer came, says that it is done: a
    /// delete of what is [gone](Error::is_gone).
    ///
    /// It is for that error alone. On a first attempt the same error says that there was nothing to
    /// delete, and a person sees it.
    pub fn was_done(self, again: &Error) -> bool {
        let deletes = matches!(
            self,
            Self::DeleteContext | Self::DeleteItem | Self::RemoveRule
        );
        deletes && again.is_gone()
    }
}
