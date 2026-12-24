//! What a control is to a person, and what a key means where the focus is, as plain data with no UI.
//!
//! - [`aria`] holds what an accessibility tool reads, in WAI-ARIA's names: roles, states, and properties.
//! - A [`Control`] is a control declared as plain data: its [`Kind`], the commands it sends, and its node.
//! - [`route`] is the one place that decides what a key means. It sees a [`Press`], the [`Place`] the focus is in,
//!   and the page's [`Shortcut`]s, and gives at most one command. A command is whatever type `C` the client
//!   gives: this crate only hands one back.
//! - [`Selecting`] is a select's list while it is open, and what the keys mean there.
//!
//! Three things stay with the toolkit: text typed into a field, Tab, which moves the focus in the order the
//! page declares, and which select's list is open.

pub mod aria;
mod control;
mod select;

pub use control::{Branch, Control, Stop};
pub use select::{SelectOption, Selected, Selecting, Short, opens, place_of};

/// A key that can mean a command. A toolkit's other keys aren't reported.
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
    fn is_command(self) -> bool {
        !self.shift && !self.alt && self.control != self.meta
    }
}

/// One press of a key, as the toolkit reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Press {
    /// The key.
    pub key: Key,
    /// What was held with it.
    pub modifiers: Modifiers,
    /// Whether the press comes from a key that was already down.
    pub repeated: bool,
    /// Whether an input method used it, such as the Enter that accepts composed text. Some input methods
    /// pass that Enter on after the text, and only the toolkit's side can tell.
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

/// Where the focus is, as far as keys go.
#[derive(Debug, Clone, PartialEq)]
pub struct Place<C> {
    /// What has the focus.
    pub kind: Kind<C>,
    /// What Escape does here.
    pub leave: Option<C>,
    /// Whether the page's shortcuts are heard here. Under a modal they aren't.
    pub hears_shortcuts: bool,
}

/// What a key of a choice's own means.
#[derive(Debug, Clone, PartialEq)]
pub enum OwnKey<C> {
    /// It sends this.
    Sends(C),
    /// It stands for this key, and means whatever that does here, as a letter that a person chose to steer by does.
    /// It goes one hop: it means nothing where this key stands for another in turn, so that no two keys can stand for
    /// each other without end.
    Is(Key),
}

/// What a control is to a person, and the command each way of using it sends.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind<C> {
    /// Something to read, or nothing at all.
    Inert,
    /// Enter and Space press it.
    Button(C),
    /// Enter follows it.
    Link(C),
    /// Space checks or unchecks it.
    Check {
        /// Whether it is checked.
        checked: bool,
        /// Changes that.
        toggle: C,
    },
    /// One line of text. Enter sends what it is for, and every other key is text.
    Field {
        /// What it is for.
        submit: C,
    },
    /// Several lines of text. Enter sends them, and every other key is text, Shift with Enter a new line among
    /// them.
    Area {
        /// What it is for.
        submit: C,
        /// What Control or Command with Enter does.
        urgent: C,
    },
    /// Several lines of text that are one part of a form, as a `textarea` in HTML. Every key is text, Enter a new line
    /// among them, and nothing is sent from there.
    Lines,
    /// One of a few options, such as a group of radio buttons. It has one place in the Tab order, and
    /// the focus is on the option chosen, or on the first while none is. The arrows choose the one before or after that,
    /// the first after the last and the last before the first. Space chooses the one that has the focus.
    Choice {
        /// Which option is chosen.
        chosen: Option<usize>,
        /// Each option's name and the command that chooses it.
        options: Vec<(String, C)>,
        /// Keys of this one's own, asked before the arrows, such as the Up and Down that go from one row of settings
        /// to the next. Held down, they go on. Most have none.
        keys: Vec<(Key, OwnKey<C>)>,
    },
    /// One of several options, of which only the chosen one shows until a list of them opens: HTML's `select`. The toolkit
    /// opens and closes that list, so a program hears only the command of the option that was chosen, and nothing where
    /// that was chosen already. [`opens`] and [`Selecting`] say what the keys mean.
    Select {
        /// Which option is chosen.
        chosen: Option<usize>,
        /// The options, in their order.
        options: Vec<SelectOption<C>>,
    },
    /// One row of a tree or list that has one place in the Tab order.
    Row {
        /// What Enter, Space, and a click do.
        activate: Option<C>,
        /// The keys that move the focus to another row. Held down, they go on.
        moves: Vec<(Key, C)>,
        /// The keys that change the row, such as Right to open it.
        acts: Vec<(Key, C)>,
    },
}

