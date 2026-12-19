//! The dialog: `egui::Modal`, with focus placed on opening and given back on closing.

use eframe::egui::{Context, Frame, Id, Modal, Role, TextEdit, Ui, UiBuilder};

use super::enter::Enter;

/// Whether the dialog is open, and what its field holds.
pub struct Dialog {
    open: bool,
    opening: bool,
    closing: bool,
    name: String,
    created: Option<String>,
    enter: Enter,
}

impl Dialog {
    pub fn new(open: bool) -> Self {
        Self {
            open,
            opening: open,
            closing: false,
            name: String::new(),
            created: None,
            enter: Enter::default(),
        }
    }

    /// The last name created.
    pub fn created(&self) -> Option<&str> {
        self.created.as_deref()
    }

    pub fn button(&mut self, ui: &mut Ui) {
        let button = ui.button("New context");
        if self.closing {
            if ui.memory(|memory| memory.top_modal_layer().is_none()) {
                button.request_focus();
                self.closing = false;
            }
            ui.ctx().request_repaint();
        }
        if button.clicked() {
            self.open = true;
            self.opening = true;
        }
    }

    pub fn show(&mut self, ctx: &Context) {
        if !self.open {
            return;
        }
        let frame = Frame::popup(&ctx.global_style()).inner_margin(16);
        let modal = Modal::new(Id::unique("new context"))
            .frame(frame)
            .show(ctx, |ui| {
                let named = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label("New context");
                ui.scope_builder(named, |ui| self.contents(ui)).inner
            });
        if modal.inner || modal.should_close() {
            self.open = false;
            self.closing = true;
            ctx.request_repaint();
        }
    }

    fn contents(&mut self, ui: &mut Ui) -> bool {
        ui.set_width(300.0_f32.min(ui.ctx().content_rect().width() - 64.0));
        ui.heading("New context");
        let label = ui.label("Name");
        let field = ui
            .add(
                TextEdit::singleline(&mut self.name)
                    .desired_width(f32::INFINITY)
                    .return_key(None),
            )
            .labelled_by(label.id);
        let entered = self.enter.pressed(ui) && field.has_focus();
        if std::mem::take(&mut self.opening) {
            field.request_focus();
        }
        let (cancel, create) = ui
            .horizontal(|ui| {
                let cancel = ui.button("Cancel").clicked();
                (cancel, ui.button("Create").clicked())
            })
            .inner;
        if !(create || entered) {
            return cancel;
        }
        if self.name.trim().is_empty() {
            field.request_focus();
            return false;
        }
        let name = std::mem::take(&mut self.name);
        println!("created {name:?}");
        self.created = Some(name);
        true
    }
}
