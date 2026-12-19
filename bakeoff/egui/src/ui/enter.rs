//! The Enter key as a command, left alone while an input method composes.

use eframe::egui::{Event, ImeEvent, Key, Ui};

/// Watches for Enter, pressed without modifiers.
#[derive(Default)]
pub struct Enter {
    composing: bool,
}

impl Enter {
    /// Whether Enter was pressed as a command. Call it every frame, to follow the input method.
    pub fn pressed(&mut self, ui: &Ui) -> bool {
        let mut was_composing = self.composing;
        let mut pressed = false;
        ui.input(|input| {
            for event in &input.events {
                match event {
                    Event::Ime(ImeEvent::Preedit { text, .. }) => {
                        self.composing = !text.is_empty();
                    }
                    Event::Ime(ImeEvent::Commit(_)) => self.composing = false,
                    Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.is_none() => pressed = true,
                    _ => {}
                }
                was_composing |= self.composing;
            }
        });
        pressed && !was_composing
    }
}
