//! What a control is to a person, with the command that each way of using it sends.

use crate::{Key, Modifiers, Press, SelectOption, Slider, opens};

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
    /// the first after the last and the last before the first. Space chooses the one that has the focus. Where the
    /// control's [role](crate::Control::role) is [`TabList`](crate::aria::Role::TabList) its options are tabs, whose keys
    /// are the same, and a tab shows as it gets the focus.
    Choice {
        /// Which option is chosen.
        chosen: Option<usize>,
        /// Each option's name and the command that chooses it.
        options: Vec<(String, C)>,
        /// Keys of this one's own, asked before the arrows, such as the Up and Down that go from one row of settings
        /// to the next, each with what it sends, or `None` for an arrow that means nothing here. Held down, they go on. Most
        /// have none.
        keys: Vec<(Key, Option<C>)>,
    },
    /// One of several options, of which only the chosen one shows until a list of them opens: HTML's `select`. What drives the window
    /// opens and closes that list, so a program hears only the command of the option that was chosen, and nothing where
    /// that was chosen already. [`opens`](crate::opens) and [`Selecting`](crate::Selecting) say what the keys mean.
    Select {
        /// Which option is chosen.
        chosen: Option<usize>,
        /// The options, in their order.
        options: Vec<SelectOption<C>>,
    },
    /// A button that opens a list of actions: WAI-ARIA's menu button. What drives the window opens and closes the list, as a
    /// [select's](Self::Select), and a program hears only the command of the action that was chosen. Nothing in it is
    /// chosen before, so an option's [state](SelectOption::state) means nothing here, and its [name](SelectOption::name) is what it does.
    Menu {
        /// The actions, in their order. One that [is refused](SelectOption::refused) is there all the same, and says why.
        options: Vec<SelectOption<C>>,
    },
    /// A value between two ends, which a person drags, or moves by the arrows, Page Up, Page Down, Home and End.
    /// [`Page::slide`](crate::Page::slide) says what each new value sends.
    Slider(Slider),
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
            | Self::Select { .. }
            | Self::Menu { .. }
            | Self::Slider(_) => None,
        }
    }

    /// What a list of it has that opens over everything, and which of that is chosen: the options of a select, or the actions
    /// of a menu, of which none is. All others have none.
    pub fn opens(&self) -> Option<(&[SelectOption<C>], Option<usize>)> {
        match self {
            Self::Select { chosen, options } => Some((options, *chosen)),
            Self::Menu { options } => Some((options, None)),
            _ => None,
        }
    }

    /// Whether a press opens that list while it is closed. A letter opens a select's, and is the page's on a menu.
    pub fn opened_by(&self, press: &Press) -> bool {
        match self {
            Self::Select { .. } => opens(press),
            Self::Menu { .. } => opens(press) && !matches!(press.key, Key::Char(_)),
            _ => false,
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

    /// The command that choosing one of a choice's, a select's or a menu's options sends, by the option's place. In a select the
    /// one that is chosen sends nothing, and neither does one that is [refused](SelectOption::refused).
    pub fn pick(&self, option: usize) -> Option<&C> {
        match self {
            Self::Select { .. } | Self::Menu { .. } => {
                let (options, chosen) = self.opens()?;
                let found = options.get(option).filter(|_| chosen != Some(option));
                found.filter(|it| it.refused.is_none()).map(|it| &it.sends)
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
            Self::Slider(slider) => Kind::Slider(slider),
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
                    .map(|(key, own)| (key, own.map(&change)))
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
            Self::Menu { options } => Kind::Menu {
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

    pub(crate) fn step(&self, key: Key) -> Option<&C> {
        match self {
            Self::Row { moves, .. } => keyed(moves, key),
            Self::Choice {
                chosen,
                options,
                keys,
            } => {
                if let Some((_, own)) = keys.iter().find(|(known, _)| *known == key) {
                    return own.as_ref();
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

    pub(crate) fn act(&self, key: Key) -> Option<&C> {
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

    /// The arrow that a letter stands for on this kind of control: H, J, K and L for left, down, up and right, as in vi, whatever
    /// Caps Lock says. None does where letters are typed, nor on a select, which finds an option by them. Any other press is
    /// given back as it is.
    ///
    /// It is the one place that says so. [`Page::steered`](crate::Page::steered) asks it, before anything asks what a press means.
    #[must_use]
    pub fn steered(&self, press: Press) -> Press {
        let arrow = steers(press.key);
        let arrow = arrow.filter(|_| !self.takes_letters() && press.modifiers == Modifiers::NONE);
        Press {
            key: arrow.unwrap_or(press.key),
            ..press
        }
    }

    /// Whether a key only takes the focus from here to another, as an arrow does in a tree.
    pub fn moves_on(&self, key: Key) -> bool {
        matches!(self, Self::Row { moves, .. } if keyed(moves, key).is_some())
    }

    /// Whether letters are typed there, or find an option.
    pub(crate) fn takes_letters(&self) -> bool {
        self.takes_text() || matches!(self, Self::Select { .. })
    }
}

fn keyed<C>(commands: &[(Key, C)], key: Key) -> Option<&C> {
    let found = commands.iter().find(|(known, _)| *known == key);
    found.map(|(_, command)| command)
}

/// The letters that stand for arrows, each with its own, for what tells a person of them too.
pub const STEERS: [(char, Key); 4] = [
    ('h', Key::Left),
    ('j', Key::Down),
    ('k', Key::Up),
    ('l', Key::Right),
];

/// The arrow that a letter stands for where letters aren't typed.
pub fn steers(key: Key) -> Option<Key> {
    let Key::Char(letter) = key else {
        return None;
    };
    let letter = letter.to_ascii_lowercase();
    let found = STEERS.into_iter().find(|it| it.0 == letter);
    found.map(|(_, arrow)| arrow)
}
