//! What a runner of commands asks of an operation before it sends it again.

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
}

impl Operation {
    /// Whether sending it twice with the same input leaves what sending it once does, so that a runner
    /// may send it again when no answer came. The second of two deletes is refused, as
    /// [gone](crate::error::Error::is_gone), which then means that it is done.
    pub fn is_repeatable(self) -> bool {
        match self {
            Self::RenameContext
            | Self::MoveContext
            | Self::DeleteContext
            | Self::PlaceItem
            | Self::WithdrawItem
            | Self::DeleteItem => true,
            Self::CreateContext | Self::RetryIngest => false,
        }
    }
}
