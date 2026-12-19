//! The message field.

use eframe::egui::{
    Event, Id, ImeEvent, Key, KeyboardShortcut, Label, Modifiers, RichText, ScrollArea, TextEdit,
    Ui,
};

/// The field's text, and the last message sent.
#[derive(Default)]
pub struct Composer {
    text: String,
    sent: Option<String>,
    composing: bool,
}

impl Composer {
    /// The last message sent.
    pub fn sent(&self) -> Option<&str> {
        self.sent.as_deref()
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if let Some(sent) = &self.sent {
            let words = RichText::new(format!("Sent: {sent}")).weak();
            ui.add(Label::new(words).truncate());
        }
        let id = Id::unique("message");
        if self.enter_sends(ui) && super::has_focus(ui, id) {
            ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
            self.send();
        }
        ScrollArea::vertical()
            .id_salt("message")
            .max_height(220.0)
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.text)
                        .id(id)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("Ask about this context")
                        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
                )
                .accessible_name("Message");
            });
        ui.horizontal(|ui| {
            if ui.button("Send").clicked() {
                self.send();
            }
            ui.weak("Enter sends, Shift+Enter breaks the line");
        });
    }

    fn enter_sends(&mut self, ui: &Ui) -> bool {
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

    fn send(&mut self) {
        let text = std::mem::take(&mut self.text);
        if text.trim().is_empty() {
            return;
        }
        println!("sent {text:?}");
        self.sent = Some(text);
    }
}