impl<C> Kind<C> {
    /// The command a click sends. Clicking a field only gives it the focus, and a choice is made by
    /// [`pick`](Self::pick)ing one of its options.
    pub fn click(&self) -> Option<&C> {
        match self {
            Self::Button(command) | Self::Link(command) => Some(command),
            Self::Check { toggle, .. } => Some(toggle),
            Self::Row { activate, .. } => activate.as_ref(),
            Self::Inert
            | Self::Field { .. }
            | Self::Area { .. }
            | Self::Lines
            | Self::Choice { .. }
            | Self::Select { .. } => None,
        }
    }

    /// Whether a person writes text in it.
    pub fn takes_text(&self) -> bool {
        matches!(self, Self::Field { .. }) || self.has_lines()
    }

    /// Whether that text has several lines.
    pub fn has_lines(&self) -> bool {
        matches!(self, Self::Area { .. } | Self::Lines)
    }

    /// The command that choosing one of a choice's or a select's options sends, by the option's place. In a select the one
    /// that is chosen sends nothing.
    pub fn pick(&self, option: usize) -> Option<&C> {
        match self {
            Self::Select { chosen, options } => {
                let option = options.get(option).filter(|_| *chosen != Some(option));
                option.map(|it| &it.sends)
            }
            Self::Choice { options, .. } => options.get(option).map(|(_, command)| command),
            _ => None,
        }
    }

    /// The same control, with each of its commands changed.
    pub fn map<D>(self, change: impl Fn(C) -> D) -> Kind<D> {
        let keyed = |commands: Vec<(Key, C)>| {
            let changed = commands.into_iter().map(|(key, it)| (key, change(it)));
            changed.collect()
        };
        match self {
            Self::Inert => Kind::Inert,
            Self::Lines => Kind::Lines,
            Self::Button(command) => Kind::Button(change(command)),
            Self::Link(command) => Kind::Link(change(command)),
            Self::Check { checked, toggle } => Kind::Check {
                checked,
                toggle: change(toggle),
            },
            Self::Field { submit } => Kind::Field {
                submit: change(submit),
            },
            Self::Area { submit, urgent } => Kind::Area {
                submit: change(submit),
                urgent: change(urgent),
            },
            Self::Choice {
                chosen,
                options,
                keys,
            } => Kind::Choice {
                chosen,
                keys: keys
                    .into_iter()
                    .map(|(key, own)| match own {
                        OwnKey::Sends(command) => (key, OwnKey::Sends(change(command))),
                        OwnKey::Is(other) => (key, OwnKey::Is(other)),
                    })
                    .collect(),
                options: options
                    .into_iter()
                    .map(|(name, command)| (name, change(command)))
                    .collect(),
            },
            Self::Select { chosen, options } => Kind::Select {
                chosen,
                options: options.into_iter().map(|it| it.map(&change)).collect(),
            },
            Self::Row {
                activate,
                moves,
                acts,
            } => Kind::Row {
                activate: activate.map(&change),
                moves: keyed(moves),
                acts: keyed(acts),
            },
        }
    }

