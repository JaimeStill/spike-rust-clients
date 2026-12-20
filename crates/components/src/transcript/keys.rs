//! Which command a key means while the conversation has the keyboard.
//!
//! This belongs to the one router of commands, and moves there once there is one.

use eframe::egui::{Key, Modifiers};
use native_markdown::{Command, Reference, Scroll};

/// `link` is the one that has the keyboard, if one does.
pub fn command(key: Key, modifiers: Modifiers, link: Option<&Reference>) -> Option<Command> {
    if let (Key::Enter | Key::Space, Some(link)) = (key, link) {
        return modifiers
            .is_none()
            .then(|| Command::Open(link.target.clone()));
    }
    Some(match key {
        Key::A if modifiers.command_only() => Command::SelectAll,
        Key::Escape => Command::ClearSelection,
        Key::Home => Command::Scroll(Scroll::Start),
        Key::End => Command::Scroll(Scroll::End),
        Key::ArrowUp => Command::Scroll(Scroll::Up),
        Key::ArrowDown => Command::Scroll(Scroll::Down),
        Key::PageUp => Command::Scroll(Scroll::PageUp),
        Key::PageDown => Command::Scroll(Scroll::PageDown),
        Key::Space if modifiers.shift_only() => Command::Scroll(Scroll::PageUp),
        Key::Space => Command::Scroll(Scroll::PageDown),
        _ => return None,
    })
}
