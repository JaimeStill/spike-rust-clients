//! The tree of contexts, whose children load when a row first opens.

use std::time::Duration;

use gpui_kit::base::actions::{
    Confirm, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectRight, SelectUp,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, h_flex,
    list::ListItem,
    spinner::Spinner,
    tooltip::Tooltip,
    tree::{TreeEntry, TreeEvent, TreeItem, TreeState, tree},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    fixture::{self, Screen},
    notice,
};

const LOAD_DELAY: Duration = Duration::from_millis(300);
const SHORT_NAME: usize = 24;
const LOADING: &str = "loading:";
const KEYS: &str = "Contexts > Tree";

/// Binds the keys the framework's tree leaves unbound.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("home", SelectFirst, Some(KEYS)),
        KeyBinding::new("end", SelectLast, Some(KEYS)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(KEYS)),
    ]);
}

/// The tree of contexts.
pub struct Contexts {
    screen: Screen,
    roots: Vec<TreeItem>,
    tree: Entity<TreeState>,
    focus: FocusHandle,
    opened: Option<SharedString>,
}

impl Contexts {
    /// Builds the tree a screen shows.
    pub fn new(screen: Screen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let children = match screen {
            Screen::Empty => vec![TreeItem::new("note:", "No contexts").disabled(true)],
            _ => items(""),
        };
        let mut roots = vec![
            TreeItem::new("", "All contexts")
                .folder(true)
                .expanded(true)
                .children(children),
        ];
        if screen == Screen::TreeLoading
            && let Some(first) = find(&mut roots, "1")
        {
            *first = first.clone().expanded(true).child(loading("1"));
        }
        let tree = cx.new(|cx| TreeState::new(cx).items(roots.clone()));
        tree.update(cx, |tree, cx| tree.set_selected_index(Some(0), cx));
        let focus = tree.focus_handle(cx).tab_stop(true);
        cx.subscribe(&tree, Self::on_tree).detach();
        cx.observe_window_bounds(window, |this, _, cx| {
            if let Some(index) = this.tree.read(cx).selected_index() {
                this.select(index, cx);
            }
        })
        .detach();
        Self {
            screen,
            roots,
            tree,
            focus,
            opened: None,
        }
    }

    /// The name of the selected row.
    pub fn selected(&self, cx: &App) -> Option<SharedString> {
        Some(self.tree.read(cx).selected_item()?.label.clone())
    }

    /// The name of the context Enter or a click last opened.
    pub fn opened(&self) -> Option<SharedString> {
        self.opened.clone()
    }

    fn on_tree(&mut self, _: Entity<TreeState>, event: &TreeEvent, cx: &mut Context<Self>) {
        let TreeEvent::Expanded(id) = event else {
            return;
        };
        let Some(item) = find(&mut self.roots, id) else {
            return;
        };
        if !item.children.is_empty() {
            return;
        }
        item.children = vec![loading(id)];
        self.replace_items(cx);

        let id = id.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOAD_DELAY).await;
            this.update(cx, |this, cx| {
                if let Some(item) = find(&mut this.roots, &id) {
                    item.children = items(&id);
                }
                this.replace_items(cx);
            })
            .ok();
        })
        .detach();
    }

    fn replace_items(&mut self, cx: &mut Context<Self>) {
        let roots = self.roots.clone();
        self.tree.update(cx, |tree, cx| {
            let selected = tree.selected_item().map(|item| item.id.clone());
            tree.set_items(roots, cx);
            let index = selected.and_then(|id| tree.index_of(&id));
            tree.set_selected_index(index, cx);
        });
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.tree.update(cx, |tree, cx| {
            tree.set_selected_index(Some(index), cx);
            tree.scroll_to_item(index, ScrollStrategy::Nearest);
        });
    }

    fn step(&mut self, mut rows: impl Iterator<Item = usize>, cx: &mut Context<Self>) {
        let tree = self.tree.read(cx);
        let next = rows
            .by_ref()
            .take_while(|index| tree.entry(*index).is_some())
            .find(|index| tree.entry(*index).is_some_and(|entry| !entry.is_disabled()));
        if let Some(index) = next {
            self.select(index, cx);
        }
    }

    fn parent(&self, index: usize, cx: &App) -> Option<usize> {
        let tree = self.tree.read(cx);
        let depth = tree.entry(index)?.depth();
        (0..index)
            .rev()
            .find(|row| tree.entry(*row).is_some_and(|entry| entry.depth() < depth))
    }

    /// Keeps the selection from wrapping past the first row, as the framework's tree does.
    fn on_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let current = self.tree.read(cx).selected_index().unwrap_or(0);
        self.step((0..current).rev(), cx);
    }

    /// Keeps the selection from wrapping past the last row, as the framework's tree does.
    fn on_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let next = self.tree.read(cx).selected_index().map_or(0, |row| row + 1);
        self.step(next.., cx);
    }

    fn on_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.step(0.., cx);
    }

    fn on_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        let tree = self.tree.read(cx);
        let rows = (0..).take_while(|row| tree.entry(*row).is_some()).count();
        self.step((0..rows).rev(), cx);
    }

    /// Moves to the parent of a closed row. The framework's tree closes an open one.
    fn on_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        let tree = self.tree.read(cx);
        let Some(index) = tree.selected_index() else {
            return;
        };
        if tree.selected_entry().is_some_and(TreeEntry::is_expanded) {
            return;
        }
        cx.stop_propagation();
        if let Some(parent) = self.parent(index, cx) {
            self.select(parent, cx);
        }
    }

    /// Moves to the first child of an open row. The framework's tree opens a closed one.
    fn on_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        let tree = self.tree.read(cx);
        let Some(index) = tree.selected_index() else {
            return;
        };
        if tree.selected_entry().is_some_and(TreeEntry::is_expanded) {
            cx.stop_propagation();
            if self.parent(index + 1, cx) == Some(index) {
                self.step(index + 1..index + 2, cx);
            }
        }
    }

    fn on_confirm(&mut self, _: &Confirm, _: &mut Window, cx: &mut Context<Self>) {
        self.opened = self.selected(cx);
        cx.notify();
    }
}