    fn step(&self, key: Key) -> Option<&C> {
        match self {
            Self::Row { moves, .. } => keyed(moves, key),
            Self::Choice {
                chosen,
                options,
                keys,
            } => {
                let own = |key| keys.iter().find(|(known, _)| *known == key);
                let key = match own(key) {
                    Some((_, OwnKey::Is(other))) => *other,
                    _ => key,
                };
                match own(key) {
                    Some((_, OwnKey::Sends(command))) => return Some(command),
                    // It stands for another, and was reached by one that stands for it, or for itself.
                    Some((_, OwnKey::Is(_))) => return None,
                    None => {}
                }
                // As a radio group does (WAI-ARIA APG): from the option that has the focus, which is the first while none is
                // chosen; past the last comes the first, and before the first the last.
                let last = options.len().checked_sub(1)?;
                let from = chosen.unwrap_or(0);
                let option = match key {
                    Key::Down | Key::Right if from >= last => 0,
                    Key::Down | Key::Right => from + 1,
                    Key::Up | Key::Left => from.checked_sub(1).unwrap_or(last),
                    _ => return None,
                };
                // Going round to what is chosen already, as in a group of one, chooses nothing.
                if Some(option) == *chosen {
                    return None;
                }
                options.get(option).map(|(_, command)| command)
            }
            _ => None,
        }
    }

    fn act(&self, key: Key) -> Option<&C> {
        match (self, key) {
            (Self::Button(command), Key::Enter | Key::Space)
            | (Self::Link(command), Key::Enter)
            | (
                Self::Check {
                    toggle: command, ..
                },
                Key::Space,
            )
            | (
                Self::Field { submit: command }
                | Self::Area {
                    submit: command, ..
                },
                Key::Enter,
            ) => Some(command),
            // The first has the focus while none is chosen, and Space chooses what has it. Enter chooses nothing, here as in
            // HTML, where it sends the form.
            (
                Self::Choice {
                    chosen: None,
                    options,
                    ..
                },
                Key::Space,
            ) => options.first().map(|(_, command)| command),
            (Self::Row { activate, .. }, Key::Enter | Key::Space) => activate.as_ref(),
            (Self::Row { acts, .. }, key) => keyed(acts, key),
            _ => None,
        }
    }

    /// Whether a key only takes the focus from here to another, as an arrow does in a tree.
    pub fn moves_on(&self, key: Key) -> bool {
        matches!(self, Self::Row { moves, .. } if keyed(moves, key).is_some())
    }

    fn takes_letters(&self) -> bool {
        self.takes_text() || matches!(self, Self::Choice { .. } | Self::Select { .. })
    }
}

fn keyed<C>(commands: &[(Key, C)], key: Key) -> Option<&C> {
    let found = commands.iter().find(|(known, _)| *known == key);
    found.map(|(_, command)| command)
}

/// A character that means a command anywhere on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Shortcut<C> {
    /// The character. A letter is written in lowercase and is heard without Shift, whatever Caps Lock says.
    pub character: char,
    /// What it does.
    pub command: C,
}

impl<C> Shortcut<C> {
    fn is(&self, press: &Press) -> bool {
        let Modifiers {
            shift,
            control,
            alt,
            meta,
        } = press.modifiers;
        let Key::Char(typed) = press.key else {
            return false;
        };
        if control || alt || meta {
            return false;
        }
        if self.character.is_alphabetic() {
            return !shift && typed.to_lowercase().eq([self.character]);
        }
        typed == self.character
    }
}

/// The command `press` means in `place`, if it means one.
///
/// - A press an input method used means nothing.
/// - A held key moves on through rows and options, and never repeats anything else.
/// - The control with the focus is asked first, then Escape leaves, then the page's shortcuts are heard,
///   but not from a control that takes letters.
pub fn route<C: Clone>(press: &Press, place: &Place<C>, shortcuts: &[Shortcut<C>]) -> Option<C> {
    if press.composed {
        return None;
    }
    let plain = press.modifiers == Modifiers::NONE;
    if plain && let Some(step) = place.kind.step(press.key) {
        return Some(step.clone());
    }
    if press.repeated {
        return None;
    }
    if plain && let Some(act) = place.kind.act(press.key) {
        return Some(act.clone());
    }
    if let Kind::Area { urgent, .. } = &place.kind
        && press.key == Key::Enter
        && press.modifiers.is_command()
    {
        return Some(urgent.clone());
    }
    if plain && press.key == Key::Escape {
        return place.leave.clone();
    }
    if !place.hears_shortcuts || place.kind.takes_letters() {
        return None;
    }
    let shortcut = shortcuts.iter().find(|shortcut| shortcut.is(press));
    shortcut.map(|shortcut| shortcut.command.clone())
}
