//! The document list: `egui_extras`' table, with a selection, keys, and roles added.

use eframe::egui::{Align, Id, Key, Label, Margin, RichText, Role, Sense, Ui, WidgetInfo};
use egui_extras::{Column, TableBuilder};

use crate::model::contexts::Path;
use crate::model::documents::{COUNT, Status, document};
use crate::model::screen::Screen;

/// The height of a row, which every row shares.
pub const ROW_HEIGHT: f32 = 28.0;

/// The list's state.
pub struct List {
    selected: Option<usize>,
    reveal: bool,
    page: usize,
    count: usize,
}

impl List {
    pub fn new(screen: Screen) -> Self {
        let end = screen == Screen::ListEnd;
        Self {
            selected: end.then_some(COUNT - 1),
            reveal: end,
            page: 1,
            count: if screen == Screen::Empty { 0 } else { COUNT },
        }
    }

    /// The selected row, counted from zero.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn show(&mut self, ui: &mut Ui, context: &Path, offset: Option<f32>) {
        ui.add(Label::new(RichText::new(context.name()).strong()).truncate());
        if self.count == 0 {
            ui.weak("No documents here yet.");
            return;
        }
        let id = Id::unique("documents");
        self.keys(ui, id);

        let region = ui.available_rect_before_wrap();
        ui.interact(region, id, Sense::focusable_noninteractive());
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(Role::ListBox);
            node.set_label("Documents");
            node.set_size_of_set(self.count);
        });
        let focused = super::has_focus(ui, id);
        let mut clicked = None;
        let mut active = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut table = TableBuilder::new(ui)
            .sense(Sense::CLICK)
            .striped(false)
            .cell_margin(Margin::symmetric(6, 0))
            .auto_shrink(false)
            .animate_scrolling(false)
            .column(Column::remainder().clip(true))
            .column(Column::exact(60.0))
            .column(Column::exact(52.0));
        if std::mem::take(&mut self.reveal)
            && let Some(row) = self.selected
        {
            table = table.scroll_to_row(row, None);
        }
        if let Some(offset) = offset {
            table = table.vertical_scroll_offset(offset);
        }
        let output = table
            .header(ROW_HEIGHT, |mut header| {
                for name in ["Name", "Size", "Status"] {
                    header.col(|ui| {
                        ui.weak(name);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, self.count, |mut row| {
                    let index = row.index();
                    let document = document(index);
                    let chosen = self.selected == Some(index);
                    row.set_selected(chosen);
                    let (_, cell) = row.col(|ui| plain(ui, RichText::new(&document.name)));
                    row.col(|ui| plain(ui, RichText::new(format!("{} KB", document.size))));
                    row.col(|ui| {
                        let words = RichText::new(document.status.name());
                        plain(
                            ui,
                            match document.status {
                                Status::Ready => words,
                                Status::Running => words.color(ui.visuals().hyperlink_color),
                                Status::Failed => words.color(ui.visuals().error_fg_color),
                            },
                        );
                    });
                    cell.widget_info(|| {
                        let name = format!(
                            "{}, {} KB, {}",
                            document.name,
                            document.size,
                            document.status.name()
                        );
                        WidgetInfo::labeled(Role::ListBoxOption, true, name)
                    });
                    cell.ctx.accesskit_node_builder(cell.id, |node| {
                        node.set_position_in_set(index + 1);
                        node.set_selected(chosen);
                    });
                    if chosen {
                        active = Some(cell.id);
                    }
                    if row.response().clicked() {
                        clicked = Some(index);
                    }
                });
            });
        self.page = (output.inner_rect.height() / ROW_HEIGHT).floor().max(1.0) as usize;

        if let Some(active) = active {
            ui.ctx().accesskit_node_builder(id, |node| {
                node.set_active_descendant(active.accesskit_id());
            });
        }
        if let Some(row) = clicked {
            self.select(row);
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        if focused {
            super::ring(ui, region.expand(4.0));
        }
    }

    fn keys(&mut self, ui: &Ui, id: Id) {
        super::hold_arrows(ui, id);
        if !super::has_focus(ui, id) {
            return;
        }
        let last = self.count - 1;
        let presses = |key| ui.input(|input| input.num_presses(key));
        for (key, distance) in [(Key::ArrowDown, 1), (Key::PageDown, self.page)] {
            let count = presses(key);
            if count > 0 {
                let row = self.selected.map_or(0, |row| row + count * distance);
                self.select(row.min(last));
            }
        }
        for (key, distance) in [(Key::ArrowUp, 1), (Key::PageUp, self.page)] {
            let count = presses(key);
            if count > 0 {
                let row = self.selected.unwrap_or(0);
                self.select(row.saturating_sub(count * distance));
            }
        }
        if presses(Key::Home) > 0 {
            self.select(0);
        }
        if presses(Key::End) > 0 {
            self.select(last);
        }
    }

    fn select(&mut self, row: usize) {
        self.selected = Some(row);
        self.reveal = true;
    }
}

fn plain(ui: &mut Ui, words: RichText) {
    ui.with_layout(eframe::egui::Layout::left_to_right(Align::Center), |ui| {
        let (pos, galley, _) = Label::new(words)
            .selectable(false)
            .truncate()
            .layout_in_ui(ui);
        ui.painter().galley(pos, galley, ui.visuals().text_color());
    });
}
