//! What a key means where the focus is: the one place that decides it.

use crate::{Key, Kind, Modifiers, Press};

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

/// A character that means a command anywhere on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Shortcut<C> {
    /// The character. A letter is heard whatever Caps Lock says: without Shift where it's written in lowercase, and with it
    /// where it's an uppercase one.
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
            let is_it = typed.to_lowercase().eq(self.character.to_lowercase());
            return is_it && shift == self.character.is_uppercase();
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
