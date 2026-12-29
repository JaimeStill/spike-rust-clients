//! What the keys mean on a select while its list is closed and while it is open, as plain data: WAI-ARIA's select-only
//! combobox, which is what a person knows from HTML's `select`.
//!
//! Closed, Enter, Space, and the up and down arrows open the list, with Alt held or not, and a letter opens it at the next
//! option that begins so. An arrow doesn't change what is chosen without opening it, as it does in a browser on Windows
//! and Linux: each option of ours may do something at once, such as leading to another page, and a person who goes through
//! them would do all of those on the way.
//!
//! Open, one option is active. The arrows, Home, End, the page keys, and letters move it, and choose nothing. Enter, Space,
//! Tab, and Alt with Up choose it and close the list, and Escape closes it alone.
//!
//! A menu's list opens and moves alike, by WAI-ARIA's menu button, where what follows from its having actions differs: Up opens it
//! at the last, no letter opens it, and Tab, Alt with Up, and Shift with an arrow close it and do nothing, since an action is
//! only done by a person who asks for that one.
//!
//! An open list stands as it was when it opened, as a system's does, so the places here are of one list from its opening on.
//! Which list is open, how it stands to the options that there are meanwhile, and that it takes every key meanwhile, is for what drives the window to say, as it is a browser's.

use std::fmt;

use crate::aria::NodeId;
use crate::{Key, Modifiers, Press, node_id};

/// What a closed select shows for an option's name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Short {
    /// What stands before the name and is no part of it, such as a quotation mark. It is never cut.
    pub before: String,
    /// The name, which gives up its middle where it has no room.
    pub name: String,
    /// What stands after the name and is no part of it, such as a quotation mark and a number. It is never cut, but may
    /// [yield](Self::yields).
    pub after: String,
    /// Whether that goes all the same where too little of the name would be left beside it to know it by.
    pub yields: bool,
}

impl fmt::Display for Short {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}", self.before, self.name, self.after)
    }
}

/// One option of a select.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectOption<C> {
    /// Its name.
    pub name: String,
    /// What tells it from the others, where its name may change while it stays what it is. Else its name does.
    pub id: Option<NodeId>,
    /// What the closed select shows for its name, where what stands around that says the rest. A tool is told the name.
    pub short: Option<Short>,
    /// How it stands, such as that it is running. It shows beside the closed select too, or beneath it, and takes no
    /// room from the name.
    pub state: Option<String>,
    /// What more there is to say of it, which only the open list has room for.
    pub about: Option<String>,
    /// Why it can't be chosen now. It is in the list all the same, where a person can come to it and read this.
    pub refused: Option<String>,
    /// The command that chooses it.
    pub sends: C,
}

impl<C> SelectOption<C> {
    /// One that has only a name.
    pub fn new(name: impl Into<String>, sends: C) -> Self {
        Self {
            name: name.into(),
            id: None,
            short: None,
            state: None,
            about: None,
            refused: None,
            sends,
        }
    }

    /// What tells it from the others.
    pub fn id(&self) -> NodeId {
        self.id.unwrap_or_else(|| node_id(&self.name))
    }

    /// What the closed select shows of its name.
    pub fn shown(&self) -> Short {
        self.short.clone().unwrap_or_else(|| Short {
            name: self.name.clone(),
            ..Short::default()
        })
    }

    /// What a tool is told is chosen in the closed select: its name, and how it stands.
    pub fn value(&self) -> String {
        joined([Some(&self.name), self.state.as_ref(), None])
    }

    /// All that is said of it.
    pub fn said(&self) -> String {
        joined([Some(&self.name), self.state.as_ref(), self.about.as_ref()])
    }

    /// The same option, without its command.
    pub fn without_command(&self) -> SelectOption<()> {
        SelectOption {
            name: self.name.clone(),
            id: self.id,
            short: self.short.clone(),
            state: self.state.clone(),
            about: self.about.clone(),
            refused: self.refused.clone(),
            sends: (),
        }
    }

    /// The same option, with another command.
    pub fn map<D>(self, change: impl FnOnce(C) -> D) -> SelectOption<D> {
        SelectOption {
            name: self.name,
            id: self.id,
            short: self.short,
            state: self.state,
            about: self.about,
            refused: self.refused,
            sends: change(self.sends),
        }
    }
}

fn joined(parts: [Option<&String>; 3]) -> String {
    let parts: Vec<&str> = parts.into_iter().flatten().map(String::as_str).collect();
    parts.join(" \u{b7} ")
}

/// How long a pause may be between the letters of what is typed to find an option, in seconds.
const PAUSE: f64 = 0.75;
/// By how many options a page key moves.
const PAGE: usize = 10;