impl Focusable for Contexts {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Contexts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus.clone();
        div()
            .id("contexts")
            .role(gpui_kit::Role::Group)
            .aria_label("Contexts")
            .key_context("Contexts")
            .size_full()
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_left))
            .capture_action(cx.listener(Self::on_right))
            .capture_action(cx.listener(Self::on_confirm))
            .on_action(cx.listener(Self::on_first))
            .on_action(cx.listener(Self::on_last))
            .map(|this| match self.screen {
                Screen::Error => this.child(notice::refusal(cx)),
                _ => this.child(
                    tree(&self.tree, move |index, entry, selected, window, cx| {
                        row(index, entry, selected, focus.is_focused(window), cx)
                    })
                    .p_1(),
                ),
            })
    }
}

fn items(path: &str) -> Vec<TreeItem> {
    fixture::children(path)
        .into_iter()
        .map(|path| {
            let folder = !fixture::children(&path).is_empty();
            TreeItem::new(path.clone(), fixture::context_name(&path)).folder(folder)
        })
        .collect()
}

fn loading(id: &str) -> TreeItem {
    TreeItem::new(format!("{LOADING}{id}"), "Loading").disabled(true)
}

fn find<'a>(items: &'a mut [TreeItem], id: &str) -> Option<&'a mut TreeItem> {
    items.iter_mut().find_map(|item| {
        if item.id == id {
            Some(item)
        } else {
            find(&mut item.children, id)
        }
    })
}

fn row(index: usize, entry: &TreeEntry, selected: bool, focused: bool, cx: &App) -> ListItem {
    let name = entry.item().label.clone();
    let loading = entry.item().id.starts_with(LOADING);
    let chevron = if entry.is_expanded() {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let indent = px(8. + 16. * entry.depth() as f32);
    ListItem::new(index)
        .h(px(28.))
        .py_0()
        .pr_2()
        .pl(indent)
        .text_sm()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(if selected && focused {
            cx.theme().ring
        } else {
            cx.theme().transparent
        })
        .child(
            h_flex()
                .gap_1()
                .min_w_0()
                .child(
                    div()
                        .flex_none()
                        .size_4()
                        .when(entry.is_folder(), |this| {
                            this.child(Icon::new(chevron).small())
                        })
                        .when(loading, |this| this.child(Spinner::new().small())),
                )
                .child(div().min_w_0().truncate().child(name.clone())),
        )
        .when(selected, |this| {
            this.child(
                div()
                    .absolute()
                    .left(-indent)
                    .top_1()
                    .bottom_1()
                    .w(px(3.))
                    .rounded_full()
                    .bg(cx.theme().list_active_border),
            )
        })
        .when(name.chars().count() > SHORT_NAME, |this| {
            this.tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
        })
}
