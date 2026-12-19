//! The context tree: `egui_ltreeview`, with Home, End, focus, and roles added around it.

use eframe::egui::{
    Align, Context, Id, Key, Label, RichText, Role, ScrollArea, Sense, Ui, WidgetInfo,
};
use egui_ltreeview::{Action, NodeBuilder, TreeView, TreeViewBuilder, TreeViewState};

use crate::model::contexts::{Loader, Path};
use crate::model::screen::Screen;

const ROW_HEIGHT: f32 = 26.0;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Row {
    Context(Path),
    Loading(Path),
}

/// The tree's state.
pub struct Tree {
    loader: Loader,
    view: TreeViewState<Row>,
    rows: Vec<Row>,
    opened: Path,
    empty: bool,
}

impl Tree {
    pub fn new(screen: Screen) -> Self {
        let mut loader = Loader::new(screen == Screen::TreeLoading);
        let mut view = TreeViewState::default();
        let root = Path::default();
        view.set_openness(Row::Context(root.clone()), true);
        view.set_one_selected(Row::Context(root.clone()));
        if screen == Screen::TreeLoading {
            let first = Path::first();
            loader.request(&first, 0.0);
            view.set_openness(Row::Context(first.clone()), true);
            view.set_one_selected(Row::Context(first));
        }
        Self {
            loader,
            view,
            rows: Vec::new(),
            opened: root,
            empty: screen == Screen::Empty,
        }
    }

    /// The context Enter last opened.
    pub fn opened(&self) -> &Path {
        &self.opened
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let now = ui.input(|input| input.time);
        if let Some(wait) = self.loader.poll(now) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        let id = Id::unique("contexts");
        self.keep_selection();
        let jump = self.jump(ui, id);
        let ctx = ui.ctx().clone();

        let region = ui.available_rect_before_wrap();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let visuals = ui.visuals_mut();
            visuals.widgets.inactive.weak_bg_fill = visuals.weak_text_color();
            if jump == Some(Align::TOP) {
                ui.scroll_to_cursor(jump);
            }
            let width = ui.available_width();
            let (response, actions) = TreeView::new(id)
                .allow_multi_selection(false)
                .allow_drag_and_drop(false)
                .default_node_height(Some(ROW_HEIGHT))
                .min_width(width)
                .max_width(width)
                .fill_available_height(!self.empty)
                .show_state(ui, &mut self.view, |builder| {
                    self.rows.clear();
                    let root = Path::default();
                    if self.empty {
                        node(builder, &root, &ctx);
                        builder.close_dir();
                    } else {
                        branch(builder, &root, &self.loader, &mut self.rows, &ctx);
                    }
                });
            if jump == Some(Align::BOTTOM) {
                ui.scroll_to_cursor(jump);
            }
            if let Some(row) = self.view.selected().first().map(row_id)
                && ctx.has_accesskit_node(row)
            {
                ctx.accesskit_node_builder(row, |node| node.set_selected(true));
            }
            for action in actions {
                match action {
                    Action::DirOpened(Row::Context(path)) => self.loader.request(&path, now),
                    Action::Activate(activate) => {
                        if let Some(Row::Context(path)) = activate.selected.first() {
                            self.opened = path.clone();
                        }
                    }
                    _ => {}
                }
            }
            let chosen = self.view.selected().first().map(row_id);
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_role(Role::Tree);
                node.set_label("Contexts");
                if let Some(chosen) = chosen {
                    node.set_active_descendant(chosen.accesskit_id());
                }
            });
            if self.empty {
                ui.weak("No contexts here yet.");
            }
        });
        if let Some(selected) = self.view.selected().first()
            && !self.empty
            && !self.rows.contains(selected)
        {
            ui.ctx().request_repaint();
        }
        if super::has_focus(ui, id) {
            super::ring(ui, region.expand(4.0));
        }
    }

    fn jump(&mut self, ui: &Ui, id: Id) -> Option<Align> {
        if !super::has_focus(ui, id) {
            return None;
        }
        let (row, edge) = if ui.input(|input| input.key_pressed(Key::Home)) {
            (self.rows.first(), Align::TOP)
        } else if ui.input(|input| input.key_pressed(Key::End)) {
            (self.rows.last(), Align::BOTTOM)
        } else {
            return None;
        };
        self.view.set_one_selected(row?.clone());
        Some(edge)
    }

    fn keep_selection(&mut self) {
        let Some(selected) = self.view.selected().first() else {
            return;
        };
        if let Row::Loading(path) = selected
            && self.loader.has(path)
            && let Some(child) = path.children().next()
        {
            self.view.set_one_selected(Row::Context(child));
            return;
        }
        if self.rows.is_empty() || self.rows.contains(selected) {
            return;
        }
        let (Row::Context(path) | Row::Loading(path)) = selected;
        let mut nearest = Some(path.clone());
        while let Some(path) = nearest {
            let row = Row::Context(path);
            if self.rows.contains(&row) {
                self.view.set_one_selected(row);
                return;
            }
            let Row::Context(path) = row else { return };
            nearest = path.parent();
        }
    }
}

fn branch(
    builder: &mut TreeViewBuilder<'_, Row>,
    path: &Path,
    loader: &Loader,
    rows: &mut Vec<Row>,
    ctx: &Context,
) {
    rows.push(Row::Context(path.clone()));
    let open = node(builder, path, ctx);
    if !path.is_parent() {
        return;
    }
    if open && loader.has(path) {
        for child in path.children() {
            branch(builder, &child, loader, rows, ctx);
        }
    } else if open {
        let row = Row::Loading(path.clone());
        rows.push(row.clone());
        let words = RichText::new("Loading…").weak();
        let level = path.depth() + 2;
        builder.node(
            NodeBuilder::leaf(row.clone())
                .activatable(false)
                .label_ui(move |ui| label(ui, words.clone(), &row, level)),
        );
    }
    builder.close_dir();
}

fn node(builder: &mut TreeViewBuilder<'_, Row>, path: &Path, ctx: &Context) -> bool {
    let row = Row::Context(path.clone());
    let id = row_id(&row);
    let name = path.name();
    let level = path.depth() + 1;
    let config = if path.is_parent() {
        NodeBuilder::dir(row.clone()).default_open(false)
    } else {
        NodeBuilder::leaf(row.clone())
    };
    let open = builder.node(
        config
            .activatable(true)
            .label_ui(move |ui| label(ui, RichText::new(&name), &row, level)),
    );
    if path.is_parent() && ctx.has_accesskit_node(id) {
        ctx.accesskit_node_builder(id, |node| node.set_expanded(open));
    }
    open
}

fn label(ui: &mut Ui, words: RichText, row: &Row, level: usize) {
    let name = words.text().to_owned();
    let response = ui.interact(ui.max_rect(), row_id(row), Sense::hover());
    let (pos, galley, _) = Label::new(words)
        .selectable(false)
        .truncate()
        .layout_in_ui(ui);
    response.widget_info(|| WidgetInfo::labeled(Role::TreeItem, true, &name));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_level(level));
    if galley.elided {
        response.on_hover_ui(|ui| {
            let window = ui.ctx().content_rect().width();
            ui.set_max_width(ui.spacing().tooltip_width.min(window - 32.0));
            ui.label(name);
        });
    }
    ui.painter().galley(pos, galley, ui.visuals().text_color());
}

fn row_id(row: &Row) -> Id {
    Id::unique(("context row", row))
}
