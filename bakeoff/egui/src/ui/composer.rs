//! The message field.

use eframe::egui::{
    Id, Key, KeyboardShortcut, Label, Modifiers, RichText, ScrollArea, TextEdit, Ui,
};

use super::enter::Enter;

/// The field's text, and the last message sent.
#[derive(Default)]
pub struct Composer {
    text: String,
    sent: Option<String>,
    enter: Enter,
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
        } else {
            ui.skip_ahead_auto_ids(1);
        }
        let id = Id::unique("message");
        if self.enter.pressed(ui) && super::has_focus(ui, id) {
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
            let hint = RichText::new("Enter sends, Shift+Enter breaks the line").weak();
            ui.add(Label::new(hint).wrap());
        });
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
