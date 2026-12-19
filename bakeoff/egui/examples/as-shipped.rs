//! Evidence for what the sample replaced: `egui_commonmark` and `egui_ltreeview` as they ship.
//!
//! The answer sits above a text field, so that a copied selection can be pasted below it.

use bakeoff_egui::model::ANSWER;
use eframe::egui::{self, CentralPanel, Id, Panel, ScrollArea, TextEdit};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_ltreeview::TreeView;

#[derive(Default)]
struct Shipped {
    cache: CommonMarkCache,
    pasted: String,
}

impl eframe::App for Shipped {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        Panel::left("tree").exact_size(200.0).show(ui, |ui| {
            TreeView::new(Id::unique("tree")).show(ui, |builder| {
                if builder.dir(0, "All contexts") {
                    for number in 1..=12 {
                        builder.leaf(number, format!("Context {number}"));
                    }
                }
                builder.close_dir();
            });
        });
        Panel::right("pasted").exact_size(480.0).show(ui, |ui| {
            let field = TextEdit::multiline(&mut self.pasted)
                .desired_width(f32::INFINITY)
                .desired_rows(30);
            if ui.add(field).changed() {
                println!("pasted {:?}", self.pasted);
            }
        });
        CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                CommonMarkViewer::new().show(ui, &mut self.cache, ANSWER);
            });
        });
    }
}

fn main() -> eframe::Result {
    let theme = match std::env::var("LOOK_THEME").as_deref() {
        Ok("dark") => egui::Theme::Dark,
        _ => egui::Theme::Light,
    };
    eframe::run_native(
        "as-shipped",
        eframe::NativeOptions::default(),
        Box::new(move |creation| {
            creation.egui_ctx.set_theme(theme);
            creation
                .egui_ctx
                .all_styles_mut(|style| style.visuals.text_cursor.blink = false);
            Ok(Box::<Shipped>::default())
        }),
    )
}