/// What a key did to an open list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    /// It stays open, whether or not another option is active now.
    Stays,
    /// It closes, and nothing is chosen.
    Closes,
    /// It closes, and its active option is chosen.
    Chooses,
    /// It closes, and the key means what it does without it: one that is held with Control or Command.
    Passes,
}

/// The list of a select or a menu while it is open: which option is active, and what was typed to find one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selecting {
    /// The active option's place. An empty list has none.
    place: Option<usize>,
    /// What was typed, and when the last of it was.
    typed: String,
    last: f64,
    /// Whether its options are actions, as a menu's are.
    acts: bool,
}

/// Whether a press opens the list of a select that has the focus.
pub fn opens(press: &Press) -> bool {
    let Modifiers {
        control,
        shift,
        meta,
        alt,
    } = press.modifiers;
    if press.composed || press.repeated || control || meta {
        return false;
    }
    match press.key {
        Key::Enter | Key::Space => !alt && !shift,
        Key::Up | Key::Down => !shift,
        Key::Char(letter) => !alt && !letter.is_control(),
        _ => false,
    }
}

impl Selecting {
    /// The list as it opens, by a press where one did. The option that is chosen is active, or else the first.
    pub fn open(press: Option<&Press>, now: f64, names: &[&str], chosen: Option<usize>) -> Self {
        let mut open = Self::default();
        open.go(chosen.unwrap_or_default(), names);
        if let Some(Press {
            key: Key::Char(letter),
            ..
        }) = press
        {
            open.find(*letter, now, names);
        }
        open
    }

    /// A menu's list as it opens, by a press where one did. The first action is active, or the last where Up opened it.
    pub fn open_menu(press: Option<&Press>, names: &[&str]) -> Self {
        let mut open = Self {
            acts: true,
            ..Self::default()
        };
        let is_up = press.is_some_and(|it| it.key == Key::Up);
        open.go(if is_up { usize::MAX } else { 0 }, names);
        open
    }

    /// Whether Tab chooses the active option before it goes on.
    pub fn tab_chooses(&self) -> bool {
        !self.acts
    }

    /// The place of the active option. An empty list has none.
    pub fn active(&self) -> Option<usize> {
        self.place
    }

    /// Makes an option active, or the last where there is none so far down.
    pub fn go(&mut self, index: usize, names: &[&str]) {
        let last = names.len().checked_sub(1);
        self.place = last.map(|last| index.min(last));
    }

    /// What a key means while the list is open. None goes on to what is around the select, but as [`Selected::Passes`].
    pub fn press(&mut self, press: &Press, now: f64, names: &[&str]) -> Selected {
        let Modifiers {
            control,
            meta,
            alt,
            shift,
        } = press.modifiers;
        if press.composed {
            return Selected::Stays;
        }
        if control || meta {
            return Selected::Passes;
        }
        let is_arrow = matches!(press.key, Key::Up | Key::Down | Key::Left | Key::Right);
        if self.acts && is_arrow && (alt || shift) {
            return Selected::Closes;
        }
        let is_typing = !self.typed.is_empty() && now - self.last <= PAUSE;
        let active = self.place.unwrap_or_default();
        match press.key {
            Key::Char(letter) if !alt => self.find(letter, now, names),
            // It may be in a name.
            Key::Space if is_typing && !press.repeated => self.find(' ', now, names),
            // Held down since it opened the list, it isn't what chooses.
            Key::Enter | Key::Space if press.repeated => {}
            Key::Enter | Key::Space => return Selected::Chooses,
            Key::Escape => return Selected::Closes,
            Key::Up if alt => return Selected::Chooses,
            Key::Up => self.go(active.saturating_sub(1), names),
            Key::Down if !alt => self.go(active + 1, names),
            Key::Home => self.go(0, names),
            Key::End => self.go(usize::MAX, names),
            Key::PageUp => self.go(active.saturating_sub(PAGE), names),
            Key::PageDown => self.go(active + PAGE, names),
            _ => {}
        }
        Selected::Stays
    }

    /// Makes the option active that begins with what is typed. One letter goes to the next after the active one, and so
    /// does the same letter again; more of them stay where they still fit.
    fn find(&mut self, letter: char, now: f64, names: &[&str]) {
        if now - self.last > PAUSE {
            self.typed.clear();
        }
        self.last = now;
        self.typed.extend(letter.to_lowercase());
        let first = self.typed.chars().next();
        let is_same = self.typed.chars().all(|it| Some(it) == first);
        let sought: String = if is_same {
            first.into_iter().collect()
        } else {
            self.typed.clone()
        };
        let from = self.place.unwrap_or_default() + usize::from(is_same);
        let count = names.len();
        let mut places = (0..count).map(|step| (from + step) % count);
        let found = places.find(|at| names[*at].to_lowercase().starts_with(&sought));
        if let Some(found) = found {
            self.go(found, names);
        }
    }
}
