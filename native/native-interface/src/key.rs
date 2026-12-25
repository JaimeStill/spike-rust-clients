//! A key, and one press of it, as a window reports it.

/// A key that can mean a command. A window's other keys aren't reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// Enter, on either part of the keyboard.
    Enter,
    /// The space bar.
    Space,
    /// Escape.
    Escape,
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// The character the key types on the person's own keyboard layout.
    Char(char),
}

/// The modifiers held during a press.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub control: bool,
    /// Alt, or Option.
    pub alt: bool,
    /// Command, the Windows key, or Super.
    pub meta: bool,
}

impl Modifiers {
    /// No modifier held.
    pub const NONE: Self = Self {
        shift: false,
        control: false,
        alt: false,
        meta: false,
    };

    /// Whether Control alone is held, or Command alone, which is the same to a person on macOS.
    pub(crate) fn is_command(self) -> bool {
        !self.shift && !self.alt && self.control != self.meta
    }
}

/// One press of a key, as a window reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Press {
    /// The key.
    pub key: Key,
    /// What was held with it.
    pub modifiers: Modifiers,
    /// Whether the press comes from a key that was already down.
    pub repeated: bool,
    /// Whether an input method used it, such as the Enter that accepts composed text. Some input methods
    /// pass that Enter on after the text, and only the window's side can tell.
    pub composed: bool,
}

impl From<Key> for Press {
    /// The key's first press, with nothing else held.
    fn from(key: Key) -> Self {
        Self {
            key,
            modifiers: Modifiers::NONE,
            repeated: false,
            composed: false,
        }
    }
}
